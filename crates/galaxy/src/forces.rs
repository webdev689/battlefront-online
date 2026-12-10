//! Forces placed in the galaxy (`galaxy.js`'s `forceKind`, `placeStartingForce`, `replaceFirstFleet`, `stampIds`,
//! `nameGalacticUnits` and `isHumanFaction`): what a type becomes when placed at a planet, the fleets it makes, and the
//! ids and names given what the galaxy holds.

use game::UnitNames;
use xml::{Database, Object};

use crate::politics::surface_reachable;
use crate::record::{Fleet, GalacticUnit, Galaxy, UnitPlace};
use crate::stealth::strategic_stealth;

/// What a type becomes when placed (`forceKind`), by the first of its behaviours in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceKind {
    /// A ground base, which placing passes over.
    Skip,
    Station,
    GroundStructure,
    OrbitalStructure,
    Company,
    Squadron,
    Starship,
}

const FORCE_KINDS: [(&str, ForceKind); 7] = [
    ("DUMMY_GROUND_BASE", ForceKind::Skip),
    ("DUMMY_STAR_BASE", ForceKind::Station),
    ("DUMMY_GROUND_STRUCTURE", ForceKind::GroundStructure),
    ("DUMMY_ORBITAL_STRUCTURE", ForceKind::OrbitalStructure),
    ("DUMMY_GROUND_COMPANY", ForceKind::Company),
    ("DUMMY_SPACE_FIGHTER_SQUADRON", ForceKind::Squadron),
    ("DUMMY_STARSHIP", ForceKind::Starship),
];

/// What a type becomes when placed (`forceKind`): none where its Behavior names no kind.
#[must_use]
pub fn force_kind(object: &Object<'_>) -> Option<ForceKind> {
    let behaviours: Vec<String> = object.list("Behavior").into_iter().map(str::to_uppercase).collect();
    FORCE_KINDS.iter().find(|(flag, _)| behaviours.iter().any(|behaviour| behaviour == flag)).map(|(_, kind)| *kind)
}

/// A fleet that entered orbit as forces were placed: the planet, its owner and the units it brought (none for a ship,
/// which the reference tells the story of before it is made).
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitEntry {
    pub planet: usize,
    pub owner: String,
    pub units: Vec<GalacticUnit>,
}

/// Whether two factions start allied: the same, or the first naming the second among its Allies, in capitals.
fn start_allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    let (a_key, b_key) = (a.unwrap_or("").to_uppercase(), b.unwrap_or("").to_uppercase());
    a_key == b_key
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| name.to_uppercase() == b_key))
}

fn new_fleet(galaxy: &mut Galaxy, planet: usize, owner: Option<&str>) -> usize {
    let planet = i64::try_from(planet).expect("a galaxy's planets are few");
    galaxy.fleets.push(Fleet { owner: owner.map(str::to_owned), planet, dest: -1, ..Fleet::default() });
    galaxy.fleets.len() - 1
}

fn type_only(kind: usize) -> GalacticUnit {
    GalacticUnit { kind, ..GalacticUnit::default() }
}

/// Places a type for a faction at a planet as the campaign starts it, or as production, a story or a respawn makes it
/// (`placeStartingForce`): a station takes the planet's station; a structure joins the planet's, a ground one where
/// its surface can be reached; a company lands in the garrison where it may, or else waits in orbit in a fleet of its
/// own on its transport; a ship or squadron makes a fleet of its own. A ground base, or a ground structure on a
/// surface out of reach, is passed over. The type's Create_Additional_Object is placed too, each type once. Where the
/// placed unit is, if it is one; fleets that entered orbit go to `entered`.
pub fn place_starting_force(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, Option<&str>, usize),
    entered: &mut Vec<OrbitEntry>,
) -> Option<UnitPlace> {
    place(galaxy, database, (planet, owner, kind), entered, &mut Vec::new())
}

fn place(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, Option<&str>, usize),
    entered: &mut Vec<OrbitEntry>,
    seen: &mut Vec<usize>,
) -> Option<UnitPlace> {
    let object = database.types.at(kind)?;
    let force = force_kind(&object);
    let open = surface_reachable(database, &galaxy.planets[planet]);
    if seen.contains(&kind) || (!open && matches!(force, Some(ForceKind::Skip | ForceKind::GroundStructure))) {
        return None;
    }
    seen.push(kind);
    let owned = |kind: usize| GalacticUnit { kind, owner: owner.map(str::to_owned), ..GalacticUnit::default() };
    let mut record = None;
    match force {
        Some(ForceKind::Station) => {
            let at = &mut galaxy.planets[planet];
            at.station = Some(kind);
            at.station_owner = owner.map(str::to_owned);
            at.space_level = object.num("Base_Level").unwrap_or(0.0);
        }
        Some(ForceKind::GroundStructure) => {
            let at = &mut galaxy.planets[planet];
            if open && at.ground_level.is_none_or(|level| level <= 5.0 || level.is_nan()) {
                at.ground_structures.push(owned(kind));
                record = Some(UnitPlace::GroundStructure { planet, unit: at.ground_structures.len() - 1 });
            }
        }
        Some(ForceKind::OrbitalStructure) => {
            let at = &mut galaxy.planets[planet];
            if at.space_level <= 5.0 || at.space_level.is_nan() {
                at.orbital_structures.push(owned(kind));
                record = Some(UnitPlace::OrbitalStructure { planet, unit: at.orbital_structures.len() - 1 });
            }
        }
        Some(ForceKind::Company) => record = place_company(galaxy, database, (planet, owner, kind), open, entered),
        Some(ForceKind::Squadron | ForceKind::Starship) => {
            entered.push(OrbitEntry { planet, owner: owner.unwrap_or_default().to_owned(), units: Vec::new() });
            let fleet = new_fleet(galaxy, planet, owner);
            let group = next_group(galaxy, planet);
            galaxy.fleets[fleet].units.push(GalacticUnit { group: Some(group), ..type_only(kind) });
            record = Some(UnitPlace::Fleet { fleet, unit: 0 });
        }
        Some(ForceKind::Skip) | None => {}
    }
    if let Some(extra) = database.object_type(object.str("Create_Additional_Object")) {
        place(galaxy, database, (planet, owner, extra.place()), entered, seen);
    }
    record
}

fn next_group(galaxy: &mut Galaxy, planet: usize) -> u32 {
    let at = &mut galaxy.planets[planet];
    at.fleet_seq += 1;
    at.fleet_seq
}

fn place_company(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, Option<&str>, usize),
    open: bool,
    entered: &mut Vec<OrbitEntry>,
) -> Option<UnitPlace> {
    let object = database.types.at(kind)?;
    let transport = object.list("Company_Transport_Unit").first().and_then(|name| database.object_type(name));
    let members: Vec<Object<'_>> =
        object.list("Company_Units").into_iter().filter_map(|name| database.object_type(name)).collect();
    let index = i64::try_from(planet).expect("a galaxy's planets are few");
    let hostile = galaxy.fleets.iter().any(|fleet| {
        fleet.planet == index
            && fleet.leg.is_none()
            && !start_allied(database, fleet.owner.as_deref(), owner)
            && fleet
                .units
                .iter()
                .any(|unit| !unit.dead && !strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
    });
    let stealthed = strategic_stealth(galaxy, database, &type_only(kind), None);
    let orbit =
        members.iter().any(|member| member.bool("Always_Spawn_In_Orbit") == Some(true)) && (stealthed || !hostile);
    let at = &galaxy.planets[planet];
    let surface = at
        .garrison
        .iter()
        .filter(|unit| !unit.dead && !strategic_stealth(galaxy, database, unit, unit.owner.as_deref()))
        .count();
    #[expect(clippy::cast_precision_loss, reason = "a garrison is far smaller than 2^52")]
    let room = (surface as f64) < database.constants().num("Max_Ground_Forces_On_Planet").unwrap_or(10.0);
    if open && !orbit && room {
        let garrison = &mut galaxy.planets[planet].garrison;
        garrison.push(GalacticUnit { kind, owner: owner.map(str::to_owned), ..GalacticUnit::default() });
        return Some(UnitPlace::Garrison { planet, unit: garrison.len() - 1 });
    }
    let fleet = new_fleet(galaxy, planet, owner);
    if let Some(transport) = transport
        && stealthed
        && !strategic_stealth(galaxy, database, &type_only(transport.place()), None)
    {
        let taken = |slot: u32| {
            galaxy.fleets.iter().enumerate().any(|(place, other)| {
                place != fleet && other.planet == index && other.leg.is_none() && other.slot.unwrap_or(0) == slot
            })
        };
        galaxy.fleets[fleet].slot = Some([1, 2].into_iter().find(|&slot| !taken(slot)).unwrap_or(0));
    }
    let group = next_group(galaxy, planet);
    let carrier = transport.map_or(kind, |transport| transport.place());
    let record = GalacticUnit { kind: carrier, carries: Some(kind), group: Some(group), ..GalacticUnit::default() };
    galaxy.fleets[fleet].units.push(record.clone());
    entered.push(OrbitEntry { planet, owner: owner.unwrap_or_default().to_owned(), units: vec![record] });
    Some(UnitPlace::Fleet { fleet, unit: 0 })
}

/// Moves the first fleet in orbit at a planet with units, or the first group of it, to a fleet of its own at the end
/// of the list, in its old slot where free, else the first free of 1, 2 and 0 (`replaceFirstFleet`). Its place.
pub fn replace_first_fleet(galaxy: &mut Galaxy, planet: usize) -> Option<usize> {
    let index = i64::try_from(planet).expect("a galaxy's planets are few");
    let first = galaxy
        .fleets
        .iter()
        .position(|fleet| fleet.planet == index && fleet.leg.is_none() && !fleet.units.is_empty())?;
    let group = galaxy.fleets[first].units[0].group;
    let old = galaxy.fleets[first].slot.unwrap_or(0);
    let owner = galaxy.fleets[first].owner.clone();
    let moving = if group.is_some() && galaxy.fleets[first].units.iter().any(|unit| unit.group != group) {
        let (units, rest) = galaxy.fleets[first].units.drain(..).partition(|unit| unit.group == group);
        galaxy.fleets[first].units = rest;
        Fleet { owner: owner.clone(), units, planet: index, dest: -1, ..Fleet::default() }
    } else {
        galaxy.fleets.remove(first)
    };
    let held = |slot: u32| {
        galaxy.fleets.iter().any(|fleet| {
            fleet.planet == index
                && fleet.leg.is_none()
                && fleet.owner == owner
                && !fleet.units.is_empty()
                && fleet.slot.unwrap_or(0) == slot
        })
    };
    let slot = [old, 1, 2, 0].into_iter().find(|&slot| slot <= 2 && !held(slot)).unwrap_or(0);
    galaxy.fleets.push(Fleet { slot: Some(slot), ..moving });
    Some(galaxy.fleets.len() - 1)
}

/// Gives every fleet and unit an id orders can name it by (`stampIds`): one with none, or one taken already, takes
/// the next; the next is past every id kept. Fleets and their units first, then each planet's garrison, ground and
/// orbital structures.
pub fn stamp_ids(galaxy: &mut Galaxy) {
    let mut seen = Vec::new();
    let mut next = galaxy.next_id.max(1);
    let mut stamp = |id: &mut Option<u32>| {
        match *id {
            Some(kept) if kept > 0 && !seen.contains(&kept) => {
                if kept >= next {
                    next = kept + 1;
                }
            }
            _ => {
                *id = Some(next);
                next += 1;
            }
        }
        seen.push(id.expect("stamped"));
    };
    for fleet in &mut galaxy.fleets {
        stamp(&mut fleet.id);
        for unit in &mut fleet.units {
            stamp(&mut unit.id);
        }
    }
    for planet in &mut galaxy.planets {
        let lists = [&mut planet.garrison, &mut planet.ground_structures, &mut planet.orbital_structures];
        for unit in lists.into_iter().flatten() {
            stamp(&mut unit.id);
        }
    }
    galaxy.next_id = next;
}

/// Gives every unit of the galaxy not yet looked at its name from the deal, or marks it as having none
/// (`nameGalacticUnits`), in the order `stamp_ids` goes. A deal not yet started starts from the galaxy's seed.
pub fn name_galactic_units(galaxy: &mut Galaxy, database: &Database, names: &mut UnitNames) {
    let random = galaxy.random.clone();
    let mut name = |unit: &mut GalacticUnit| {
        if unit.unit_name.is_none() {
            let type_name = database.types.at(unit.kind).map_or("", |object| object.name());
            unit.unit_name = Some(names.name_for(type_name, &random));
        }
    };
    for unit in galaxy.fleets.iter_mut().flat_map(|fleet| &mut fleet.units) {
        name(unit);
    }
    for planet in &mut galaxy.planets {
        let lists = [&mut planet.garrison, &mut planet.ground_structures, &mut planet.orbital_structures];
        for unit in lists.into_iter().flatten() {
            name(unit);
        }
    }
}

/// Whether a faction is played by a human (`isHumanFaction`): among the galaxy's humans, or else its active player, in
/// capitals.
#[must_use]
pub fn is_human_faction(galaxy: &Galaxy, faction: &str) -> bool {
    let id = faction.to_uppercase();
    !id.is_empty()
        && match &galaxy.humans {
            Some(humans) => humans.contains(&id),
            None => id == galaxy.active.to_uppercase(),
        }
}
