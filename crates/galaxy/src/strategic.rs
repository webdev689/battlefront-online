//! What the AI and battles weigh a type by (`galacticforces.js`'s `strategicCategories`, `strategicPower`,
//! `tacticalPower`, `startingSpawns`, `factionRelated` and `orbitBlockaded`): its strategic categories and power, the
//! units it spawns at a technology level, and how factions' own lists relate them. The AI's picture of forces built on
//! these is the AI's (`crates/ai`); these live here, as auto-resolve and the story read them too.

use core::cell::RefCell;

use indexmap::{IndexMap, IndexSet};
use xml::{Database, Object};

use crate::record::{Galaxy, given};

/// What the reference keeps for the database's life, kept in the order first asked for: each type's categories and
/// power, and for each faction the owner it was first asked for, which it holds itself allied with. A type is kept
/// only once its members are, so a type among its own members' members reads as none, and which type is asked for
/// first can change what another holds, as in the reference.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StrategicCache {
    categories: RefCell<IndexMap<usize, IndexSet<String>>>,
    power: RefCell<IndexMap<usize, f64>>,
    allies: RefCell<IndexMap<usize, String>>,
}

/// A type's members (`members`): its Squadron_Units where it names any, else its Company_Units, those the database has.
fn members<'a>(database: &'a Database, object: &Object<'_>) -> Vec<Object<'a>> {
    let squadron = object.list("Squadron_Units");
    let names = if squadron.is_empty() { object.list("Company_Units") } else { squadron };
    names.into_iter().filter_map(|name| database.object_type(name)).collect()
}

/// A type's strategic categories (`strategicCategories`): its members' together, else its own CategoryMask's, in
/// capitals, in the order first met.
#[must_use]
pub fn strategic_categories(database: &Database, cache: &StrategicCache, kind: usize) -> IndexSet<String> {
    categories_of(database, cache, kind, &mut Vec::new())
}

fn categories_of(database: &Database, cache: &StrategicCache, kind: usize, seen: &mut Vec<usize>) -> IndexSet<String> {
    if let Some(found) = cache.categories.borrow().get(&kind) {
        return found.clone();
    }
    if seen.contains(&kind) {
        return IndexSet::new();
    }
    let Some(object) = database.types.at(kind) else { return IndexSet::new() };
    seen.push(kind);
    let units = members(database, &object);
    let mut categories: IndexSet<String> =
        if units.is_empty() { object.own_categories().into_iter().collect() } else { IndexSet::new() };
    for member in units {
        categories.extend(categories_of(database, cache, member.place(), seen));
    }
    seen.retain(|&other| other != kind);
    cache.categories.borrow_mut().insert(kind, categories.clone());
    categories
}

/// A type's strategic power (`strategicPower`): its members' summed at a single's precision, else its own
/// AI_Combat_Power at a single's precision, at least 0.
#[must_use]
pub fn strategic_power(database: &Database, cache: &StrategicCache, kind: usize) -> f64 {
    power_of(database, cache, kind, &mut Vec::new())
}

fn power_of(database: &Database, cache: &StrategicCache, kind: usize, seen: &mut Vec<usize>) -> f64 {
    if let Some(&found) = cache.power.borrow().get(&kind) {
        return found;
    }
    if seen.contains(&kind) {
        return 0.0;
    }
    let Some(object) = database.types.at(kind) else { return 0.0 };
    seen.push(kind);
    let units = members(database, &object);
    let power = if units.is_empty() {
        js::max(0.0, single(object.num("AI_Combat_Power").unwrap_or(0.0)))
    } else {
        units.iter().fold(0.0, |sum, member| single(sum + power_of(database, cache, member.place(), seen)))
    };
    seen.retain(|&other| other != kind);
    cache.power.borrow_mut().insert(kind, power);
    power
}

/// A number at a single's precision (`Math.fround`).
fn single(number: f64) -> f64 {
    f64::from(number as f32)
}

/// A type's power in a tactical battle (`tacticalPower`): its strategic power, but for a team (whose first member
/// Create_Team) the share of its members its Max_Squad_Size fields, at most all of them.
#[must_use]
pub fn tactical_power(database: &Database, cache: &StrategicCache, kind: usize) -> f64 {
    let power = strategic_power(database, cache, kind);
    let Some(object) = database.types.at(kind) else { return power };
    let company = object.list("Company_Units");
    let team = if company.is_empty() { object.list("Squadron_Units") } else { company };
    let creates = team.first().and_then(|name| database.object_type(name)).and_then(|first| first.bool("Create_Team"));
    if creates != Some(true) {
        return power;
    }
    let share = single(object.num("Max_Squad_Size").unwrap_or(0.0).trunc() / team.len() as f64);
    single(if share >= 0.0 { js::min(share, 1.0) } else { 0.0 } * power)
}

/// A unit a type spawns, and how many.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawn {
    pub kind: usize,
    pub count: f64,
}

/// What a type spawns at a technology level (`startingSpawns`): the pairs of type and count of its
/// Starting_Spawned_Units_Tech_ the level names (at most 5), else of each level below in turn until one names any;
/// only the level itself where exact. A count not a number is 0.
#[must_use]
pub fn starting_spawns(database: &Database, kind: usize, tech: f64, exact: bool) -> Vec<Spawn> {
    let mut spawns = Vec::new();
    let Some(object) = database.types.at(kind) else { return spawns };
    let mut level = js::min(tech, 5.0);
    while level >= 0.0 {
        let values = object.list(&format!("Starting_Spawned_Units_Tech_{}", js::number_text(level)));
        for pair in values.chunks_exact(2) {
            if let Some(spawned) = database.object_type(pair[0]) {
                let count = js::number(pair[1]);
                spawns.push(Spawn { kind: spawned.place(), count: if count.is_nan() { 0.0 } else { count + 0.0 } });
            }
        }
        if !spawns.is_empty() || exact {
            break;
        }
        level -= 1.0;
    }
    spawns
}

/// Whether a faction's own lists relate another to it (`factionRelated`): friendly where its Allies name the other,
/// or the other is the owner the faction was first asked for, as written in capitals; else enemies where its Enemies
/// name it. Owners compare in capitals, untrimmed; an owner that is no faction relates to none.
#[must_use]
pub fn faction_related(
    database: &Database,
    cache: &StrategicCache,
    owner: Option<&str>,
    other: Option<&str>,
    friendly: bool,
) -> bool {
    let Some(owner) = given(owner) else { return false };
    let Some(faction) = database.faction(owner) else { return false };
    let other = other.unwrap_or("").to_uppercase();
    let first = cache.allies.borrow_mut().entry(faction.place()).or_insert_with(|| owner.to_uppercase()).clone();
    let named = |list: &str| faction.list(list).into_iter().any(|name| name.to_uppercase() == other);
    if friendly { first == other || named("Allies") } else { named("Enemies") }
}

/// Whether a planet's orbit is held against it (`orbitBlockaded`): the first fleet there, not in a jump and with a
/// unit alive, decides: held where it or the planet has no owner, or the planet's owner is not its friend.
#[must_use]
pub fn orbit_blockaded(database: &Database, galaxy: &Galaxy, planet: usize) -> bool {
    let Some(at) = galaxy.planets.get(planet) else { return false };
    let mut orbiting = galaxy.fleets.iter().filter(|fleet| {
        fleet.planet == at.index as i64 && fleet.leg.is_none() && fleet.units.iter().any(|unit| !unit.dead)
    });
    orbiting.next().is_some_and(|fleet| {
        let (owner, other) = (given(at.owner.as_deref()), given(fleet.owner.as_deref()));
        owner.is_none() || other.is_none() || !faction_related(database, &galaxy.strategic, owner, other, true)
    })
}
