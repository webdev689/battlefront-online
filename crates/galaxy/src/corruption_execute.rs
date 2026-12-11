//! Corrupting a planet, its mission's result, removal and siphons.

use xml::{Database, Node};

use super::{
    Corrupted, CorruptionMission, CorruptionTurn, ai_pick, destroyed_when_used, groups_of, holds, requirements,
};
use crate::corruption::{
    CorruptionChoice, allied, can_corrupt, choices_of, corruption_of, key, same, start_corruption, start_removal,
};
use crate::economy::adjust_credits;
use crate::hero_respawn::{ability_respawn_time, schedule_hero_respawn};
use crate::panel::PanelSide;
use crate::record::{GalacticUnit, Galaxy, UnitPlace};
use crate::slicer::vigilant;

fn player_of(galaxy: &Galaxy, faction: Option<&str>) -> Option<usize> {
    galaxy.players.iter().position(|player| same(Some(&player.faction), faction))
}

/// Begins corrupting with a kind (`begin`): five seconds' work, and one mission more of the kind for the player.
fn begin(galaxy: &mut Galaxy, player: usize, planet: usize, kind: i32) {
    let time = galaxy.time;
    start_corruption(&mut galaxy.planets[planet], kind, time, 5.0);
    if let Some(done) =
        usize::try_from(kind).ok().and_then(|kind| galaxy.players[player].corruption_missions.get_mut(kind))
    {
        *done += 1.0;
    }
}

/// Spends the units a choice needs (`executeCorruption`'s part): a named hero of the type first found leaves to
/// respawn and goes; otherwise as many of the type at planets, other than the actor, are despawned by draws, made only
/// where a story runs (the reference draws in the story's call, which is skipped without one).
fn spend(
    galaxy: &mut Galaxy,
    database: &Database,
    story: bool,
    (faction, planet, actor): (Option<&str>, usize, Option<UnitPlace>),
    choice: &CorruptionChoice,
    done: &mut Corrupted,
) {
    if choice.unit_count <= 0.0 || choice.units.is_empty() {
        return;
    }
    let everyone: Vec<UnitPlace> = groups_of(galaxy, faction, false);
    let kind = choice
        .units
        .iter()
        .copied()
        .find(|&kind| everyone.iter().any(|&place| holds(database, galaxy.unit(place), &[kind])))
        .unwrap_or(choice.units[0]);
    let Some(object) = database.types.at(kind) else { return };
    if !destroyed_when_used(&object) {
        return;
    }
    if object.bool("Is_Named_Hero") == Some(true) {
        let Some(hero) = everyone.into_iter().find(|&place| holds(database, galaxy.unit(place), &[kind])) else {
            return;
        };
        let unit = galaxy.unit(hero).clone();
        let owner = unit.owner.clone().or_else(|| match hero {
            UnitPlace::Fleet { fleet, .. } => galaxy.fleets[fleet].owner.clone(),
            _ => None,
        });
        schedule_hero_respawn(galaxy, database, (&unit, planet), (owner.as_deref(), None), (0.0, true));
        match hero {
            UnitPlace::Fleet { fleet, unit } => drop(galaxy.fleets[fleet].units.remove(unit)),
            UnitPlace::Garrison { planet, unit } => drop(galaxy.planets[planet].garrison.remove(unit)),
            _ => {}
        }
        galaxy.fleets.retain(|fleet| !fleet.units.is_empty() || fleet.leg.is_some());
        done.hero = Some(hero);
        return;
    }
    let mut pool: Vec<UnitPlace> = groups_of(galaxy, faction, true)
        .into_iter()
        .filter(|&place| holds(database, galaxy.unit(place), &[kind]) && Some(place) != actor)
        .collect();
    let mut left = choice.unit_count;
    while story && left > 0.0 && !pool.is_empty() {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a pick among few"
        )]
        let at = (galaxy.random.draw() * pool.len() as f64).floor() as usize;
        done.despawned.push(pool.remove(at));
        left -= 1.0;
    }
}

/// Corrupts a planet with a choice (`executeCorruption`), where the actor's side lives, can pay and the planet is
/// clean, not under way and not destroyed: a human's choice with a map and mode fights a tactical mission, where
/// missions may be and none is under way; the cost is paid; units the choice needs are spent; then the mission waits,
/// or corruption begins; the actor leaves to respawn. None where it may not (the cost already paid where the units
/// fall short).
pub fn execute_corruption(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet, place): (&GalacticUnit, Option<&str>, usize, Option<UnitPlace>),
    choice: &CorruptionChoice,
    turn: CorruptionTurn,
) -> Option<Corrupted> {
    let player = player_of(galaxy, owner)?;
    let at = &galaxy.planets[planet];
    if actor.dead || corruption_of(at) != -1 || at.corruption_work.is_some() || at.destroyed {
        return None;
    }
    if galaxy.players[player].credits < choice.cost {
        return None;
    }
    let mission = !choice.map.is_empty() && choice.land.is_some() && turn.side != PanelSide::Ai && turn.missions;
    if mission && turn.tactical_busy {
        return None;
    }
    let faction = galaxy.players[player].faction.clone();
    if choice.cost > 0.0 {
        adjust_credits(galaxy, database, &faction, -choice.cost);
    }
    if !requirements(galaxy, database, player, choice).units {
        return None;
    }
    let mut done = Corrupted { mission: None, despawned: Vec::new(), hero: None };
    spend(galaxy, database, turn.story, (Some(&faction), planet, place), choice, &mut done);
    if mission {
        done.mission = Some(CorruptionMission {
            planet,
            land: choice.land == Some(true),
            attacker: owner.map(str::to_owned),
            defender: galaxy.planets[planet].owner.clone(),
            map: choice.map.clone(),
            script: choice.script.clone(),
            kind: choice.kind,
        });
    } else {
        begin(galaxy, player, planet, choice.kind);
    }
    schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (0.0, true));
    Some(done)
}

/// What activating corruption did: refused, offered a human's panel the choices, or corrupted for the AI.
#[derive(Debug, Clone, PartialEq)]
pub enum CorruptionActivation {
    Refused,
    Offered,
    Corrupted(Option<Corrupted>),
}

/// Activates corruption at a planet (`activateCorruption`) where the hero may: a human's panel is offered the choices;
/// the AI picks one and corrupts with it.
pub fn activate_corruption(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet, place): (&GalacticUnit, Option<&str>, usize, Option<UnitPlace>),
    turn: CorruptionTurn,
) -> CorruptionActivation {
    if !can_corrupt(galaxy, database, owner, planet) {
        return CorruptionActivation::Refused;
    }
    let choices =
        database.types.at(galaxy.planets[planet].kind).map(|kind| choices_of(database, &kind)).unwrap_or_default();
    let Some(player) = player_of(galaxy, owner).filter(|_| !choices.is_empty()) else {
        return CorruptionActivation::Refused;
    };
    if turn.side != PanelSide::Ai {
        return CorruptionActivation::Offered;
    }
    let Some(pick) = ai_pick(galaxy, database, player, &choices) else { return CorruptionActivation::Corrupted(None) };
    CorruptionActivation::Corrupted(execute_corruption(
        galaxy,
        database,
        (actor, owner, planet, place),
        &choices[pick],
        turn,
    ))
}

/// A corruption mission's end (`missionResult`): won, corruption begins. Whether there was such a planet and player.
pub fn mission_result(galaxy: &mut Galaxy, (planet, kind, attacker): (usize, i32, Option<&str>), won: bool) -> bool {
    let Some(player) = player_of(galaxy, attacker).filter(|_| planet < galaxy.planets.len()) else { return false };
    if won {
        begin(galaxy, player, planet, kind);
    }
    true
}

/// Whether a faction may remove a planet's corruption (`canRemove`): one corrupted, with no work under way, not barred
/// by a story, that it controls.
#[must_use]
pub fn can_remove(galaxy: &Galaxy, owner: Option<&str>, planet: usize) -> bool {
    let at = &galaxy.planets[planet];
    corruption_of(at) != -1
        && at.corruption_work.is_none()
        && !at.corruption_restricted
        && same(at.political_owner.as_deref().or(at.owner.as_deref()), owner)
}

/// Starts removing a planet's corruption (`activateRemoval`) where the faction may and can pay: the planet's
/// Planet_Corruption_Removal_Base_Cost (2000) times the ability's multiplier, over its time (10 seconds where none).
pub fn activate_removal(
    galaxy: &mut Galaxy,
    database: &Database,
    (owner, planet): (Option<&str>, usize),
    ability: &Node,
) -> bool {
    if !can_remove(galaxy, owner, planet) {
        return false;
    }
    let player = player_of(galaxy, owner);
    let base = database
        .types
        .at(galaxy.planets[planet].kind)
        .and_then(|kind| kind.num("Planet_Corruption_Removal_Base_Cost"))
        .unwrap_or(2000.0);
    let cost = js::max(0.0, base * js::max(0.0, ability.num("Corruption_Removal_Cost_Multiplier").unwrap_or(1.0)));
    let time = ability.num("Corruption_Removal_Time_In_Secs").unwrap_or(10.0);
    let Some(player) = player.filter(|&player| !(cost > 0.0 && galaxy.players[player].credits < cost)) else {
        return false;
    };
    let now = galaxy.time;
    if !start_removal(&mut galaxy.planets[planet], now, if time > 0.0 { time } else { 10.0 }) {
        return false;
    }
    if cost > 0.0 {
        let faction = galaxy.players[player].faction.clone();
        adjust_credits(galaxy, database, &faction, -cost);
    }
    true
}

/// What a siphon did: refused, caught by vigilance, or started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Siphoned {
    Refused,
    Vigilance,
    Started,
}

/// Siphons a planet's credits (`activateSiphon`): a planet of another of the Rebels, Empire and Underworld, not an
/// ally's, not destroyed or in the background, not siphoned; vigilance catches a generic hero; else a share between
/// the ability's least and most, by a draw, for its cycles; the hero leaves to respawn by the ability's time.
pub fn activate_siphon(
    galaxy: &mut Galaxy,
    database: &Database,
    (actor, owner, planet): (&GalacticUnit, Option<&str>, usize),
    ability: &Node,
    kind: Option<usize>,
) -> Siphoned {
    let at = &galaxy.planets[planet];
    let controller = at.political_owner.as_deref().or(at.owner.as_deref()).filter(|name| !name.is_empty());
    let main = |faction: Option<&str>| ["REBEL", "EMPIRE", "UNDERWORLD"].contains(&key(faction).as_str());
    if controller.is_none()
        || !main(controller)
        || !main(owner)
        || allied(database, owner, controller)
        || at.destroyed
        || at.background
    {
        return Siphoned::Refused;
    }
    if at.credit_siphon_owner.as_deref().is_some_and(|siphoner| !siphoner.is_empty()) {
        return Siphoned::Refused;
    }
    if vigilant(database, at, actor.kind) {
        schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (0.0, true));
        return Siphoned::Vigilance;
    }
    let share = |value: f64| js::max(0.0, js::min(1.0, value));
    let least = share(ability.num("Min_Siphon_Percentage").unwrap_or(0.0));
    let most = share(ability.num("Max_Siphon_Percentage").unwrap_or(least));
    let cycles = ability.num("Siphon_Duration_In_Cycles").unwrap_or(1.0);
    if cycles <= 0.0 {
        return Siphoned::Refused;
    }
    let draw = galaxy.random.draw();
    let cycle = database.constants().num("Fiscal_Cycle_Time_In_Secs").unwrap_or(45.0);
    let end = galaxy.time + cycles * cycle;
    let at = &mut galaxy.planets[planet];
    at.credit_siphon_owner = owner.map(str::to_owned);
    at.credit_siphon_pct = Some(least + draw * (most - least));
    at.credit_siphon_amount = 0.0;
    at.credit_siphon_found = false;
    at.credit_siphon_type = kind.and_then(|kind| database.types.at(kind)).map(|object| object.name().to_owned());
    at.credit_siphon_end = end;
    let mut random = galaxy.random.clone();
    let time = ability_respawn_time(Some(ability), &mut || random.draw());
    galaxy.random = random;
    schedule_hero_respawn(galaxy, database, (actor, planet), (owner, None), (time, true));
    Siphoned::Started
}
