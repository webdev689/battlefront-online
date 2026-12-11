//! What the space world's comparison takes and compares of orders given to groups (`orders.js`): the steps that move
//! a group of units and squadrons to a point, to points of their own, send them at a unit or squadron, set them to
//! guard or stop them; how many each moved; the wings squadrons moved together travel in; a squadron's place beside
//! the ship its wing escorts; and the forces sent at a target.

use serde_json::Value;
use space::{Force, GroupWing, MoveOptions, Squad, World};
use xml::Database;

use super::check::{Check, optional};
use super::moves::name_of;
use super::text;
use crate::cases::{flag, list, number, whole};

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// A unit or squadron a step names, by its place among the world's units or squadrons, where there is one.
fn named(world: &World, entry: &Value) -> Option<u32> {
    match given(&entry["squad"]) {
        Some(at) => world.squads.get(whole(at)).map(|squad| squad.id),
        None => world.units.get(whole(&entry["unit"])).map(|unit| unit.id),
    }
}

/// Takes a step that orders a group, where it is one; whether it was. How many each order moved is kept.
pub fn take(database: &Database, world: &mut World, step: &Value, moved: &mut Vec<usize>) -> bool {
    let Some(kind) = given(&step["groupOrder"]) else { return false };
    let entries = list(&step["of"]);
    let of: Vec<u32> = entries.iter().filter_map(|entry| named(world, entry)).collect();
    let at = || [number(&step["x"]), number(&step["y"])];
    let through = || given(&step["through"]).map_or(0, |through| u32::try_from(whole(through)).unwrap_or(0));
    match text(kind) {
        "move" => {
            let options = MoveOptions {
                attack_move: flag(&step["attackMove"]),
                waypoint: flag(&step["waypoint"]),
                safe: flag(&step["safe"]),
                through: through(),
                rush: flag(&step["rush"]),
            };
            moved.push(world.order_move(database, &of, at(), options));
        }
        "placed" => {
            let placed: Vec<(u32, [f64; 2])> = entries
                .iter()
                .filter_map(|entry| named(world, entry).map(|id| (id, [number(&entry["x"]), number(&entry["y"])])))
                .collect();
            let face = given(&step["face"]).map(number);
            moved.push(world.order_placed(database, &placed, face, flag(&step["attackMove"])));
        }
        "attack" => {
            // A step whose target names nothing in the world gives no order.
            let Some(target) = given(&step["target"]).and_then(|target| named(world, target)) else { return true };
            let hardpoint = given(&step["hp"]).map(whole);
            moved.push(world.order_attack(database, &of, target, hardpoint, through()));
        }
        "guard" => {
            let target = given(&step["target"]).and_then(|target| named(world, target));
            moved.push(world.order_guard(database, &of, target, at(), through()));
        }
        _ => world.order_stop(&of),
    }
    true
}

/// How many each group order moved, the wings and the forces, and the number of the last of each made, against the
/// reference's.
pub fn check(check: &mut Check<'_>, world: &World, moved: &[usize], answer: &Value) {
    let moved: Vec<f64> = moved.iter().map(|&count| count as f64).collect();
    check.numbers("group orders moved", &moved, &answer["moved"]);
    check.number("wings made", f64::from(world.wing_seq), &answer["wingSeq"]);
    let wings = list(&answer["wings"]);
    check.number("wings", world.wings.len() as f64, &Value::from(wings.len()));
    for (port, reference) in world.wings.iter().zip(wings) {
        wing(check, port, reference);
    }
    check.number("forces sent", f64::from(world.force_seq), &answer["forceSeq"]);
    let forces = list(&answer["forces"]);
    check.number("forces", world.forces.len() as f64, &Value::from(forces.len()));
    for (port, reference) in world.forces.iter().zip(forces) {
        force(check, port, reference);
    }
}

fn force(check: &mut Check<'_>, port: &Force, reference: &Value) {
    check.number("force", f64::from(port.id), &reference["id"]);
    check.number("force target", f64::from(port.target), &reference["target"]);
    check.text("force hardpoint", &super::fire::hardpoint_of(port.hardpoint), &reference["hp"]);
    check.number("force through", f64::from(port.through), &reference["through"]);
    let ids = |ids: &[u32]| ids.iter().map(|&id| f64::from(id)).collect::<Vec<f64>>();
    check.numbers("force ships", &ids(&port.ships), &reference["ships"]);
    check.numbers("force squadrons", &ids(&port.squads), &reference["squads"]);
    check.numbers("force numbers", &[port.stagger_end, f64::from(port.replans)], &reference["numbers"]);
}

fn wing(check: &mut Check<'_>, port: &GroupWing, reference: &Value) {
    check.number("wing", f64::from(port.id), &reference["id"]);
    let squads: Vec<f64> = port.squads.iter().map(|&id| f64::from(id)).collect();
    check.numbers("wing squadrons", &squads, &reference["squads"]);
    check.text("wing kind", name_of(port.kind), &reference["kind"]);
    check.numbers("wing point", &port.to, &reference["to"]);
    check.text("wing target", &optional(port.target), &reference["target"]);
    check.text("wing escort", &optional(port.escort), &reference["escort"]);
    check.text("wing escorted", &optional(port.escorted), &reference["escorted"]);
    match port.at {
        Some(at) => check.numbers("wing waits at", &at, &reference["at"]),
        None => check.text("wing waits at", "null", &reference["at"]),
    }
    check.flags("wing flags", &[port.follow, port.reached], &reference["flags"]);
    let numbers = [port.check, f64::from(port.still), port.speed, port.speed_at];
    check.numbers("wing numbers", &numbers, &reference["numbers"]);
}

/// A squadron's place beside the ship its wing escorts, against the reference's.
pub fn escort(check: &mut Check<'_>, squad: &Squad, reference: &Value) {
    let Some(place) = squad.plan.escort_place else {
        check.text("squad escort place", "null", reference);
        return;
    };
    check.number("squad escort wing", f64::from(place.wing), &reference["wing"]);
    check.number("squad escort ship", f64::from(place.ship), &reference["ship"]);
    check.flags("squad escort fixed", &[place.fixed], &Value::from(vec![reference["fixed"].clone()]));
    if place.fixed {
        let numbers = [place.start, place.end, place.goal].concat();
        let numbers = [numbers, vec![place.span]].concat();
        check.numbers("squad escort place", &numbers, &reference["numbers"]);
    }
}
