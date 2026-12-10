//! Relations between factions (`galacticrelation.js`): allied, enemies or neutral, as the factions' files give them or
//! a story set them, whether a fleet is hidden, and whether a faction meets enemies at a planet.

use js::trim;
use xml::Database;

use crate::record::{Fleet, Galaxy, given};
use crate::stealth::strategic_stealth;

/// Allied, or the same faction.
pub const ALLIED: i32 = 0;
pub const ENEMIES: i32 = 1;
/// Where either side is neutral.
pub const NEUTRAL: i32 = 2;

/// A faction's name as relations key it: trimmed, in capitals.
fn faction_key(name: &str) -> String {
    trim(name).to_uppercase()
}

fn pair_key(a: Option<&str>, b: Option<&str>) -> String {
    format!("{}|{}", faction_key(a.unwrap_or("")), faction_key(b.unwrap_or("")))
}

/// The relation a story set between two factions, if any (`diplomacy`).
#[must_use]
pub fn diplomacy(galaxy: &Galaxy, a: Option<&str>, b: Option<&str>) -> Option<i32> {
    galaxy.diplomacy.get(&pair_key(a, b)).copied()
}

/// Sets how one faction holds another, as a story does (`setRelation`); nothing for a faction not named, or itself.
pub fn set_relation(galaxy: &mut Galaxy, a: Option<&str>, b: Option<&str>, relation: i32) {
    let (Some(first), Some(second)) = (given(a), given(b)) else { return };
    if faction_key(first) == faction_key(second) {
        return;
    }
    galaxy.diplomacy.insert(pair_key(a, b), relation);
}

/// How one faction holds another (`relation`): allied to itself and to none; else as a story set it; else neutral
/// where either is a neutral faction, enemies where the first names the second among its Enemies, allied among its
/// Allies; else no relation.
#[must_use]
pub fn relation(galaxy: &Galaxy, database: &Database, a: Option<&str>, b: Option<&str>) -> Option<i32> {
    let (Some(first), Some(second)) = (given(a), given(b)) else { return Some(ALLIED) };
    if faction_key(first) == faction_key(second) {
        return Some(ALLIED);
    }
    if let Some(set) = diplomacy(galaxy, a, b) {
        return Some(set);
    }
    let (from, to) = (database.faction(first), database.faction(second));
    let neutral =
        |faction: &Option<xml::Object<'_>>| faction.is_some_and(|faction| faction.bool("Is_Neutral") == Some(true));
    if neutral(&from) || neutral(&to) {
        return Some(NEUTRAL);
    }
    let names =
        |key: &str| from.is_some_and(|from| from.list(key).iter().any(|name| faction_key(name) == faction_key(second)));
    if names("Enemies") {
        Some(ENEMIES)
    } else if names("Allies") {
        Some(ALLIED)
    } else {
        None
    }
}

/// Whether one faction holds another an enemy (`enemy`).
#[must_use]
pub fn enemy(galaxy: &Galaxy, database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    relation(galaxy, database, a, b) == Some(ENEMIES)
}

/// Whether a fleet is hidden: it has units, and all are stealthed for its owner (`hidden`).
#[must_use]
pub fn hidden(galaxy: &Galaxy, database: &Database, fleet: &Fleet) -> bool {
    !fleet.units.is_empty()
        && fleet.units.iter().all(|unit| strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
}

/// Whether a faction meets an enemy at a planet (`conflictAt`): an enemy's station that stands, or another fleet in
/// orbit there, not hidden, with a unit alive, of a faction it holds an enemy. A hidden fleet meets none.
#[must_use]
pub fn conflict_at(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
    fleet: Option<usize>,
) -> bool {
    if fleet.is_some_and(|fleet| hidden(galaxy, database, &galaxy.fleets[fleet])) {
        return false;
    }
    let at = &galaxy.planets[planet];
    let holder = given(at.station_owner.as_deref()).or(at.owner.as_deref());
    if at.station.is_some() && at.space_level > 0.0 && enemy(galaxy, database, holder, owner) {
        return true;
    }
    galaxy.fleets.iter().enumerate().any(|(place, other)| {
        Some(place) != fleet
            && usize::try_from(other.planet) == Ok(planet)
            && other.leg.is_none()
            && other.units.iter().any(|unit| !unit.dead)
            && !hidden(galaxy, database, other)
            && enemy(galaxy, database, owner, other.owner.as_deref())
    })
}
