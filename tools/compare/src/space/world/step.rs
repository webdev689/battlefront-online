//! The step's own parts (`reference/space/world-step.mjs`): a station's hardpoint worn and repaired by a player, an
//! ability aimed at a unit used on an enemy, closing on it where out of reach, and the step's own state compared: its
//! timers, the steps ended, the two sides weighed for an overrun, the hardpoints being repaired with who pays, and the
//! abilities waiting, units' then squadrons'.

use serde_json::Value;
use space::{AbilityTarget, PendingAbility, Refusal, Target, World, definitions};
use xml::Database;

use super::{given, integer};
use crate::cases::{flag, list, number, whole};
use crate::space::world::check::Check;

/// A step that wears a station's hardpoint and has a player repair it: whether the step was one. The station is by its
/// place among the world's stations, counted round; what the repair answers is kept with the uses'.
pub fn take(world: &mut World, step: &Value, uses: &mut Vec<Option<String>>) -> bool {
    let Some(at) = given(&step["repair"]) else { return false };
    let stations: Vec<u32> = world.units.iter().filter(|unit| unit.is_station).map(|unit| unit.id).collect();
    let station = (!stations.is_empty()).then(|| stations[whole(at) % stations.len()]);
    let index = whole(&step["hardpoint"]);
    let worn = station.and_then(|id| world.units.iter_mut().find(|unit| unit.id == id));
    if let Some(hardpoint) = worn.and_then(|unit| unit.hardpoints.get_mut(index)) {
        hardpoint.health -= number(&step["wear"]);
    }
    let repaired = station.is_some_and(|id| world.repair_hardpoint(integer(&step["player"]), id, index));
    uses.push(Some(repaired.to_string()));
    true
}

/// A step that has a unit, or a squadron, use its first ability aimed at a unit on one of its live enemies, closing on
/// it where out of reach: whether the step was one. The user is by its place among the live units, or squadrons, with
/// such an ability, counted round, and the enemy by its place among its live ones; what the use answers is kept.
pub fn close(database: &Database, world: &mut World, step: &Value, uses: &mut Vec<Option<String>>) -> bool {
    let Some(at) = given(&step["close"]) else { return false };
    let aims = |world: &World, id: Option<u32>| {
        let unit = world.unit(id?)?;
        let abilities = definitions(database, unit);
        let first = abilities.iter().take(unit.abilities.len()).find(|ability| ability.target == Target::Unit);
        first.map(|ability| ability.kind.clone())
    };
    let users: Vec<(u32, String)> = if flag(&step["squad"]) {
        let live = world.squads.iter().filter(|squad| !squad.dead);
        live.filter_map(|squad| Some((squad.id, aims(world, squad.fighters.first().copied())?))).collect()
    } else {
        let live = world.units.iter().filter(|unit| !unit.dead);
        live.filter_map(|unit| Some((unit.id, aims(world, Some(unit.id))?))).collect()
    };
    if users.is_empty() {
        return true;
    }
    let (user, kind) = users[whole(at) % users.len()].clone();
    let owner = world.unit(user).map(|unit| unit.player).or_else(|| world.squad(user).map(|squad| squad.player));
    let team = owner.and_then(|owner| world.player(owner)).map(|player| player.team);
    let enemies = world.units.iter().filter(|other| {
        !other.dead && other.player >= 0 && world.player(other.player).map(|player| player.team) != team
    });
    let enemy = enemies.map(|other| other.id).nth(whole(&step["enemy"]));
    let used = world.use_ability_closing(database, user, &kind, enemy.map(AbilityTarget::Unit));
    uses.push(used.err().map(Refusal::message));
    true
}

/// The two sides a campaign battle weighs for an overrun, as its battle thread sets them: the teams the setup names
/// that the world has.
pub fn sides(world: &mut World, setup: &Value) {
    if given(&setup["overrunSides"]).is_some() {
        let teams = world.teams.len();
        let named = list(&setup["overrunSides"]).iter().map(whole).filter(|&team| team < teams);
        world.overrun_sides = named.map(|team| i32::try_from(team).unwrap_or(i32::MAX)).collect();
    }
}

pub fn check(check: &mut Check<'_>, world: &World, reference: &Value) {
    let gc = if world.gc_timer.is_nan() { 0.0 } else { world.gc_timer };
    check.numbers("step timers", &[world.auto_timer, world.bonus_timer, gc], &reference["timers"]);
    check.number("steps ended", world.overrun_frame as f64, &reference["overrun"]);
    let sides: Vec<f64> = world.overrun_sides.iter().map(|&team| f64::from(team)).collect();
    check.numbers("overrun sides", &sides, &reference["sides"]);
    let repairs = list(&reference["repairs"]);
    check.number("repairs", world.repairs.len() as f64, &Value::from(repairs.len()));
    for (&(unit, index), reference) in world.repairs.iter().zip(repairs) {
        check.number("repaired unit", f64::from(unit), &reference[0]);
        check.number("repaired hardpoint", index as f64, &reference[1]);
        let paying = world.unit(unit).and_then(|unit| unit.hardpoints.get(index)?.repairers.clone());
        let paying: Vec<f64> = paying.unwrap_or_default().into_iter().map(f64::from).collect();
        check.numbers("repairers", &paying, &reference[2]);
    }
    let units = world.units.iter().map(|unit| (unit.id, &unit.pending_ability));
    let squads = world.squads.iter().map(|squad| (squad.id, &squad.pending_ability));
    let waiting: Vec<(u32, &PendingAbility)> =
        units.chain(squads).filter_map(|(id, pending)| pending.as_ref().map(|pending| (id, pending))).collect();
    let pending = list(&reference["pending"]);
    check.number("waiting", waiting.len() as f64, &Value::from(pending.len()));
    for ((id, waits), reference) in waiting.into_iter().zip(pending) {
        check.number("waiting user", f64::from(id), &reference[0]);
        check.text("waiting kind", &waits.kind, &reference[1]);
        check.number("waiting target", f64::from(waits.target), &reference[2]);
        check.numbers("waiting until", &[waits.until], &Value::from(vec![reference[3].clone()]));
    }
}
