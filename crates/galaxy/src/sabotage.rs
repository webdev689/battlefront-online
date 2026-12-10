//! Sabotage (`galacticsabotage.js`): a hero lowering a planet's ground base or starbase, cancelling its production,
//! destroying a special structure of a corrupted planet, or halting its income.

use xml::{Database, Node};

use crate::economy::adjust_credits;
use crate::hero_respawn::schedule_hero_respawn;
use crate::record::{GalacticUnit, Galaxy, Planet, UnitPlace};

fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().trim().to_uppercase()
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
}

/// A value the reference reads as yes: yes, true or 1, in any case.
fn yes(value: Option<&str>) -> bool {
    matches!(value.unwrap_or_default().trim().to_lowercase().as_str(), "yes" | "true" | "1")
}

fn main_side(faction: Option<&str>) -> bool {
    ["REBEL", "EMPIRE", "UNDERWORLD"].contains(&key(faction).as_str())
}

fn friendly(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    same(a, b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| same(Some(name), b)))
}

fn live(units: &[GalacticUnit]) -> usize {
    units.iter().filter(|unit| !unit.dead).count()
}

/// The ground base's level as sabotage counts it: its live structures, at most 5.
fn ground_level(planet: &Planet) -> usize {
    live(&planet.ground_structures).min(5)
}

fn controller_of(planet: &Planet) -> Option<&str> {
    planet.political_owner.as_deref().or(planet.owner.as_deref())
}

/// A planet's live structures, ground then orbital (`structuresOf`).
#[must_use]
pub fn structures_of(planet: &Planet) -> Vec<UnitPlace> {
    let at = planet.index;
    let ground = planet.ground_structures.iter().enumerate().filter(|(_, unit)| !unit.dead);
    let orbital = planet.orbital_structures.iter().enumerate().filter(|(_, unit)| !unit.dead);
    ground
        .map(|(unit, _)| UnitPlace::GroundStructure { planet: at, unit })
        .chain(orbital.map(|(unit, _)| UnitPlace::OrbitalStructure { planet: at, unit }))
        .collect()
}

/// The structures sabotage may count at a planet: the ground's, and the orbit's where a starbase stands above 0.
fn countable(planet: &Planet) -> usize {
    let level = if planet.space_level.is_nan() { 0.0 } else { planet.space_level };
    live(&planet.ground_structures) + if level > 0.0 { live(&planet.orbital_structures) } else { 0 }
}

/// What sabotaging a structure costs (`sabotagePrice`): in the tutorial its own price, else Sabotage_Cost_Credits
/// times the ability's Sabotage_Cost_Increase_Factor (2) for each sabotage there before, rounded half away from 0;
/// -1 where it has no price.
#[must_use]
pub fn sabotage_price(
    database: &Database,
    ability: &Node,
    (planet, structure): (&Planet, usize),
    tutorial: bool,
) -> f64 {
    let Some(object) = database.types.at(structure) else { return -1.0 };
    let base = object.num("Sabotage_Cost_Credits").unwrap_or(0.0);
    if tutorial {
        let own = object.num("Tutorial_Sabotage_Cost_Credits").unwrap_or(0.0);
        return if own != 0.0 && !own.is_nan() { own } else { base };
    }
    if base <= 0.0 || base.is_nan() {
        return -1.0;
    }
    let factor = ability.num("Sabotage_Cost_Increase_Factor").unwrap_or(2.0);
    let price = libm::pow(factor, planet.sabotage_count) * base;
    if price < 0.0 { -js::round(-price) } else { js::round(price) }
}

/// What a sabotage may do at a planet (`sabotageOptions`), by code: 0 lower the ground base, 1 lower the starbase,
/// 2 cancel production, 3 destroy a special structure of a corrupted planet, 4 halt income from another of the sides
/// that sabotage; each where the ability can and there is something to do.
#[must_use]
pub fn sabotage_options(ability: &Node, planet: &Planet, owner: Option<&str>) -> Vec<u8> {
    let can = |tag: &str| yes(ability.val(tag));
    let level = if planet.space_level.is_nan() { 0.0 } else { planet.space_level };
    let producing = !planet.production.space.is_empty() || !planet.production.ground.is_empty();
    let controller = controller_of(planet);
    let mut out = Vec::new();
    if can("Can_Reduce_Ground_Base_Level") && ground_level(planet) > 0 {
        out.push(0);
    }
    if can("Can_Reduce_Starbase_Level") && planet.station.is_some() && level > 0.0 {
        out.push(1);
    }
    if can("Can_Cancel_Production") && producing {
        out.push(2);
    }
    if can("Can_Destroy_Special_Structure") && planet.current_corruption.unwrap_or(-1) != -1 && countable(planet) > 0 {
        out.push(3);
    }
    if can("Can_Halt_Credit_Production") && main_side(controller) && main_side(owner) && !same(controller, owner) {
        out.push(4);
    }
    out
}

/// Whether a hero may sabotage a planet with an ability (`canSabotageWith`): one controlled, not in the background,
/// not by a friend, where there is something to do.
#[must_use]
pub fn can_sabotage_with(database: &Database, owner: Option<&str>, planet: &Planet, ability: &Node) -> bool {
    let controller = controller_of(planet).filter(|name| !name.is_empty());
    controller.is_some()
        && !planet.background
        && !friendly(database, owner, controller)
        && !sabotage_options(ability, planet, owner).is_empty()
}

/// Destroys a structure (`drop`): it is dead and gone from the planet's lists.
fn drop_structure(galaxy: &mut Galaxy, place: UnitPlace) {
    match place {
        UnitPlace::GroundStructure { planet, unit } => drop(galaxy.planets[planet].ground_structures.remove(unit)),
        UnitPlace::OrbitalStructure { planet, unit } => drop(galaxy.planets[planet].orbital_structures.remove(unit)),
        _ => {}
    }
}

/// Sabotages a structure (`sabotageStructure`): unless free, where the actor's side can pay its price; one live at
/// the planet goes, the side pays and the hero leaves to respawn, and the planet counts one sabotage more. Whether it
/// went.
pub fn sabotage_structure(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, planet): (Option<(&GalacticUnit, Option<&str>)>, usize),
    (structure, price, free): (UnitPlace, f64, bool),
) -> bool {
    let owner = actor.and_then(|(_, owner)| owner);
    let player = actor.and_then(|_| galaxy.players.iter().find(|player| same(Some(&player.faction), owner)));
    if !free && player.is_none_or(|player| price < 0.0 || price > player.credits) {
        return false;
    }
    if !structures_of(&galaxy.planets[planet]).contains(&structure) {
        return false;
    }
    drop_structure(galaxy, structure);
    if !free && let Some((unit, owner)) = actor {
        if let Some(owner) = owner {
            adjust_credits(galaxy, database, owner, -price);
        }
        schedule_hero_respawn(galaxy, database, (unit, planet), (owner, None), (0.0, true));
    }
    galaxy.planets[planet].sabotage_count += 1.0;
    true
}

#[path = "sabotage_act.rs"]
mod act;
pub use act::{Sabotaged, activate_sabotage, sabotage_reward};
