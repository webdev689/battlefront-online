//! The galactic AI's picture of forces (`galacticforces.js`'s `GalacticForces`): what power stands in space and on the
//! ground at each planet and for whom, the units and objects each side holds, and the sums the AI's perceptions read.

use core::cell::RefCell;

use galaxy::{
    ForceKind, Galaxy, UnitPlace, faction_related, force_kind, key, ship_owner, starting_spawns, strategic_categories,
    strategic_power, text_or,
};
use indexmap::{IndexMap, IndexSet};
use xml::{Database, Object};

/// Power standing at a planet: its type, owner, power (times its count) and categories, and the unit it is, where one.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceEntry {
    pub kind: usize,
    pub owner: Option<String>,
    pub power: f64,
    pub categories: IndexSet<String>,
    pub record: Option<UnitPlace>,
}

/// A unit alive: in a garrison or a fleet, its type (a transport's company), owner, planet and fleet.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceUnit {
    pub record: UnitPlace,
    pub kind: usize,
    pub owner: Option<String>,
    pub planet: Option<usize>,
    pub fleet: Option<usize>,
}

/// Something a side holds: a unit, a planet, a station or a structure alive.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceObject {
    pub record: Option<UnitPlace>,
    pub kind: usize,
    pub owner: Option<String>,
    pub planet: Option<usize>,
}

/// Whose power is asked for: an owner's friends, or its enemies, as its faction's own lists say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side<'a> {
    pub owner: Option<&'a str>,
    pub friendly: bool,
}

/// The picture, made afresh from the galaxy (`new GalacticForces`), each planet's lists at its place; the sums asked of
/// it are kept by the words the reference keeps them by.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GalacticForces {
    pub space: Vec<Vec<ForceEntry>>,
    pub ground: Vec<Vec<ForceEntry>>,
    pub units: Vec<ForceUnit>,
    pub objects: Vec<ForceObject>,
    aggregates: RefCell<IndexMap<String, f64>>,
}

/// The categories a structure counts in space by: its Space_Or_Garrison_Category, else its Garrison_Category, else
/// Capital, in capitals, split at runs of white space, commas and bars: a run at either end leaves an empty word, as
/// JavaScript's split does.
fn structure_categories(object: &Object<'_>) -> IndexSet<String> {
    let garrison = text_or(object, "Garrison_Category", "Capital");
    let named = text_or(object, "Space_Or_Garrison_Category", garrison).to_uppercase();
    let words: Vec<&str> =
        named.split(|character: char| js::is_space(character) || matches!(character, ',' | '|')).collect();
    let last = words.len() - 1;
    let kept = words.iter().enumerate().filter(|&(at, word)| at == 0 || at == last || !word.is_empty());
    kept.map(|(_, word)| (*word).to_owned()).collect()
}

/// An owner written after other words, as JavaScript writes it: none is `null`.
fn written(owner: Option<&str>) -> &str {
    owner.unwrap_or("null")
}

struct Builder<'a> {
    database: &'a Database,
    galaxy: &'a Galaxy,
    tech: IndexMap<String, f64>,
}

impl Builder<'_> {
    fn entry(&self, kind: usize, owner: Option<&str>, count: f64, record: Option<UnitPlace>) -> ForceEntry {
        let categories = strategic_categories(self.database, &self.galaxy.strategic, kind);
        let power = strategic_power(self.database, &self.galaxy.strategic, kind) * count;
        ForceEntry { kind, owner: owner.map(str::to_owned), power, categories, record }
    }

    fn tech_of(&self, owner: Option<&str>) -> f64 {
        let tech = self.tech.get(&key(owner)).copied().unwrap_or(0.0);
        if tech.is_nan() { 0.0 } else { tech + 0.0 }
    }

    fn spawns(&self, list: &mut Vec<ForceEntry>, kind: usize, owner: Option<&str>) {
        for spawn in starting_spawns(self.database, kind, self.tech_of(owner), false) {
            list.push(self.entry(spawn.kind, owner, spawn.count, None));
        }
    }
}

impl GalacticForces {
    /// The picture of a galaxy (`constructor`): each planet's space and ground power, the units alive, and the objects.
    #[must_use]
    pub fn new(database: &Database, galaxy: &Galaxy) -> Self {
        let tech = galaxy.players.iter().map(|player| (key(Some(&player.faction)), player.tech)).collect();
        let builder = Builder { database, galaxy, tech };
        let mut forces = Self {
            space: vec![Vec::new(); galaxy.planets.len()],
            ground: vec![Vec::new(); galaxy.planets.len()],
            ..Self::default()
        };
        for (at, planet) in galaxy.planets.iter().enumerate() {
            if let Some(station) = planet.station {
                let owner = station_owner(planet);
                builder.spawns(&mut forces.space[at], station, owner);
            }
            for (unit, record) in planet.garrison.iter().enumerate().filter(|(_, record)| !record.dead) {
                let place = UnitPlace::Garrison { planet: at, unit };
                let owner = record.owner.as_deref();
                let entry = builder.entry(record.kind, owner, 1.0, Some(place));
                forces.ground[at].push(entry);
                let owner = record.owner.clone();
                forces.units.push(ForceUnit { record: place, kind: record.kind, owner, planet: Some(at), fleet: None });
            }
            for (place, record) in structures(galaxy, at).filter(|(_, record)| !record.dead) {
                let Some(object) = database.types.at(record.kind) else { continue };
                let owner = record.owner.as_deref();
                let kind = force_kind(&object);
                if object.bool("Is_Special_Weapon_In_Space") == Some(true) || kind == Some(ForceKind::OrbitalStructure)
                {
                    let power = strategic_power(database, &galaxy.strategic, record.kind);
                    let categories = structure_categories(&object);
                    let entry = ForceEntry {
                        kind: record.kind,
                        owner: owner.map(str::to_owned),
                        power,
                        categories,
                        record: Some(place),
                    };
                    forces.space[at].push(entry);
                }
                if kind == Some(ForceKind::GroundStructure) {
                    builder.spawns(&mut forces.ground[at], record.kind, owner);
                }
            }
        }
        for (at, fleet) in galaxy.fleets.iter().enumerate() {
            for (unit, record) in fleet.units.iter().enumerate().filter(|(_, record)| !record.dead) {
                let kind = record.carries.unwrap_or(record.kind);
                let planet = usize::try_from(fleet.planet).ok().filter(|&planet| planet < galaxy.planets.len());
                let owner = ship_owner(record, fleet);
                let place = UnitPlace::Fleet { fleet: at, unit };
                let force = ForceUnit { record: place, kind, owner: owner.map(str::to_owned), planet, fleet: Some(at) };
                forces.units.push(force);
                if let Some(planet) = planet.filter(|_| fleet.leg.is_none()) {
                    let entry = builder.entry(kind, owner, 1.0, Some(place));
                    forces.space[planet].push(entry);
                    builder.spawns(&mut forces.space[planet], kind, owner);
                }
            }
        }
        forces.objects = forces.units.iter().map(|unit| unit.object()).collect();
        for (at, planet) in galaxy.planets.iter().enumerate() {
            let object = |kind: usize, owner: Option<&str>, record: Option<UnitPlace>| ForceObject {
                record,
                kind,
                owner: owner.map(str::to_owned),
                planet: Some(at),
            };
            forces.objects.push(object(planet.kind, planet.owner.as_deref(), None));
            if let Some(station) = planet.station {
                forces.objects.push(object(station, station_owner(planet), None));
            }
            for (place, record) in structures(galaxy, at).filter(|(_, record)| !record.dead) {
                forces.objects.push(object(record.kind, record.owner.as_deref(), Some(place)));
            }
        }
        forces
    }
}

impl GalacticForces {
    /// Whether a faction's own lists relate another to it (`related`).
    #[must_use]
    pub fn related(
        &self,
        database: &Database,
        galaxy: &Galaxy,
        owner: Option<&str>,
        other: Option<&str>,
        friendly: bool,
    ) -> bool {
        faction_related(database, &galaxy.strategic, owner, other, friendly)
    }

    fn kept(&self, id: String, work_out: impl FnOnce() -> f64) -> f64 {
        if let Some(&found) = self.aggregates.borrow().get(&id) {
            return found;
        }
        let value = work_out();
        self.aggregates.borrow_mut().insert(id, value);
        value
    }

    /// What an owner's ships in fleets cost to keep a frame (`maintenance`): each one's Build_Cost_Credits over its
    /// Build_Time_Seconds, made whole, times the Production_Speed_Factor, over 30, times its Maintenance_Cost and the
    /// faction's, where both the time and the cost are some.
    #[must_use]
    pub fn maintenance(&self, database: &Database, owner: Option<&str>) -> f64 {
        self.kept(format!("maintenance:{}", written(owner)), || {
            let faction = galaxy::given(owner).and_then(|owner| database.faction(owner));
            let faction = faction.and_then(|faction| faction.num("Maintenance_Cost")).unwrap_or(0.0);
            let factor = database.constants().num("Production_Speed_Factor").unwrap_or(1.0);
            let mut value = 0.0;
            for unit in
                self.units.iter().filter(|unit| unit.fleet.is_some() && key(unit.owner.as_deref()) == key(owner))
            {
                let Some(object) = database.types.at(unit.kind) else { continue };
                let time = object.num("Build_Time_Seconds").unwrap_or(0.0).trunc() * factor;
                let maintenance = object.num("Maintenance_Cost").unwrap_or(0.0) * faction;
                if some(time) && some(maintenance) {
                    value += object.num("Build_Cost_Credits").unwrap_or(0.0) / time / 30.0 * maintenance;
                }
            }
            value
        })
    }

    /// The power standing for or against an owner (`total`), in space or on the ground, of any of the categories named
    /// where some are, at a planet or everywhere.
    #[must_use]
    pub fn total(
        &self,
        database: &Database,
        galaxy: &Galaxy,
        side: Side<'_>,
        space: bool,
        categories: &[&str],
        planet: Option<usize>,
    ) -> f64 {
        let Side { owner, friendly } = side;
        let wanted: Vec<String> = categories.iter().map(|category| category.to_uppercase()).collect();
        let sum = |list: &[ForceEntry]| {
            let mut sum = 0.0;
            for entry in list {
                let mut hit = self.related(database, galaxy, owner, entry.owner.as_deref(), friendly);
                if hit && !wanted.is_empty() {
                    hit = wanted.iter().any(|category| entry.categories.contains(category));
                }
                sum += if hit { entry.power } else { 0.0 };
            }
            sum
        };
        let lists = if space { &self.space } else { &self.ground };
        match planet {
            Some(planet) => lists.get(planet).map_or(0.0, |list| sum(list)),
            None => lists.iter().fold(0.0, |total, list| total + sum(list)),
        }
    }

    /// Each planet's total summed, or the most of them and 0 (`aggregate`).
    #[must_use]
    pub fn aggregate(
        &self,
        database: &Database,
        galaxy: &Galaxy,
        side: Side<'_>,
        space: bool,
        categories: Option<&[&str]>,
        most: bool,
    ) -> f64 {
        let Side { owner, friendly } = side;
        let joined = categories.map(|categories| categories.join("|")).unwrap_or_default();
        let id = format!("{}:{friendly}:{space}:{joined}:{most}", owner.unwrap_or_default());
        self.kept(id, || {
            let lists = if space { &self.space } else { &self.ground };
            let named = categories.unwrap_or_default();
            let values = (0..lists.len()).map(|at| self.total(database, galaxy, side, space, named, Some(at)));
            if most { values.fold(0.0, js::max) } else { values.fold(0.0, |sum, value| sum + value) }
        })
    }

    /// The power an owner holds itself (`selfTotal`), in space or on the ground, of any of the categories named where
    /// some are: its units, planets, stations and structures (dead ones too) of the kind, and what each spawns at the
    /// owner's technology level exactly.
    #[must_use]
    pub fn self_total(
        &self,
        database: &Database,
        galaxy: &Galaxy,
        owner: Option<&str>,
        space: bool,
        categories: &[&str],
    ) -> f64 {
        let cache = &galaxy.strategic;
        let owner_key = key(owner);
        let tech = galaxy
            .players
            .iter()
            .find(|player| key(Some(&player.faction)) == owner_key)
            .map_or(0.0, |player| player.tech);
        let tech = if tech.is_nan() { 0.0 } else { tech + 0.0 };
        let mut kinds: Vec<usize> =
            self.units.iter().filter(|unit| key(unit.owner.as_deref()) == owner_key).map(|unit| unit.kind).collect();
        for planet in &galaxy.planets {
            if key(planet.owner.as_deref()) == owner_key {
                kinds.push(planet.kind);
            }
            if let Some(station) = planet.station.filter(|_| key(station_owner(planet)) == owner_key) {
                kinds.push(station);
            }
            let built = planet.ground_structures.iter().chain(&planet.orbital_structures);
            kinds.extend(built.filter(|unit| key(unit.owner.as_deref()) == owner_key).map(|unit| unit.kind));
        }
        let matches = |held: &IndexSet<String>| {
            categories.is_empty() || categories.iter().any(|category| held.contains(&category.to_uppercase()))
        };
        let mut power = 0.0;
        for kind in kinds {
            let Some(object) = database.types.at(kind) else { continue };
            let force = force_kind(&object);
            let ship = matches!(force, Some(ForceKind::Starship | ForceKind::Squadron));
            let special = object.bool("Is_Special_Weapon_In_Space") == Some(true);
            let own = if space {
                ship || force == Some(ForceKind::OrbitalStructure) || special
            } else {
                force == Some(ForceKind::Company)
            };
            let held = if space && !ship {
                structure_categories(&object)
            } else {
                strategic_categories(database, cache, kind)
            };
            if own && matches(&held) {
                power += strategic_power(database, cache, kind);
            }
            for spawn in starting_spawns(database, kind, tech, true) {
                if matches(&strategic_categories(database, cache, spawn.kind)) {
                    power += strategic_power(database, cache, spawn.kind) * spawn.count;
                }
            }
        }
        power
    }
}

/// A number JavaScript reads as true: not 0 and not a number.
fn some(number: f64) -> bool {
    number != 0.0 && !number.is_nan()
}

impl ForceUnit {
    fn object(&self) -> ForceObject {
        ForceObject { record: Some(self.record), kind: self.kind, owner: self.owner.clone(), planet: self.planet }
    }
}

/// A station's owner: its own where given, else the planet's.
fn station_owner(planet: &galaxy::Planet) -> Option<&str> {
    galaxy::given(planet.station_owner.as_deref()).or(planet.owner.as_deref())
}

/// A planet's ground structures, then its orbital ones, by place.
fn structures(galaxy: &Galaxy, planet: usize) -> impl Iterator<Item = (UnitPlace, &galaxy::GalacticUnit)> {
    let at = &galaxy.planets[planet];
    let ground = at
        .ground_structures
        .iter()
        .enumerate()
        .map(move |(unit, record)| (UnitPlace::GroundStructure { planet, unit }, record));
    let orbital = at
        .orbital_structures
        .iter()
        .enumerate()
        .map(move |(unit, record)| (UnitPlace::OrbitalStructure { planet, unit }, record));
    ground.chain(orbital)
}
