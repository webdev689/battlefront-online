//! What the space world's comparison takes and compares of tactical superweapons (`reference/space/world-tsw.mjs`):
//! the manager a campaign's battle installs, with its planet, the team defending it and the map's targets; the steps
//! that order, fire and close a superweapon; and after the steps, the manager, its records and targets, the orders
//! waiting, what a fire or a close answered, and what it told.

use serde_json::Value;
use space::{Event, SuperweaponPlanet, TacticalSuperweapons, Transform, World};
use xml::Database;

use super::check::{Check, optional, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number, whole};

/// Whether an event is what the manager tells its battle, which the reference's hooks hear and its `onEvent` does not.
pub fn told(event: &Event) -> bool {
    matches!(
        event,
        Event::SuperweaponCamera { .. }
            | Event::SuperweaponMusic { .. }
            | Event::SuperweaponVoice { .. }
            | Event::SuperweaponReplacement { .. }
            | Event::SuperweaponTargetGone { .. }
            | Event::SuperweaponReset
            | Event::PlanetDestroyed { .. }
    )
}

/// Installs the manager where the case's battle has one: its planet where the database has its type, the team
/// defending it where the battle has that team, and the map's targets.
pub fn install(database: &Database, world: &mut World, setup: &Value) {
    let Some(given_tsw) = given(&setup["tsw"]) else { return };
    let planet = given(&given_tsw["planet"])
        .and_then(|name| database.object_type(text(name)))
        .map(|kind| SuperweaponPlanet { kind: kind.place(), destroyed: flag(&given_tsw["destroyed"]) });
    let defender = given(&given_tsw["defender"]).map(integer).filter(|&team| world.team(team).is_some());
    let mut manager = TacticalSuperweapons::new(planet, defender);
    for target in list(&given_tsw["targets"]) {
        if let Some(kind) = database.object_type(text(&target["type"])) {
            let rotation = &target["rotation"];
            let at = Transform {
                x: number(&target["x"]),
                y: number(&target["y"]),
                z: number(&target["z"]),
                rotation: [number(&rotation[0]), number(&rotation[1]), number(&rotation[2])],
                scale: number(&target["scale"]),
            };
            manager.add_target(&kind, at);
        }
    }
    world.install_tactical_superweapons(database, manager);
}

/// A step about tactical superweapons, by their place among the manager's counted round: whether the step was one. A
/// player's order, by their number or the superweapon's own; one taken off the map; or a fire or a close asked at
/// once, what it answered kept.
pub fn take(database: &Database, world: &mut World, step: &Value, answers: &mut Vec<bool>) -> bool {
    let Some(kind) = given(&step["tsw"]) else { return false };
    let Some(records) = world.tactical_superweapons.as_ref().map(|manager| &manager.records) else { return true };
    if records.is_empty() {
        return true;
    }
    let unit = records[whole(&step["unit"]) % records.len()].unit;
    match text(kind) {
        "command" => {
            let own = world.unit(unit).map_or(i32::MIN, |unit| unit.player);
            let player = if flag(&step["own"]) { own } else { integer(&step["player"]) };
            world.command_superweapon(database, unit, player);
        }
        "kill" => {
            if let Some(place) = world.place_of(unit) {
                world.units[place].dead = true;
            }
        }
        "fire" => answers.push(world.fire_superweapon(database, unit)),
        _ => answers.push(world.approach_superweapon(database, unit)),
    }
    true
}

/// A transform's numbers, as the answer keeps them.
fn transform(at: &Transform) -> [f64; 7] {
    [at.x, at.y, at.z, at.rotation[0], at.rotation[1], at.rotation[2], at.scale]
}

/// The manager at the end, and what it told.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, answers: &[bool], answer: &Value) {
    let reference = &answer["tsw"];
    let Some(manager) = world.tactical_superweapons.as_ref() else {
        check.text("tsw", "null", reference);
        return;
    };
    if reference.is_null() {
        check.text("tsw", "installed", reference);
        return;
    }
    check.text("tsw planet", &optional(manager.planet.map(|planet| planet.destroyed)), &reference["planet"]);
    check.numbers("tsw", &[f64::from(manager.disable_depth), manager.frame as f64], &reference["numbers"]);
    check.text("tsw destroyed", &manager.destroyed.to_string(), &reference["destroyed"]);
    check.text("tsw destroyer", &optional(manager.destroyer), &reference["destroyer"]);
    let records = list(&reference["records"]);
    check.number("tsw records", manager.records.len() as f64, &Value::from(records.len()));
    for (port, reference) in manager.records.iter().zip(records) {
        check.number("tsw unit", f64::from(port.unit), &reference["unit"]);
        check.number("tsw state", f64::from(port.state), &reference["state"]);
        check.text("tsw initialized", &port.initialized.to_string(), &reference["initialized"]);
        check.text("tsw holding", &port.holding.to_string(), &reference["holding"]);
        check.text("tsw target", &optional(port.target), &reference["target"]);
        let kind = port.target_kind.map(|kind| type_name(database, kind));
        check.text("tsw target type", &optional(kind), &reference["targetType"]);
        let numbers = [port.speed, port.acceleration, port.left, port.previous_distance];
        check.numbers("tsw record", &numbers, &reference["numbers"]);
        match port.transform {
            Some(at) => check.numbers("tsw transform", &transform(&at), &reference["transform"]),
            None => check.text("tsw transform", "null", &reference["transform"]),
        }
    }
    let targets = list(&reference["targets"]);
    check.number("tsw targets", manager.targets.len() as f64, &Value::from(targets.len()));
    for (port, reference) in manager.targets.iter().zip(targets) {
        check.text("tsw target type", &type_name(database, port.kind), &reference["type"]);
        check.numbers("tsw target", &transform(&port.at), &reference["numbers"]);
        check.text("tsw target dead", &port.dead.to_string(), &reference["dead"]);
    }
    let commands: Vec<f64> = manager
        .commands
        .iter()
        .flat_map(|command| {
            [f64::from(command.unit), f64::from(command.player), if command.approach { 1.0 } else { 2.0 }]
        })
        .collect();
    let reference_commands: Vec<Value> =
        list(&reference["commands"]).iter().flat_map(|row| list(row).iter().cloned()).collect();
    check.numbers("tsw commands", &commands, &Value::from(reference_commands));
    check.flags("tsw answers", answers, &reference["answers"]);
    events(check, database, world, &reference["events"]);
}

/// What the manager told, in order, as the reference's hooks heard it.
fn events(check: &mut Check<'_>, database: &Database, world: &World, reference: &Value) {
    let told: Vec<&Event> = world.events.iter().filter(|event| told(event)).collect();
    let reference = list(reference);
    check.number("tsw events", told.len() as f64, &Value::from(reference.len()));
    for (port, reference) in told.into_iter().zip(reference) {
        let name = |check: &mut Check<'_>, name: &str| check.text("tsw event", name, &reference[0]);
        match port {
            Event::SuperweaponCamera { unit, target } => {
                name(check, "camera");
                #[expect(clippy::cast_precision_loss, reason = "a list's place, far below 2^52")]
                check.numbers("tsw camera", &[f64::from(*unit), *target as f64], &Value::from(&list(reference)[1..]));
            }
            Event::SuperweaponMusic { name: music } => {
                name(check, "music");
                check.text("tsw music", music, &reference[1]);
            }
            Event::SuperweaponVoice { unit, threshold } => {
                name(check, "voice");
                check.numbers("tsw voice", &[f64::from(*unit), *threshold], &Value::from(&list(reference)[1..]));
            }
            Event::SuperweaponReplacement { kind, at, explosion } => {
                name(check, "replace");
                check.text("tsw replacement", &type_name(database, *kind), &reference[1]);
                check.numbers("tsw replaced at", &transform(at), &reference[2]);
                check.text("tsw explosion", &explosion.to_string(), &reference[3]);
            }
            Event::SuperweaponTargetGone { target } => {
                name(check, "gone");
                #[expect(clippy::cast_precision_loss, reason = "a list's place, far below 2^52")]
                check.number("tsw gone", *target as f64, &reference[1]);
            }
            Event::SuperweaponReset => name(check, "reset"),
            Event::PlanetDestroyed { by } => {
                name(check, "planet");
                check.number("tsw planet by", f64::from(*by), &reference[1]);
            }
            _ => {}
        }
    }
}
