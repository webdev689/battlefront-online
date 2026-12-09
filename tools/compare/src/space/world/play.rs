//! What the space world's comparison compares of abilities in play: each unit's abilities' states, statuses and the
//! mods they set, after each step and at the end, and the places abilities show and where units interdict.

use serde_json::Value;
use space::{AbilityState, AbilityTarget, Mods, Status, StatusSource, Unit, World};

use super::check::{Check, optional};
use crate::cases::list;

fn target(port: Option<AbilityTarget>) -> String {
    match port {
        None => "null".to_owned(),
        Some(AbilityTarget::Unit(id)) => format!("unit {id}"),
        Some(AbilityTarget::Point { .. }) => "point".to_owned(),
    }
}

fn reference_target(reference: &Value) -> String {
    match reference {
        Value::Null => "null".to_owned(),
        Value::Array(_) => "point".to_owned(),
        other => format!("unit {}", other["unit"]),
    }
}

pub fn abilities(check: &mut Check<'_>, what: &str, port: &[AbilityState], reference: &Value) {
    let reference = list(reference);
    check.number(&format!("{what} count"), port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        check.flags(what, &[port.active, port.auto, port.pending], &reference["flags"]);
        let numbers = [port.timer, port.cooldown, port.accumulated, port.span.unwrap_or(f64::NAN)];
        check.numbers(what, &numbers, &reference["numbers"]);
        let Some(data) = port.data else {
            check.text(&format!("{what} data"), "null", &reference["data"]);
            continue;
        };
        let given = &reference["data"];
        check.tally.text(
            check.case,
            &format!("{what} target"),
            &target(data.target),
            &reference_target(&given["target"]),
        );
        if let Some(AbilityTarget::Point { x, y }) = data.target {
            check.numbers(&format!("{what} point"), &[x, y], &given["target"]);
        }
        check.text(&format!("{what} fired"), &data.fired.to_string(), &given["fired"]);
        check.number(&format!("{what} time"), data.time, &given["t"]);
    }
}

fn source(port: StatusSource) -> String {
    match port {
        StatusSource::None => "null".to_owned(),
        StatusSource::Team(team) => format!("team {team}"),
        StatusSource::Unit(unit) => format!("unit {unit}"),
    }
}

fn reference_source(reference: &Value) -> String {
    if reference.is_null() {
        "null".to_owned()
    } else if reference["team"].is_null() {
        format!("unit {}", reference["unit"])
    } else {
        format!("team {}", reference["team"])
    }
}

fn status(check: &mut Check<'_>, port: &Status, reference: &Value) {
    check.text("status kind", port.kind, &reference["kind"]);
    check.tally.text(check.case, "status source", &source(port.source), &reference_source(&reference["source"]));
    check.text("status owner", &optional(port.owner), &reference["owner"]);
    check.flags("status flags", &[port.sparks, port.mark], &reference["flags"]);
    let numbers = [
        port.duration,
        port.until,
        port.speed,
        port.damage_taken,
        port.damage_dealt,
        port.weapon_delay,
        port.shield_regen,
        port.shield_drain,
        port.damage_per_second,
    ];
    check.numbers("status", &numbers, &reference["numbers"]);
}

fn statuses(check: &mut Check<'_>, port: &[Status], reference: &Value) {
    let reference = list(reference);
    check.number("statuses", port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        status(check, port, reference);
    }
}

fn ability_mods(check: &mut Check<'_>, mods: Mods, reference: &Value) {
    let given = list(reference);
    check.text("ability mods diminish", &mods.diminish.to_string(), &given[0]);
    let numbers = [
        mods.weapon_delay,
        mods.shield_regen,
        mods.shield_interval,
        mods.energy_regen,
        mods.energy_interval,
        mods.speed,
        mods.damage_taken,
        mods.damage_dealt,
    ];
    check.numbers("ability mods", &numbers, &Value::from(given[1..].to_vec()));
}

/// A unit's statuses, the mods its abilities and statuses set, whether it is cloaked, what it is set on and when it
/// was last jammed.
pub fn in_play(check: &mut Check<'_>, port: &Unit, reference: &Value) {
    statuses(check, &port.statuses, &reference["statuses"]);
    ability_mods(check, port.mods, &reference["abilityMods"]);
    check.text("unit cloaked", &port.cloaked.to_string(), &reference["cloaked"]);
    check.text("unit target", &optional(port.target), &reference["target"]);
    check.number("unit jammed at", port.jammed_at, &reference["jammedAt"]);
}

/// The places abilities show teams, and where units interdicted in the last turn.
pub fn world(check: &mut Check<'_>, port: &World, reference: &Value) {
    let reveals = list(&reference["reveals"]);
    check.number("reveals", port.reveals.len() as f64, &Value::from(reveals.len()));
    for (port, reference) in port.reveals.iter().zip(reveals) {
        check.number("reveal team", f64::from(port.team), &reference["team"]);
        check.numbers("reveal", &[port.x, port.y, port.reach, port.until], &reference["numbers"]);
    }
    let interdictors = list(&reference["interdictors"]);
    check.number("interdictors", port.interdictors.len() as f64, &Value::from(interdictors.len()));
    for (port, reference) in port.interdictors.iter().zip(interdictors) {
        check.number("interdictor team", f64::from(port.team), &reference["team"]);
        check.numbers("interdictor", &[port.x, port.y], &reference["numbers"]);
    }
}

/// A unit with statuses after one of the case's steps, by the step's place: its statuses and the mods they set.
pub struct Held {
    step: usize,
    unit: u32,
    statuses: Vec<Status>,
    mods: Mods,
}

/// Every unit with statuses after the step at `step`, in the world's order.
pub fn record(world: &World, step: usize, held: &mut Vec<Held>) {
    for unit in world.units.iter().filter(|unit| !unit.statuses.is_empty()) {
        held.push(Held { step, unit: unit.id, statuses: unit.statuses.clone(), mods: unit.mods });
    }
}

/// The units with statuses after each step.
pub fn held(check: &mut Check<'_>, port: &[Held], reference: &Value) {
    let reference = list(reference);
    check.number("held", port.len() as f64, &Value::from(reference.len()));
    for (port, reference) in port.iter().zip(reference) {
        check.number("held step", port.step as f64, &reference["step"]);
        check.number("held unit", f64::from(port.unit), &reference["unit"]);
        statuses(check, &port.statuses, &reference["statuses"]);
        ability_mods(check, port.mods, &reference["abilityMods"]);
    }
}
