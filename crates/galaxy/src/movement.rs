//! Fleets ordered to move, retreating, and stepping through their jumps (`fleets.js`'s `orderMove`, `retreatFleet`
//! and `stepFleets`).

use xml::{CampaignData, Database};

use crate::bribe::{BribeRun, can_bribe, human_penalty};
use crate::fleets::{
    AiRoutes, CanEnter, PathRules, Penalty, arrival_slot, barred, base_speed, blocks, bribe_for, find_path, leg_frames,
    pass, pay, start_leg,
};
use crate::record::{Galaxy, Planet};

/// How an order moves a fleet (`orderMove`'s options): by a human's route or not where a player gave it, in an AI
/// status, along a path given, or free of bribes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MoveOrder {
    pub human: Option<bool>,
    pub status: Option<i32>,
    pub path: Option<Vec<usize>>,
    pub free: bool,
}

/// What an order did: moved the fleet, or not; bounced it off a restricted planet; or was refused the bribes it needed.
#[derive(Debug, Clone, PartialEq)]
pub enum Moved {
    Moved,
    Refused,
    Bounced,
    Denied(BribeRun),
}

/// The calls a move makes outside the galaxy: whether the story lets a fleet into a restricted planet
/// (`storyEntry`), and the AI's route filter.
pub struct MoveHooks<'a> {
    pub story_entry: &'a dyn Fn(usize, usize) -> bool,
    pub ai: Option<&'a dyn AiRoutes>,
}

impl core::fmt::Debug for MoveHooks<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_struct("MoveHooks").finish_non_exhaustive()
    }
}

fn valid_path(galaxy: &Galaxy, from: usize, to: usize, path: &[usize]) -> bool {
    if path.last() != Some(&to) {
        return false;
    }
    let mut at = from;
    for &next in path {
        if !galaxy.links.get(at).is_some_and(|links| links.iter().any(|link| link.to == next)) {
            return false;
        }
        at = next;
    }
    true
}

/// Pirates' tariff (`piracyTariff`): a fleet leaving a planet of the second kind of corruption pays its units'
/// Piracy_Value_Credits there for the faction that benefits from corruption, unless it is that faction or its ally.
fn piracy_tariff(galaxy: &mut Galaxy, database: &Database, fleet: usize, from: usize) {
    if galaxy.planets[from].current_corruption.unwrap_or(-1) != 1 {
        return;
    }
    let owner = galaxy.fleets[fleet].owner.clone();
    let Some(beneficiary) = galaxy.players.iter().find(|player| can_bribe(database, Some(&player.faction))) else {
        return;
    };
    let allied = database.faction(&beneficiary.faction).is_some_and(|faction| {
        faction
            .list("Allies")
            .iter()
            .any(|name| name.to_uppercase() == owner.as_deref().unwrap_or("null").to_uppercase())
    });
    if Some(beneficiary.faction.as_str()) == owner.as_deref() || allied {
        return;
    }
    let value = galaxy.fleets[fleet].units.iter().fold(0.0, |sum, unit| {
        sum + database
            .types
            .at(unit.carries.unwrap_or(unit.kind))
            .and_then(|kind| kind.num("Piracy_Value_Credits"))
            .unwrap_or(0.0)
    });
    if value > 0.0 {
        let planet = &mut galaxy.planets[from];
        planet.piracy = if planet.piracy.is_nan() { 0.0 } else { planet.piracy } + value;
    }
}

/// Orders a fleet in orbit to a planet (`orderMove`): along the path given where it is one, else the cheapest by a
/// human's route, the AI's or any open one; a player's order bounces off a restricted planet; a human pays the bribes
/// along the way unless free. The fleet leaves, its jump begun, and owes pirates their tariff where it leaves.
pub fn order_move(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    (fleet, to): (usize, usize),
    can_enter: Option<CanEnter<'_>>,
    (slot, order): (Option<u32>, &MoveOrder),
    hooks: &MoveHooks<'_>,
) -> Moved {
    let (database, campaign) = data;
    let Ok(from) = usize::try_from(galaxy.fleets[fleet].planet) else { return Moved::Refused };
    if from == to {
        return Moved::Refused;
    }
    let player_order = order.human.is_some();
    if player_order && barred(galaxy, fleet, to, hooks.story_entry) {
        return Moved::Bounced;
    }
    let human = order.human == Some(true);
    let ai_status = order.status.filter(|_| !human);
    let path = match &order.path {
        Some(path) if valid_path(galaxy, from, to, path) => Some(path.clone()),
        _ => {
            let mover = &galaxy.fleets[fleet];
            let human_route =
                |planet: &Planet, target: bool, _: &Planet| human_penalty(galaxy, database, mover, planet, target);
            let ai_route = |planet: &Planet, target: bool, previous: &Planet| match (hooks.ai, ai_status) {
                (Some(ai), Some(status)) => ai.penalty(galaxy, fleet, status, (planet.index, target, previous.index)),
                _ => Some(0.0),
            };
            let penalty: Option<Penalty<'_>> = if human {
                Some(&human_route)
            } else if ai_status.is_some() {
                Some(&ai_route)
            } else {
                None
            };
            find_path(galaxy, campaign, (from, to), &PathRules { can_enter, penalty })
        }
    };
    let Some(path) = path.filter(|path| !path.is_empty()) else { return Moved::Refused };
    if base_speed(database, &galaxy.fleets[fleet]) <= 0.0 {
        return Moved::Refused;
    }
    if let (Some(status), Some(ai)) = (ai_status, hooks.ai)
        && ai.hop_blocked(galaxy, fleet, (path[0], to), status)
    {
        return Moved::Refused;
    }
    if !order.free {
        let run = if human { bribe_for(galaxy, database, fleet, &path) } else { BribeRun::default() };
        if run.total > 0.0 && !pay(galaxy, database, fleet, &run) {
            return Moved::Denied(run);
        }
    }
    let mover = &mut galaxy.fleets[fleet];
    mover.ai_status = ai_status;
    mover.human_order = human || order.free;
    mover.player_order = player_order;
    mover.dest = i64::try_from(to).expect("few planets");
    mover.depart_slot = Some(mover.slot.unwrap_or(0));
    mover.destination_slot = slot;
    let first = path[0];
    mover.path = path;
    piracy_tariff(galaxy, database, fleet, from);
    start_leg(galaxy, data, fleet, (from, first));
    galaxy.fleets[fleet].planet = -1;
    Moved::Moved
}

/// Sends a fleet in orbit straight to a planet, as a retreat does (`retreatFleet`); whether it went.
pub fn retreat_fleet(galaxy: &mut Galaxy, data: (&Database, &CampaignData), fleet: usize, to: usize) -> bool {
    let Ok(from) = usize::try_from(galaxy.fleets[fleet].planet) else { return false };
    if to == from {
        return false;
    }
    let mover = &mut galaxy.fleets[fleet];
    mover.path = vec![to];
    mover.dest = i64::try_from(to).expect("few planets");
    start_leg(galaxy, data, fleet, (from, to));
    galaxy.fleets[fleet].planet = -1;
    true
}

/// What happened as fleets stepped: those that arrived, where, and those bounced off a restricted planet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stepped {
    pub arrived: Vec<(usize, usize)>,
    pub bounced: Vec<(usize, usize)>,
}

/// Fleets' step (`stepFleets`): each fleet in a jump flies `frames` steps ([`step_fleet`]). What arrived and bounced.
pub fn step_fleets(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    frames: f64,
    hooks: &MoveHooks<'_>,
) -> Stepped {
    let mut stepped = Stepped::default();
    for fleet in 0..galaxy.fleets.len() {
        if let Some(planet) = step_fleet(galaxy, data, (fleet, frames), hooks, &mut stepped.bounced) {
            stepped.arrived.push((fleet, planet));
        }
    }
    stepped
}

/// A fleet's step in a jump (`stepFleets`, for one fleet): it flies `frames` steps. At the end of a jump it reaches
/// the planet: a player's fleet bounces off a restricted one, back where it came from (told in `bounced`); it stops at
/// the last planet of its path, or where an enemy blocks it, unless its owner may bribe and (by its own order, or
/// paying to pass) goes on; the AI finds its way again from each planet. Stopping, it takes its slot, and its step
/// ends there: the planet it arrived at, where it did.
pub fn step_fleet(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    (fleet, frames): (usize, f64),
    hooks: &MoveHooks<'_>,
    bounced: &mut Vec<(usize, usize)>,
) -> Option<usize> {
    let (database, campaign) = data;
    let mut left = frames;
    while left > 0.0 {
        let Some(mut leg) = galaxy.fleets[fleet].leg.clone() else { break };
        let position = galaxy.fleets[fleet].pos.unwrap_or(leg.from);
        let flown = leg.t.unwrap_or_else(|| {
            js::hypot(&[position[0] - leg.from[0], position[1] - leg.from[1], position[2] - leg.from[2]]) / leg.speed
        });
        let need = leg_frames(&leg) - flown;
        if need > left {
            leg.t = Some(flown + left);
            let t = flown + left;
            galaxy.fleets[fleet].pos = Some([0, 1, 2].map(|axis| leg.from[axis] + leg.dir[axis] * leg.speed * t));
            galaxy.fleets[fleet].leg = Some(leg);
            break;
        }
        left -= js::max(0.0, need);
        let mover = &mut galaxy.fleets[fleet];
        mover.pos = Some(leg.to);
        let planet = leg.b;
        if !mover.path.is_empty() {
            mover.path.remove(0);
        }
        if mover.player_order && barred(galaxy, fleet, planet, hooks.story_entry) {
            bounced.push((fleet, planet));
            let mover = &mut galaxy.fleets[fleet];
            mover.path = vec![leg.a];
            mover.dest = i64::try_from(leg.a).expect("few planets");
            start_leg(galaxy, data, fleet, (planet, leg.a));
            continue;
        }
        let owner = galaxy.fleets[fleet].owner.clone();
        let stop = galaxy.fleets[fleet].path.is_empty()
            || (blocks(galaxy, database, planet, owner.as_deref(), Some(fleet))
                && (!can_bribe(database, owner.as_deref())
                    || (!galaxy.fleets[fleet].human_order && !pass(galaxy, database, fleet, planet))));
        if stop {
            arrive(galaxy, fleet, planet, true);
            return Some(planet);
        }
        let destination = usize::try_from(galaxy.fleets[fleet].dest).ok();
        if let (Some(status), Some(destination), Some(ai)) = (galaxy.fleets[fleet].ai_status, destination, hooks.ai) {
            let route = |at: &Planet, target: bool, previous: &Planet| {
                ai.penalty(galaxy, fleet, status, (at.index, target, previous.index))
            };
            let again = find_path(
                galaxy,
                campaign,
                (planet, destination),
                &PathRules { can_enter: None, penalty: Some(&route) },
            );
            match again.filter(|again| !again.is_empty()) {
                Some(again) if !ai.hop_blocked(galaxy, fleet, (again[0], destination), status) => {
                    galaxy.fleets[fleet].path = again
                }
                _ => {
                    arrive(galaxy, fleet, planet, false);
                    return Some(planet);
                }
            }
        }
        let next = galaxy.fleets[fleet].path[0];
        start_leg(galaxy, data, fleet, (planet, next));
    }
    None
}

/// A fleet reaching orbit: the slot it was bound for at its destination where it is that, else its arrival slot.
fn arrive(galaxy: &mut Galaxy, fleet: usize, planet: usize, bound: bool) {
    let at_destination = bound && galaxy.fleets[fleet].dest == i64::try_from(planet).expect("few planets");
    let slot = galaxy.fleets[fleet]
        .destination_slot
        .filter(|_| at_destination)
        .unwrap_or_else(|| arrival_slot(galaxy, fleet, planet));
    let mover = &mut galaxy.fleets[fleet];
    mover.slot = Some(slot);
    mover.destination_slot = None;
    mover.leg = None;
    mover.path.clear();
    mover.planet = i64::try_from(planet).expect("few planets");
}
