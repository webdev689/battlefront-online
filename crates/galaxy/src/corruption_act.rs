//! Corrupting a planet, and removing and siphoning (`galacticcorruption.js`'s `requirements`, `aiPick`,
//! `activateCorruption`, `executeCorruption`, `begin`, `queueMission`, `missionResult`, `canRemove`,
//! `activateRemoval` and `activateSiphon`).

use xml::{Database, Object};

use crate::corruption::{CorruptionChoice, key, same};
use crate::panel::PanelSide;
use crate::record::{GalacticUnit, Galaxy, UnitPlace};

/// Whether a unit is, or is led by, one of some types (`holds`): its type's, or the company it carries', name or
/// members.
fn holds(database: &Database, unit: &GalacticUnit, types: &[usize]) -> bool {
    let Some(object) = database.types.at(unit.carries.unwrap_or(unit.kind)) else { return false };
    let mut members: Vec<String> = vec![key(Some(object.name()))];
    members.extend(
        object.list("Company_Units").into_iter().chain(object.list("Squadron_Units")).map(|name| key(Some(name))),
    );
    types.iter().filter_map(|&kind| database.types.at(kind)).any(|kind| members.contains(&key(Some(kind.name()))))
}

/// A faction's live units, in its fleets (those in jumps too, unless only at planets) then its garrisons
/// (`groupsOf`), by place.
fn groups_of(galaxy: &Galaxy, owner: Option<&str>, at_planet: bool) -> Vec<UnitPlace> {
    let fleets = galaxy
        .fleets
        .iter()
        .enumerate()
        .filter(|(_, fleet)| same(fleet.owner.as_deref(), owner) && !(at_planet && fleet.leg.is_some()));
    let mut out: Vec<UnitPlace> =
        fleets.flat_map(|(fleet, at)| (0..at.units.len()).map(move |unit| UnitPlace::Fleet { fleet, unit })).collect();
    for (planet, at) in galaxy.planets.iter().enumerate() {
        out.extend(
            at.garrison
                .iter()
                .enumerate()
                .filter(|(_, unit)| same(unit.owner.as_deref(), owner))
                .map(|(unit, _)| UnitPlace::Garrison { planet, unit }),
        );
    }
    out.retain(|&place| !galaxy.unit(place).dead);
    out
}

fn destroyed_when_used(object: &Object<'_>) -> bool {
    object.bool("Destroy_When_Used_As_Corruption_Prereq") != Some(false)
}

/// What a choice needs and whether a player has it (`requirements`): credits, missions done, a planet of the types
/// named, and units of the types named, those in jumps only where the type is not spent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Requirements {
    pub credits: bool,
    pub missions: bool,
    pub planets: bool,
    pub units: bool,
    pub have_units: f64,
    pub have_missions: f64,
}

#[must_use]
pub fn requirements(galaxy: &Galaxy, database: &Database, player: usize, choice: &CorruptionChoice) -> Requirements {
    let at = &galaxy.players[player];
    let faction = Some(at.faction.as_str());
    let done = |kind: i32| {
        usize::try_from(kind).ok().and_then(|kind| at.corruption_missions.get(kind).copied()).unwrap_or(0.0)
    };
    let planets = choice.planets.is_empty()
        || galaxy.planets.iter().any(|planet| {
            same(planet.owner.as_deref(), faction)
                && database
                    .types
                    .at(planet.kind)
                    .is_some_and(|kind| choice.planets.iter().any(|name| same(Some(name), Some(kind.name()))))
        });
    let moving =
        |place: UnitPlace| matches!(place, UnitPlace::Fleet { fleet, .. } if galaxy.fleets[fleet].leg.is_some());
    let have = if choice.units.is_empty() {
        0
    } else {
        let spent = |kind: usize| database.types.at(kind).is_some_and(|object| destroyed_when_used(&object));
        groups_of(galaxy, faction, false)
            .into_iter()
            .filter(|&place| {
                let unit = galaxy.unit(place);
                holds(database, unit, &choice.units)
                    && (!moving(place)
                        || choice.units.iter().any(|&kind| holds(database, unit, &[kind]) && !spent(kind)))
            })
            .count()
    };
    #[expect(clippy::cast_precision_loss, reason = "a count of units")]
    let have = have as f64;
    Requirements {
        credits: choice.cost <= 0.0 || choice.cost <= at.credits,
        missions: choice.mission_kind < 0
            || choice.mission_count <= 0.0
            || done(choice.mission_kind) >= choice.mission_count,
        planets,
        units: choice.unit_count <= 0.0 || choice.units.is_empty() || have >= choice.unit_count,
        have_units: have,
        have_missions: if choice.mission_kind >= 0 { done(choice.mission_kind) } else { 0.0 },
    }
}

/// How much the AI wants a kind of corruption, by the missions it has done (`AI_WEIGHT`).
fn ai_weight(kind: i32, done: &[f64; 8]) -> f64 {
    match kind {
        0 => 2.0 / (done[0] + 1.0),
        1 => 1.0 / (done[1] + 1.0) + 1.0,
        2 | 7 => 0.75,
        3 => 1.5,
        4 => 1.0 / (done[4] + 1.0) + 0.5,
        5 => 0.25,
        6 => 2.5,
        _ => f64::NAN,
    }
}

/// The choice the AI makes (`aiPick`): among those it meets, by weight, by a draw; none where it meets none.
pub fn ai_pick(galaxy: &mut Galaxy, database: &Database, player: usize, choices: &[CorruptionChoice]) -> Option<usize> {
    let can: Vec<usize> = (0..choices.len())
        .filter(|&at| {
            let met = requirements(galaxy, database, player, &choices[at]);
            met.credits && met.missions && met.planets && met.units
        })
        .collect();
    let done = galaxy.players[player].corruption_missions;
    let weights: Vec<f64> = can.iter().map(|&at| ai_weight(choices[at].kind, &done)).collect();
    let total = weights.iter().fold(0.0, |sum, weight| sum + weight);
    if can.is_empty() || total.is_nan() || total <= 0.0 {
        return None;
    }
    let mut left = galaxy.random.draw() * total;
    for (place, weight) in can.iter().zip(&weights) {
        left -= weight;
        if left <= 0.0 {
            return Some(*place);
        }
    }
    can.last().copied()
}

/// The game's part in corrupting: whose panel the choice goes to, whether a tactical mission may be fought (not in
/// multiplayer, nor where turned off), whether one is under way, and whether a story runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorruptionTurn {
    pub side: PanelSide,
    pub missions: bool,
    pub tactical_busy: bool,
    pub story: bool,
}

/// A tactical mission to fight for a corruption (`queueMission`'s request): its planet, land or space, sides, map,
/// script and kind.
#[derive(Debug, Clone, PartialEq)]
pub struct CorruptionMission {
    pub planet: usize,
    pub land: bool,
    pub attacker: Option<String>,
    pub defender: Option<String>,
    pub map: String,
    pub script: String,
    pub kind: i32,
}

/// What corrupting did: the mission to fight, else corruption begun; the units the story despawns (a named hero spent
/// is removed itself).
#[derive(Debug, Clone, PartialEq)]
pub struct Corrupted {
    pub mission: Option<CorruptionMission>,
    pub despawned: Vec<UnitPlace>,
    pub hero: Option<UnitPlace>,
}

#[path = "corruption_execute.rs"]
mod execute;
pub use execute::{
    CorruptionActivation, Siphoned, activate_corruption, activate_removal, activate_siphon, can_remove,
    execute_corruption, mission_result,
};
