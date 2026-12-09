//! What the space world's comparison takes and compares of squadrons and what units keep: the steps that order a
//! squadron and tell a unit to launch what it keeps; each squadron; and each fighter's place in its squadron, what
//! launched a unit or squadron, and what a unit keeps.

use serde_json::Value;
use space::{Unit, World};
use xml::Database;

use super::check::{Check, optional, type_name};
use super::moves::{order, order_of};
use crate::cases::{flag, list, whole};

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// Takes a step about squadrons, where it is one; whether it was. A squadron ordered is by its place among the
/// world's, the orders queued after replacing those queued; a unit told to launch is one of those that keep any, by
/// its place among them, and what it answered is kept.
pub fn take(database: &Database, world: &mut World, step: &Value, deploys: &mut Vec<bool>) -> bool {
    if let Some(ordered) = given(&step["squadOrder"]) {
        let order = order_of(world, step);
        let queue: Option<Vec<_>> =
            given(&step["queue"]).map(|queue| list(queue).iter().map(|queued| order_of(world, queued)).collect());
        if whole(ordered) < world.squads.len() {
            world.set_squad_order(whole(ordered), order, flag(&step["keep"]));
            if let Some(queue) = queue {
                world.squads[whole(ordered)].queue = queue;
            }
        }
    } else if let Some(deploy) = given(&step["deploy"]) {
        let keepers: Vec<usize> = (0..world.units.len()).filter(|&at| !world.units[at].garrison.is_empty()).collect();
        if !keepers.is_empty() {
            deploys.push(world.deploy_squad(database, keepers[whole(deploy) % keepers.len()]));
        }
    } else {
        return false;
    }
    true
}

/// Each squadron, against the reference's.
pub fn squads(check: &mut Check<'_>, database: &Database, world: &World, reference: &Value) {
    let squads = list(reference);
    check.number("squads", world.squads.len() as f64, &Value::from(squads.len()));
    for (port, reference) in world.squads.iter().zip(squads) {
        check.number("squad", f64::from(port.id), &reference["id"]);
        check.text("squad type", &type_name(database, port.kind), &reference["type"]);
        check.text("squad name", &optional(port.unit_name.as_ref()), &reference["unitName"]);
        let named = |place: Option<usize>| place.map_or_else(|| "null".to_owned(), |place| type_name(database, place));
        check.text("squad team of", &named(port.team_of), &reference["teamOf"]);
        check.text("squad team type", &named(port.team_type), &reference["teamType"]);
        check.number("squad player", f64::from(port.player), &reference["player"]);
        let fighters: Vec<f64> = port.fighters.iter().map(|&id| f64::from(id)).collect();
        check.numbers("squad fighters", &fighters, &reference["fighters"]);
        let members: Vec<&str> = list(&reference["members"]).iter().map(|name| name.as_str().unwrap_or("")).collect();
        check.tally.text(check.case, "squad members", &format!("{:?}", port.members), &format!("{members:?}"));
        order(check, "squad order", &port.order, &reference["order"]);
        let queue = list(&reference["queue"]);
        check.number("squad queued", port.queue.len() as f64, &Value::from(queue.len()));
        for (port, reference) in port.queue.iter().zip(queue) {
            order(check, "squad queued order", port, reference);
        }
        check.text("squad target", &optional(port.target), &reference["target"]);
        check.text("squad carrier", &optional(port.carrier), &reference["carrier"]);
        check.text("squad size class", port.size_class, &reference["sizeClass"]);
        check.flags("squad flags", &[port.dead, port.is_bomber, port.alone, port.stacked], &reference["flags"]);
        let numbers = [port.x, port.y, port.heading, port.scan_timer, port.pop, port.size, port.speed];
        check.numbers("squad numbers", &numbers, &reference["numbers"]);
        match port.replenish {
            Some(replenish) => {
                check.number("squad replenish leader", f64::from(replenish.leader), &reference["replenish"]["leader"]);
                check.numbers(
                    "squad replenish",
                    &[replenish.every, replenish.timer],
                    &reference["replenish"]["numbers"],
                );
            }
            None => check.text("squad replenish", "null", &reference["replenish"]),
        }
    }
}

/// A unit's place in its squadron, what launched it and what it keeps, against the reference's.
pub fn unit(check: &mut Check<'_>, database: &Database, port: &Unit, reference: &Value) {
    match port.wing {
        Some(wing) => {
            let given = &reference["wing"];
            check.number("wing squad", f64::from(wing.squad), &given["squad"]);
            check.number("wing member", wing.member as f64, &given["member"]);
            check.flags("wing launched", &[wing.launched], &Value::from(vec![given["launched"].clone()]));
            check.numbers("wing slot", &wing.slot, &given["slot"]);
        }
        None => check.text("wing", "null", &reference["wing"]),
    }
    check.text("carrier", &optional(port.carrier), &reference["carrier"]);
    check.flags("starting spawns placed", &[port.garrison_placed], &Value::from(vec![reference["placed"].clone()]));
    let garrison = list(&reference["garrison"]);
    check.number("garrison", port.garrison.len() as f64, &Value::from(garrison.len()));
    for (port, reference) in port.garrison.iter().zip(garrison) {
        check.text("garrison type", &type_name(database, port.kind), &reference["type"]);
        check.number("garrison want", port.want, &reference["want"]);
        check.number("garrison remaining", port.remaining, &reference["remaining"]);
        check.number("garrison spawned", port.spawned, &reference["spawned"]);
        let live: Vec<f64> = port.live.iter().map(|&id| f64::from(id)).collect();
        check.numbers("garrison live", &live, &reference["live"]);
    }
}
