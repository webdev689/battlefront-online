//! Destroying planets and the abilities a hero uses on the ground (`planetdestruction.js`): whether a type can destroy
//! a planet, where it may, destroying it, the political abilities, and every ground-activated ability a hero holds
//! ([`ground_activated`]). The story's part (`destroyPlanetStory`) is the story's.

use xml::{Database, Node, Object};

use crate::corruption::clear_siphon;
use crate::hero_respawn::{ability_respawn_time, schedule_hero_respawn};
use crate::politics::add_political_effect;
use crate::record::{GalacticUnit, Galaxy};
use crate::stealth::strategic_stealth;
use crate::victory::{Victory, allied, campaign_planet, target_owner};

#[path = "ground_activated.rs"]
mod ground;

pub use ground::{GroundActivated, GroundContext, GroundOutcome, ground_activated};

/// A name as planet destruction compares it: in capitals, untrimmed (`key`).
fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

fn yes(value: Option<&str>) -> bool {
    matches!(value.unwrap_or_default().trim().to_lowercase().as_str(), "yes" | "true" | "1")
}

/// Whether a type, or a member of its company, holds a ground-activated planet destruction ability
/// (`hasPlanetDestruction`).
#[must_use]
pub fn has_planet_destruction(database: &Database, object: &Object<'_>) -> bool {
    let members = object.list("Company_Units").into_iter().filter_map(|name| database.object_type(name));
    core::iter::once(*object).chain(members).any(|kind| {
        kind.sub("Abilities").iter().any(|block| {
            block.children.iter().any(|ability| {
                key(Some(&ability.tag)) == "PLANET_DESTRUCTION_ABILITY"
                    && key(Some(ability.val("Activation_Style").unwrap_or("Ground_Activated"))) == "GROUND_ACTIVATED"
            })
        })
    })
}

/// Whether a hero may destroy a planet (`planetDestructionAllowed`): one counting for victory, not destroyed, not
/// turning to the hero's side, the hero alive; and, unless the hero ignores it, no fleet in orbit not the hero's ally
/// with a unit alive and seen.
#[must_use]
pub fn planet_destruction_allowed(
    galaxy: &Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
) -> bool {
    let Some(at) = galaxy.planets.get(planet) else { return false };
    if !campaign_planet(database, at) || at.destroyed || actor.dead || allied(database, owner, target_owner(at)) {
        return false;
    }
    actor.contested_space_ignored
        || !galaxy.fleets.iter().any(|fleet| {
            usize::try_from(fleet.planet).is_ok_and(|here| here == planet)
                && fleet.leg.is_none()
                && fleet
                    .units
                    .iter()
                    .any(|unit| !unit.dead && !strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
                && !allied(database, owner, fleet.owner.as_deref())
        })
}

/// What dies with a planet: its garrison, ground structures and the structures left from battles, in that order.
#[must_use]
pub fn planet_records(galaxy: &Galaxy, planet: usize) -> Vec<GalacticUnit> {
    let at = &galaxy.planets[planet];
    let structures = at.tactical_structures.iter().map(|structure| GalacticUnit {
        kind: structure.kind,
        owner: structure.owner.clone(),
        ..GalacticUnit::default()
    });
    at.garrison.iter().chain(&at.ground_structures).cloned().chain(structures).collect()
}

/// Destroys a planet (`destroyPlanet`), unless it is destroyed: its garrison, ground structures and structures left
/// from battles die, each hero among them to respawn; its ground base, structure slots, corruption and siphon are
/// gone. Whether it was destroyed. The turn tells the story first, then the battle, the battles, the AI and the
/// client; the reference's `corruptionOwner` of -1 is only saved, and is not kept.
pub fn destroy_planet(galaxy: &mut Galaxy, database: &Database, planet: usize) -> bool {
    if galaxy.planets.get(planet).is_none_or(|at| at.destroyed) {
        return false;
    }
    let records = planet_records(galaxy, planet);
    for record in &records {
        schedule_hero_respawn(galaxy, database, (record, planet), (record.owner.as_deref(), None), (0.0, false));
    }
    let at = &mut galaxy.planets[planet];
    at.garrison.clear();
    at.ground_structures.clear();
    at.tactical_structures.clear();
    at.ground_level = Some(0.0);
    at.structure_slots = Some(0.0);
    at.current_corruption = Some(-1);
    clear_siphon(at);
    at.destroyed = true;
    true
}

/// Destroys a planet with a hero's ability (`activatePlanetDestruction`), where it may: where the planet's owner's
/// Faction_Leader is among its garrison's companies and the hero's side plays to 7, the hero's side wins it. Whether it
/// was destroyed; the turn plays the refusal, the ability's sound and its effect.
pub fn activate_planet_destruction(
    galaxy: &mut Galaxy,
    database: &Database,
    victory: Option<&mut Victory>,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
) -> bool {
    if !planet_destruction_allowed(galaxy, database, (actor, owner, planet)) {
        return false;
    }
    let at = &galaxy.planets[planet];
    let leader = at
        .owner
        .as_deref()
        .and_then(|holder| database.faction(holder))
        .map(|faction| faction.str("Faction_Leader").trim())
        .unwrap_or_default();
    if let Some(victory) = victory
        && !leader.is_empty()
        && victory.registered(7, owner).is_some()
        && at.garrison.iter().any(|unit| {
            !unit.dead
                && database.types.at(unit.carries.unwrap_or(unit.kind)).is_some_and(|object| {
                    object.list("Company_Units").iter().any(|name| key(Some(name)) == key(Some(leader)))
                })
        })
    {
        victory.declare_condition(7, owner, 30.0, false);
    }
    destroy_planet(galaxy, database, planet)
}

/// Uses a political ability on a planet (`activatePolitical`): a bonus (group 3) on a planet the hero's side holds;
/// sabotage (group 14) on one not its or its ally's, which a vigilant planet refuses a generic hero. Neither on a planet
/// destroyed or in the background. Done, a hero whose ability Causes_Despawn leaves to respawn by the ability's time.
/// Whether it was done; the turn tells the story it landed, and the vigilance's notice.
pub fn activate_political(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    ability: &Node,
) -> bool {
    let sabotage = key(Some(&ability.tag)) == "SABOTAGE_POLITICAL_CONTROL_ABILITY";
    let at = &galaxy.planets[planet];
    let holder = at.political_owner.as_deref().or(at.owner.as_deref());
    let mine = key(holder) == key(owner) || allied(database, owner, holder);
    if at.destroyed || at.background || (if sabotage { mine } else { key(holder) != key(owner) }) {
        return false;
    }
    let vigilant = database.types.at(at.kind).is_some_and(|kind| kind.bool("Planet_Vigilance") == Some(true));
    let generic = database.types.at(actor.kind).is_some_and(|kind| kind.bool("Is_Generic_Hero") == Some(true));
    if sabotage && vigilant && generic {
        return false;
    }
    let (group, sign) = if sabotage { (14, -1.0) } else { (3, 1.0) };
    if !add_political_effect(galaxy, database, planet, ability, Some(actor.kind), (group, sign)) {
        return false;
    }
    if yes(ability.val("Causes_Despawn")) {
        let mut random = galaxy.random.clone();
        let time = ability_respawn_time(Some(ability), &mut || random.draw());
        galaxy.random = random;
        schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (time, true));
    }
    true
}
