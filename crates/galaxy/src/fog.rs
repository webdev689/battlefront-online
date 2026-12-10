//! The galaxy's fog of war (`galacticfog.js`): what each viewer knows of each planet, found by its fleets, held,
//! corrupted, spied on or told by a story; which units at a planet it may see; and which fleets in hyperspace.

use indexmap::IndexMap;
use xml::{CampaignData, Database};

use crate::economy::{benefits, neutral, planet_income};
use crate::record::{Fleet, GalacticUnit, Galaxy, Intel, Planet, Visibility, given};
use crate::stats::planet_credit_value;
use crate::stealth::strategic_stealth;

/// What a viewer sees at a planet (`VIS`).
pub mod vis {
    pub const OWNER: u32 = 1;
    pub const SPACE_LEVEL: u32 = 2;
    pub const GROUND_LEVEL: u32 = 4;
    pub const INCOME: u32 = 8;
    pub const FLEET_PRESENCE: u32 = 16;
    pub const FLEET_COUNT: u32 = 32;
    pub const FLEET_CONTENTS: u32 = 64;
    pub const GROUND_COUNT: u32 = 128;
    pub const GROUND_CONTENTS: u32 = 256;
    pub const SPECIAL: u32 = 512;
    pub const MINOR_HEROES: u32 = 0x2000;
    pub const MAJOR_HEROES: u32 = 0x4000;
    pub const INCOME_BREAKDOWN: u32 = 0x8000;
    pub const MOST_POWERFUL: u32 = 0x10000;
    pub const ALL: u32 = 0x9fff;
}

/// The sight levels a story may name (`LEVELS`), each its bits.
const LEVELS: [(&str, u32); 23] = [
    ("PLANET_OWNERSHIP", 0x1),
    ("STARBASE_LEVEL", 0x2),
    ("GROUND_BASE_LEVEL", 0x4),
    ("CREDIT_INCOME", 0x8),
    ("FLEET_PRESENCE", 0x10),
    ("NUM_FLEETS", 0x20),
    ("FLEET_CONTENTS", 0x40),
    ("NUM_GROUND_COMPANIES", 0x80),
    ("GROUND_COMPANY_CONTENTS", 0x100),
    ("SPECIAL_STRUCTURES", 0x200),
    ("POLITICAL_CONTROL", 0x400),
    ("POLITICAL_CONTROL_BREAKDOWN", 0x800),
    ("OBJECT_UNDER_PRODUCTION", 0x1000),
    ("ENEMY_MINOR_STEALTH_HEROES", 0x2000),
    ("ENEMY_MAJOR_STEALTH_HEROES", 0x4000),
    ("CREDIT_INCOME_BREAKDOWN", 0x8000),
    ("MOST_POWERFUL_SHIP", 0x10000),
    ("FORCE_SENSITIVE_HEROES", 0x20000),
    ("SUPER_WEAPONS", 0x40000),
    ("EVIL_DEFAULT", 0),
    ("GOOD_DEFAULT", 0x11),
    ("PLANET_OWNER", 0x9fff),
    ("MAXIMUM", 0xffff_ffff),
];

/// The sight a story's text names (`visibilityLevel`): its levels, split at bars and spaces, in any case; none where
/// it names none, or one there is not.
#[must_use]
pub fn visibility_level(text: Option<&str>) -> Option<u32> {
    let mut mask = 0;
    let mut any = false;
    for part in text.unwrap_or_default().split(|character| character == '|' || js::is_space(character)) {
        if part.is_empty() {
            continue;
        }
        let upper = part.to_uppercase();
        mask |= LEVELS.iter().find(|(name, _)| *name == upper)?.1;
        any = true;
    }
    any.then_some(mask)
}

/// Two factions alike, both named, in capitals.
fn same(a: Option<&str>, b: Option<&str>) -> bool {
    match (given(a), given(b)) {
        (Some(a), Some(b)) => a == b || a.to_uppercase() == b.to_uppercase(),
        _ => false,
    }
}

fn controller(planet: &Planet) -> Option<&str> {
    planet.political_owner.as_deref().or(planet.owner.as_deref())
}

fn allied_to(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    same(a, b)
        || given(a)
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| same(Some(name), b)))
}

/// What a viewer knows of a planet (`intelligence`).
#[must_use]
pub fn intelligence(galaxy: &Galaxy, planet: usize) -> Option<&Intel> {
    galaxy.visibility.as_ref().and_then(|visibility| visibility.planets.get(planet)).and_then(Option::as_ref)
}

/// Whether a viewer may see a unit at a planet (`unitVisible`): an observer and its allies see all; a structure where
/// the planet's special structures show (and its base is not hidden) or it is corrupted for the viewer; a hero where
/// heroes of its kind show or the planet is corrupted for the viewer, a stealthed one only so; else where the
/// planet's contents show. `owner` is the unit's own where none is given.
#[must_use]
pub fn unit_visible(
    galaxy: &Galaxy,
    database: &Database,
    (unit, owner): (&GalacticUnit, Option<&str>),
    viewer: Option<&str>,
    (planet, ground, structure): (usize, bool, bool),
) -> bool {
    if galaxy.observer || allied_to(database, owner, viewer) {
        return true;
    }
    let intel = intelligence(galaxy, planet);
    let mask = intel.map_or(0, |intel| intel.mask);
    let corrupted = galaxy.planets[planet].current_corruption.unwrap_or(-1) != -1 && benefits(database, viewer);
    if structure {
        if corrupted {
            return true;
        }
        let blocked = intel.is_some_and(|intel| if ground { intel.ground_blocked } else { intel.space_blocked });
        return mask & vis::SPECIAL != 0 && !blocked;
    }
    let object = database.types.at(unit.carries.unwrap_or(unit.kind));
    let yes = |key: &str| object.is_some_and(|object| object.bool(key) == Some(true));
    let (major, minor) = (yes("Is_Named_Hero"), yes("Is_Generic_Hero"));
    if major || minor {
        let seen = corrupted || mask & if major { vis::MAJOR_HEROES } else { vis::MINOR_HEROES } != 0;
        if strategic_stealth(galaxy, database, unit, owner) {
            return seen;
        }
        if seen {
            return true;
        }
    }
    intel.is_some_and(|intel| if ground { intel.ground_contents } else { intel.fleet_contents })
}

/// The owner a viewer is shown for a planet: its owner where found and known, else the neutral faction
/// (`displayOwner`).
#[must_use]
pub fn display_owner(galaxy: &Galaxy, database: &Database, planet: usize) -> Option<String> {
    let known = intelligence(galaxy, planet).is_some_and(|intel| intel.discovered && intel.owner_known);
    if known {
        return galaxy.planets[planet].owner.clone();
    }
    database
        .factions
        .iter()
        .find(|faction| faction.bool("Is_Neutral") == Some(true))
        .map(|faction| faction.name().to_owned())
}

/// The income a viewer is shown for a planet: what it earns where income shows, else its credit value
/// (`displayIncome`).
#[must_use]
pub fn display_income(
    galaxy: &Galaxy,
    data: (&Database, &CampaignData),
    planet: usize,
    orbit: Option<&IndexMap<usize, Vec<usize>>>,
) -> f64 {
    let at = &galaxy.planets[planet];
    if intelligence(galaxy, planet).is_some_and(|intel| intel.income) {
        return planet_income(galaxy, data, at, at.owner.as_deref(), orbit, None);
    }
    if at.destroyed {
        data.0.types.at(at.kind).and_then(|kind| kind.num("Planet_Destroyed_Credit_Value")).unwrap_or(0.0)
    } else {
        planet_credit_value(data.0, at)
    }
}

/// The owner a viewer is shown on a planet's links: its owner where known, else the one it remembers
/// (`connectionOwner`).
#[must_use]
pub fn connection_owner(galaxy: &Galaxy, planet: usize) -> Option<String> {
    let intel = intelligence(galaxy, planet);
    if intel.is_some_and(|intel| intel.owner_known) {
        galaxy.planets[planet].owner.clone()
    } else {
        intel.and_then(|intel| intel.remembered_owner.clone())
    }
}

/// Each planet's neighbours a fleet there could see: planets not in the background within MaximumFleetMovementDistance
/// (every one where that is 0), and those a trade route joins (`neighbours`).
fn neighbours(galaxy: &Galaxy, database: &Database) -> Vec<Vec<usize>> {
    let range = database.constants().num("MaximumFleetMovementDistance").unwrap_or(100.0);
    let planets = &galaxy.planets;
    let mut list: Vec<Vec<usize>> = vec![Vec::new(); planets.len()];
    let add = |list: &mut Vec<Vec<usize>>, a: usize, b: usize| {
        if !list[a].contains(&b) {
            list[a].push(b);
        }
    };
    for first in 0..planets.len() {
        for second in first + 1..planets.len() {
            let (a, b) = (&planets[first], &planets[second]);
            if a.background || b.background {
                continue;
            }
            if range == 0.0 || distance_squared(a.pos, b.pos) < range * range {
                add(&mut list, first, second);
                add(&mut list, second, first);
            }
        }
    }
    for route in &galaxy.routes {
        add(&mut list, route.a, route.b);
        add(&mut list, route.b, route.a);
    }
    list
}

fn distance_squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).fold(0.0, |sum, axis| {
        let offset = a[axis] - b[axis];
        sum + offset * offset
    })
}

/// What the viewer's own planets, stations, structures, companies and ships let it spy at each planet: a spy of no
/// range at its own planet, else at each planet not in the background within its range (`spyMasks`).
fn spy_masks(galaxy: &Galaxy, database: &Database, viewer: Option<&str>, orbit: &[Vec<usize>]) -> Vec<u32> {
    let mut masks = vec![0_u32; galaxy.planets.len()];
    let mut grant = |kind: usize, at: &Planet| {
        for spy in galaxy.effects.effects(database, kind).spies {
            if spy.range <= 0.0 {
                masks[at.index] |= spy.mask;
            } else {
                for planet in galaxy.planets.iter().filter(|planet| !planet.background) {
                    if distance_squared(planet.pos, at.pos) < spy.range * spy.range {
                        masks[planet.index] |= spy.mask;
                    }
                }
            }
        }
    };
    for planet in &galaxy.planets {
        if same(planet.owner.as_deref(), viewer) {
            grant(planet.kind, planet);
        }
        if let Some(station) = planet.station
            && same(given(planet.station_owner.as_deref()).or(planet.owner.as_deref()), viewer)
        {
            grant(station, planet);
        }
        let units = planet.ground_structures.iter().chain(&planet.orbital_structures).chain(&planet.garrison);
        for unit in units.filter(|unit| same(unit.owner.as_deref(), viewer)) {
            grant(unit.kind, planet);
        }
        for fleet in orbit[planet.index].iter().map(|&place| &galaxy.fleets[place]) {
            if same(fleet.owner.as_deref(), viewer) {
                for unit in &fleet.units {
                    grant(unit.carries.unwrap_or(unit.kind), planet);
                }
            }
        }
    }
    masks
}

/// Whether fog is kept for each human (`tracked`): in a game of humans.
fn tracked(galaxy: &Galaxy) -> bool {
    galaxy.humans.as_ref().is_some_and(|humans| !humans.is_empty())
}

/// Steps a viewer's fog by some frames (`stepVisibility`), first making the galaxy's view the viewer's where it is
/// another's: in a game of humans, keeping the other's fog and taking up the viewer's own; else keeping only what was
/// found.
pub fn step_visibility(galaxy: &mut Galaxy, database: &Database, viewer: &str, frames: f64) {
    let held = galaxy.visibility.as_ref().is_some_and(|state| same(Some(state.viewer.as_str()), Some(viewer)));
    if !held {
        let state = if tracked(galaxy) {
            let by = galaxy.visibility_by_faction.get_or_insert_with(IndexMap::new);
            if let Some(old) = galaxy.visibility.take().filter(|old| !old.viewer.is_empty()) {
                by.insert(old.viewer.to_uppercase(), old);
            }
            let mut state = by.shift_remove(&viewer.to_uppercase()).unwrap_or_default();
            viewer.clone_into(&mut state.viewer);
            state
        } else {
            let kept = galaxy.visibility.as_ref().map_or_else(Vec::new, |old| {
                let found = |intel: &Option<Intel>| intel.as_ref().is_some_and(|intel| intel.discovered);
                old.planets.iter().map(|intel| Some(Intel { discovered: found(intel), ..Intel::default() })).collect()
            });
            Visibility { viewer: viewer.to_owned(), planets: kept, ..Visibility::default() }
        };
        galaxy.visibility = Some(state);
    }
    let mut state = galaxy.visibility.take().unwrap_or_default();
    advance(galaxy, database, &mut state, viewer, frames);
    galaxy.visibility = Some(state);
}

/// Steps the fog of each other human by some frames, in a game of humans (`stepOtherVisibility`).
pub fn step_other_visibility(galaxy: &mut Galaxy, database: &Database, frames: f64) {
    if !tracked(galaxy) {
        return;
    }
    galaxy.visibility_by_faction.get_or_insert_with(IndexMap::new);
    let viewing = galaxy.visibility.as_ref().map(|state| state.viewer.clone());
    for faction in galaxy.humans.clone().unwrap_or_default() {
        if same(Some(faction.as_str()), viewing.as_deref()) {
            continue;
        }
        let name = database.faction(&faction).map_or_else(|| faction.clone(), |object| object.name().to_owned());
        let by = galaxy.visibility_by_faction.get_or_insert_with(IndexMap::new);
        let label = faction.to_uppercase();
        let mut state =
            by.get(&label).cloned().unwrap_or_else(|| Visibility { viewer: name.clone(), ..Visibility::default() });
        advance(galaxy, database, &mut state, &name, frames);
        galaxy.visibility_by_faction.get_or_insert_with(IndexMap::new).insert(label, state);
    }
}

/// What a viewer's units at a planet let it know there.
struct Sight {
    corrupted: bool,
    own_orbit: bool,
    min_level: f64,
}

/// Fills what a viewer sees at a planet from its mask (the planet loop's second half of `advance`).
fn see(database: &Database, planet: &Planet, viewer: &str, intel: &mut Intel, sight: &Sight) {
    let viewer = Some(viewer);
    let mask = intel.mask;
    let kind = database.types.at(planet.kind);
    let flag = |key: &str| kind.as_ref().is_some_and(|kind| kind.bool(key) == Some(true));
    let ground_owner = planet.ground_structures.first().and_then(|unit| unit.owner.as_deref());
    let space_owner = planet.station.and(given(planet.station_owner.as_deref()).or(planet.owner.as_deref()));
    let blocked = |stealth: &str, owner: Option<&str>| {
        flag(stealth) && given(owner).is_some() && !same(owner, viewer) && !sight.corrupted
    };
    let (ground_blocked, space_blocked) =
        (blocked("Planet_Groundbase_Stealth", ground_owner), blocked("Planet_Starbase_Stealth", space_owner));
    let structures = planet.ground_structures.iter().filter(|unit| same(unit.owner.as_deref(), ground_owner)).count();
    #[expect(clippy::cast_precision_loss, reason = "a count of structures")]
    let ground_level = structures.min(5) as f64;
    let space_level = if planet.space_level.is_nan() { 0.0 } else { planet.space_level };
    let any = |bits: u32| mask & bits != 0;
    intel.ground_blocked = ground_blocked;
    intel.space_blocked = space_blocked;
    intel.ground_level =
        !ground_blocked && (any(vis::GROUND_LEVEL) || same(ground_owner, viewer) || ground_level >= sight.min_level);
    intel.space_level =
        !space_blocked && (any(vis::SPACE_LEVEL) || same(space_owner, viewer) || space_level >= sight.min_level);
    intel.ground_contents = !ground_blocked && any(vis::GROUND_CONTENTS);
    intel.ground_count = !ground_blocked && any(vis::GROUND_CONTENTS | vis::GROUND_COUNT);
    intel.fleet_contents = !space_blocked && any(vis::FLEET_CONTENTS);
    intel.fleet_count = !space_blocked && any(vis::FLEET_CONTENTS | vis::FLEET_COUNT);
    intel.fleet_presence = !space_blocked && any(vis::FLEET_CONTENTS | vis::FLEET_COUNT | vis::FLEET_PRESENCE);
    intel.fleet_overlay = !space_blocked && any(vis::FLEET_CONTENTS | vis::FLEET_COUNT | vis::MOST_POWERFUL);
    intel.income = any(vis::INCOME | vis::INCOME_BREAKDOWN);
    intel.owner_known = sight.corrupted
        || same(controller(planet), viewer)
        || (!flag("Planet_Groundbase_Stealth")
            && ((!flag("Planet_Starbase_Stealth") && any(vis::OWNER)) || sight.own_orbit))
        || (intel.space_level && space_level > 0.0)
        || (intel.ground_level && ground_level > 0.0)
        || (intel.ground_contents && !planet.garrison.is_empty());
}

/// Steps a viewer's fog by some frames (`advance`): each planet the viewer holds with political control, finds
/// corrupted, or has watched with an unstealthed fleet for longer than the reveal delay is found, and with it, where
/// planets reveal themselves, each neighbour; at each, what it sees is its own and its target's planets' all, a good
/// side's baseline, its spies', its stories' and a corrupted planet's all, less what a stealthy base hides. Whether a
/// planet was found is told on the next step of a whole frame.
fn advance(galaxy: &Galaxy, database: &Database, state: &mut Visibility, viewer: &str, frames: f64) {
    state.clock += frames;
    let ticks = (state.clock + 1e-8).floor();
    state.clock -= ticks;
    let known: Vec<bool> =
        state.planets.iter().map(|intel| intel.as_ref().is_some_and(|intel| intel.discovered)).collect();
    let faction = database.faction(viewer);
    let min_level = faction.as_ref().and_then(|faction| faction.num("Minimum_Visible_Base_Level")).unwrap_or(1.0);
    let baseline = if same(Some(viewer), Some("Rebel")) || same(Some(viewer), Some("Underworld")) { 0x11 } else { 0 };
    let mut orbit: Vec<Vec<usize>> = vec![Vec::new(); galaxy.planets.len()];
    for (place, fleet) in galaxy.fleets.iter().enumerate() {
        if let Ok(planet) = usize::try_from(fleet.planet)
            && fleet.leg.is_none()
            && !fleet.units.is_empty()
            && planet < orbit.len()
        {
            orbit[planet].push(place);
        }
    }
    let spies = spy_masks(galaxy, database, Some(viewer), &orbit);
    let adjacent = neighbours(galaxy, database);
    let limit = 30.0 * database.constants().num("Planet_Reveal_Delay_Time").unwrap_or(0.5);
    let cap = limit.floor() + 1.0;
    let viewing = Some(viewer);
    let mut qualified = Vec::new();
    for planet in &galaxy.planets {
        if state.planets.len() <= planet.index {
            state.planets.resize(planet.index + 1, None);
        }
        let intel = state.planets[planet.index]
            .get_or_insert_with(|| Intel { discovered: planet.story_revealed, ..Intel::default() });
        if planet.background {
            intel.discovered = true;
            continue;
        }
        if galaxy.observer {
            intel.discovered = true;
        }
        let corrupted = planet.current_corruption.unwrap_or(-1) != -1 && benefits(database, viewing);
        let own_orbit: Vec<&Fleet> = orbit[planet.index]
            .iter()
            .map(|&place| &galaxy.fleets[place])
            .filter(|fleet| same(fleet.owner.as_deref(), viewing))
            .collect();
        let present = own_orbit.iter().any(|fleet| {
            fleet.units.iter().any(|unit| !strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
        });
        let strength = if neutral(database, controller(planet)) { 0.0 } else { 1.0 };
        let mut direct = (strength > 0.0 && same(controller(planet), viewing)) || corrupted;
        if !present {
            intel.reveal_frames = 0.0;
        } else if !direct {
            direct = ticks > 0.0 && (intel.reveal_frames > limit || intel.reveal_frames + ticks > cap);
            intel.reveal_frames = js::min(cap, intel.reveal_frames + ticks);
        }
        if direct {
            intel.discovered = true;
            qualified.push(planet.index);
        }
        let target = planet.political_target_owner.as_deref().or(controller(planet));
        let mut mask = if galaxy.observer || same(target, viewing) { vis::ALL } else { baseline } | spies[planet.index];
        for modifier in &planet.visibility_modifiers {
            if same(modifier.owner.as_deref(), viewing) && modifier.expires.is_none_or(|expires| expires > galaxy.time)
            {
                mask |= modifier.mask;
            }
        }
        if corrupted {
            mask |= vis::ALL;
        }
        if intel.mask & vis::OWNER != 0 && mask & vis::OWNER == 0 {
            intel.remembered_owner = controller(planet).map(str::to_owned);
        }
        intel.mask = mask;
        let sight = Sight { corrupted, own_orbit: !own_orbit.is_empty(), min_level };
        see(database, planet, viewer, intel, &sight);
    }
    if galaxy.auto_reveal != Some(false) {
        for &found in &qualified {
            for &next in &adjacent[found] {
                if let Some(Some(intel)) = state.planets.get_mut(next) {
                    intel.discovered = true;
                }
            }
        }
    }
    let revealed = galaxy.planets.iter().enumerate().any(|(place, planet)| {
        let found = state.planets.get(place).and_then(Option::as_ref).is_some_and(|intel| intel.discovered);
        !planet.background && found && !known.get(place).copied().unwrap_or(false)
    });
    state.revealed = ticks > 0.0 && (revealed || state.reveal_pending);
    state.reveal_pending = if ticks > 0.0 { false } else { state.reveal_pending || revealed };
}

/// Whether a stealth test as `every` passes it holds for each unit: the reference hands each unit its place as owner,
/// so the first is tested by its type alone and the rest as for an owner no player is.
fn all_stealthed(galaxy: &Galaxy, database: &Database, fleet: &Fleet) -> bool {
    fleet.units.iter().enumerate().all(|(place, unit)| {
        let owner = (place > 0).then(|| place.to_string());
        strategic_stealth(galaxy, database, unit, owner.as_deref())
    })
}

/// Whether a viewer sees a fleet in hyperspace (`visibleTransit`): its own, or bound for the viewer's planet and not
/// all stealthed; else, where either end is found and not all stealthed, within the bribery reveal range of a planet
/// of corruption 5 for a side that gains from corruption, or within the hyperspace reveal range of a planet of the
/// viewer's whose corruption is not 0.
#[must_use]
pub fn visible_transit(galaxy: &Galaxy, database: &Database, fleet: &Fleet, viewer: Option<&str>) -> bool {
    let Some(leg) = &fleet.leg else { return false };
    if galaxy.observer || same(fleet.owner.as_deref(), viewer) {
        return true;
    }
    let stealthed = all_stealthed(galaxy, database, fleet);
    let hidden = !fleet.units.is_empty() && stealthed;
    let owner_of = |place: usize| galaxy.planets.get(place).and_then(|planet| planet.owner.as_deref());
    if !hidden && same(owner_of(leg.b), viewer) {
        return true;
    }
    let found = |place: usize| intelligence(galaxy, place).is_some_and(|intel| intel.discovered);
    if (!found(leg.a) && !found(leg.b)) || stealthed {
        return false;
    }
    let gains = benefits(database, viewer);
    let bribery = database.constants().num("Bribery_Fleet_Reveal_Range").unwrap_or(0.0);
    let position = fleet.pos.unwrap_or([f64::NAN; 3]);
    let near = |planet: &Planet, range: f64| distance_squared(position, planet.pos) < range * range;
    galaxy.planets.iter().any(|planet| {
        let corruption = planet.current_corruption.unwrap_or(-1);
        if gains && corruption == 5 {
            return near(planet, bribery);
        }
        let range =
            database.types.at(planet.kind).and_then(|kind| kind.num("Hyperspace_Fleet_Reveal_Range")).unwrap_or(0.0);
        same(planet.owner.as_deref(), viewer) && corruption != 0 && near(planet, range)
    })
}
