//! Raids (`raid.js`): whether a fleet is a raiding force, and whether it may raid a planet.

use xml::{Database, Object};

use crate::invasion::carried_company;
use crate::politics::surface_reachable;
use crate::prerequisites::planet_allows_company;
use crate::record::{Fleet, GalacticUnit, Galaxy};

fn key(name: &str) -> String {
    name.trim().to_uppercase()
}

fn friendly(database: &Database, a: Option<&str>, b: &str) -> bool {
    let a_key = key(a.unwrap_or_default());
    a_key == key(b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(name) == key(b)))
}

/// A constant's names, split at bars, commas and spaces, in capitals.
fn names(database: &Database, tag: &str) -> Vec<String> {
    let text = database.constants().str(tag).to_owned();
    text.split(|character| character == '|' || character == ',' || js::is_space(character))
        .filter(|name| !name.is_empty())
        .map(key)
        .collect()
}

fn masks_of(object: &Object<'_>) -> Vec<String> {
    object.list("CategoryMask").into_iter().map(key).collect()
}

/// A unit's categories (its company's, or its first member's where it names none) and whether it or a member is a
/// hero (`describe`).
fn describe(database: &Database, unit: &GalacticUnit) -> (Vec<String>, bool) {
    let Some(object) = database.types.at(carried_company(database, unit).unwrap_or(unit.kind)) else {
        return (Vec::new(), false);
    };
    let members: Vec<Object<'_>> =
        object.list("Company_Units").into_iter().filter_map(|name| database.object_type(name)).collect();
    let mut mask = masks_of(&object);
    if mask.is_empty()
        && let Some(first) = members.first()
    {
        mask = masks_of(first);
    }
    let hero = |object: &Object<'_>| {
        object.bool("Is_Named_Hero") == Some(true) || object.bool("Is_Generic_Hero") == Some(true)
    };
    let heroes = hero(&object) || members.iter().any(hero);
    (mask, heroes)
}

/// Whether a fleet is a raiding force (`isRaidForce`): units alive, all companies, of the faction raids need where
/// one is named; no more heroes than Raid_Force_Max_Heros; each of the free categories, or of the limited ones up to
/// Raid_Force_Max_Limited_Objects; and at least one limited.
#[must_use]
pub fn is_raid_force(database: &Database, fleet: &Fleet) -> bool {
    let units: Vec<&GalacticUnit> = fleet.units.iter().filter(|unit| !unit.dead).collect();
    if units.is_empty() {
        return false;
    }
    let constants = database.constants();
    let required = constants.str("Raid_Force_Required_Faction").trim().to_owned();
    if !required.is_empty() && key(fleet.owner.as_deref().unwrap_or_default()) != key(&required) {
        return false;
    }
    let (limited, free) = (
        names(database, "Raid_Force_Limited_Object_Category_Mask"),
        names(database, "Raid_Force_Free_Object_Category_Mask"),
    );
    let max_limited = constants.num("Raid_Force_Max_Limited_Objects").unwrap_or(0.0);
    let max_heroes = constants.num("Raid_Force_Max_Heros").unwrap_or(0.0);
    let (mut heroes, mut count) = (0.0, 0.0);
    for unit in units {
        if carried_company(database, unit).is_none() {
            return false;
        }
        let (mask, hero) = describe(database, unit);
        if hero {
            heroes += 1.0;
            if heroes > max_heroes {
                return false;
            }
        }
        if mask.iter().any(|name| free.contains(name)) {
            continue;
        }
        if !mask.iter().any(|name| limited.contains(name)) {
            return false;
        }
        count += 1.0;
        if count > max_limited {
            return false;
        }
    }
    count != 0.0
}

/// Whether a fleet may raid a planet (`raidCapable`): one elsewhere, not in the background, its surface reachable, not
/// held by a friend, the fleet a raiding force whose companies the planet all allows.
#[must_use]
pub fn raid_capable(galaxy: &Galaxy, database: &Database, fleet: usize, planet: usize) -> bool {
    let (Some(at), Some(raider)) = (galaxy.planets.get(planet), galaxy.fleets.get(fleet)) else { return false };
    if at.background
        || !surface_reachable(database, at)
        || raider.planet == i64::try_from(planet).unwrap_or(-1)
        || !is_raid_force(database, raider)
    {
        return false;
    }
    if let Some(owner) = at.owner.as_deref().filter(|owner| !owner.is_empty())
        && friendly(database, raider.owner.as_deref(), owner)
    {
        return false;
    }
    raider
        .units
        .iter()
        .all(|unit| carried_company(database, unit).is_none_or(|company| planet_allows_company(database, at, company)))
}
