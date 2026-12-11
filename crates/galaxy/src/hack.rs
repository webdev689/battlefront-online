//! Hacking a superweapon (`galactichack.js`): its cost, where it may be done, and doing it, which destroys the planet.

use xml::Database;

use crate::corruption::start_removal;
use crate::economy::adjust_credits;
use crate::hero_respawn::schedule_hero_respawn;
use crate::panel::PanelSide;
use crate::planet_destruction::destroy_planet;
use crate::politics::{Handover, change_controller};
use crate::record::{GalacticUnit, Galaxy, Player};
use crate::victory::allied;

/// A name as hacking compares it: in capitals, untrimmed (`key`).
fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

fn player_of<'a>(galaxy: &'a Galaxy, owner: Option<&str>) -> Option<&'a Player> {
    galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(owner))
}

/// What a human pays to hack (`hackCost`): the constants' Hack_Super_Weapon_Cost, else 0.
#[must_use]
pub fn hack_cost(database: &Database) -> f64 {
    database.constants().num("Hack_Super_Weapon_Cost").unwrap_or(0.0)
}

/// Whether a planet holds a superweapon an owner may hack (`target`): a live unit of the constants'
/// Hack_Super_Weapon_Required_Type in a fleet in orbit not the owner's ally, at a planet not destroyed and not in the
/// background.
fn target(galaxy: &Galaxy, database: &Database, owner: Option<&str>, planet: usize) -> bool {
    let wanted = key(Some(database.constants().str("Hack_Super_Weapon_Required_Type")));
    if wanted.is_empty() || galaxy.planets.get(planet).is_none_or(|at| at.destroyed || at.background) {
        return false;
    }
    let named = |unit: &GalacticUnit| {
        database.types.at(unit.carries.unwrap_or(unit.kind)).is_some_and(|object| key(Some(object.name())) == wanted)
    };
    galaxy.fleets.iter().any(|fleet| {
        usize::try_from(fleet.planet).is_ok_and(|at| at == planet)
            && fleet.leg.is_none()
            && !allied(database, owner, fleet.owner.as_deref())
            && fleet.units.iter().any(|unit| !unit.dead && named(unit))
    })
}

/// Whether an owner may hack a planet (`canHack`): it holds a superweapon to hack, and a human, whose panel side is
/// given, can pay.
#[must_use]
pub fn can_hack(galaxy: &Galaxy, database: &Database, (owner, planet): (Option<&str>, usize), side: PanelSide) -> bool {
    let player = player_of(galaxy, owner);
    let human = player.is_some() && side != PanelSide::Ai;
    target(galaxy, database, owner, planet)
        && (!human || player.map_or(0.0, |player| player.credits) >= hack_cost(database))
}

/// What hacking did: refused (the turn plays the refusal where the owner is the game's own); a human's panel offered
/// (the turn offers it, and opens the dialog where local); or done, with whether removing the planet's corruption
/// began and the planet's handing to the neutral faction, the planet destroyed. The turn tells the story the ability
/// landed and the actor is despawned, plays the faction's SFXEvent_Hack_Success where it was paid for, and tells the
/// battles, the story and the client the planet was destroyed.
#[derive(Debug, Clone, PartialEq)]
pub enum Hacked {
    Refused,
    Offered,
    Done { removal: bool, handover: Option<Handover> },
}

/// Hacks a planet (`activateHack`) where the owner, a player, may: a human's panel is offered; the AI hacks free.
pub fn activate_hack(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    side: PanelSide,
) -> Hacked {
    if player_of(galaxy, owner).is_none() || !target(galaxy, database, owner, planet) {
        return Hacked::Refused;
    }
    if side != PanelSide::Ai {
        return Hacked::Offered;
    }
    execute_hack(galaxy, database, (actor, owner, planet), true)
}

/// Hacks a planet (`executeHack`), where the owner is a player, the actor lives, there is a superweapon to hack and
/// the owner can pay, unless free: the cost is paid; removing the planet's corruption begins, over 5 seconds; the
/// actor leaves to respawn; every unit in orbit not the owner's ally dies, each hero among them to respawn, and their
/// fleets go; the planet is destroyed and handed to the neutral faction, which is paid for it.
pub fn execute_hack(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    free: bool,
) -> Hacked {
    let cost = if free { 0.0 } else { hack_cost(database) };
    let Some(player) = player_of(galaxy, owner) else { return Hacked::Refused };
    if actor.dead || !target(galaxy, database, owner, planet) || player.credits < cost {
        return Hacked::Refused;
    }
    let faction = player.faction.clone();
    if cost != 0.0 {
        adjust_credits(galaxy, database, &faction, -cost);
    }
    let removal = start_removal(&mut galaxy.planets[planet], galaxy.time, 5.0);
    schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (0.0, true));
    for fleet in 0..galaxy.fleets.len() {
        let at = &galaxy.fleets[fleet];
        if !usize::try_from(at.planet).is_ok_and(|at| at == planet)
            || at.leg.is_some()
            || allied(database, owner, at.owner.as_deref())
        {
            continue;
        }
        let fleet_owner = at.owner.clone();
        for unit in galaxy.fleets[fleet].units.clone() {
            schedule_hero_respawn(galaxy, database, (&unit, planet), (fleet_owner.as_deref(), None), (0.0, false));
        }
        galaxy.fleets[fleet].units.clear();
    }
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty() || fleet.leg.is_some());
    if !destroy_planet(galaxy, database, planet) {
        return Hacked::Refused;
    }
    let neutral = database.factions.iter().find(|faction| faction.bool("Is_Neutral") == Some(true));
    let handover = neutral.map(|neutral| change_controller(galaxy, database, planet, neutral.name(), true));
    Hacked::Done { removal, handover }
}
