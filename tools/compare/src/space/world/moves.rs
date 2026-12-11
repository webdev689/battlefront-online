//! What the space world's comparison takes and compares of ships' movement: the steps that order units, with orders
//! queued after; and each unit's order and those queued, its home, its turn where it stands, the speed it may go at,
//! whether it is under way, its guard, hunt and broadsides, and its route.

use serde_json::Value;
use space::{Order, OrderKind, Unit, World};

use super::check::{Check, optional};
use super::text;
use crate::cases::{flag, list, number, whole};

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

fn kind_of(name: &str) -> OrderKind {
    match name {
        "move" => OrderKind::Move,
        "attackmove" => OrderKind::AttackMove,
        "attack" => OrderKind::Attack,
        "guard" => OrderKind::Guard,
        _ => OrderKind::Idle,
    }
}

pub(super) const fn name_of(kind: OrderKind) -> &'static str {
    match kind {
        OrderKind::Idle => "idle",
        OrderKind::Move => "move",
        OrderKind::AttackMove => "attackmove",
        OrderKind::Attack => "attack",
        OrderKind::Guard => "guard",
    }
}

/// An order as a step gives it, its target by its place among the world's units, or now and then by its place among
/// the world's squadrons, where there is that one.
pub(super) fn order_of(world: &World, step: &Value) -> Order {
    let squad = given(&step["targetSquad"]).and_then(|at| world.squads.get(whole(at))).map(|squad| squad.id);
    let optional_number = |key: &str| given(&step[key]).map(number);
    let pair = |key: &str| given(&step[key]).map(|point| [number(&point["x"]), number(&point["y"])]);
    Order {
        kind: kind_of(text(&step["kind"])),
        point: pair("point"),
        target: squad.or_else(|| given(&step["target"]).and_then(|at| world.units.get(whole(at))).map(|unit| unit.id)),
        face: optional_number("face"),
        start_at: optional_number("startAt"),
        pace: optional_number("pace"),
        reach: optional_number("reach").unwrap_or(0.0),
        offset: pair("offset"),
        meet_at: optional_number("meetAt"),
        hunt: given(&step["hunt"]).is_some_and(flag),
        through: given(&step["through"]).map_or(0, |through| u32::try_from(whole(through)).unwrap_or(0)),
        group: optional_number("group").unwrap_or(0.0),
        ..Order::default()
    }
}

/// Takes a step that orders a unit, where it is one; whether it was. The orders queued after replace those queued.
pub fn take(world: &mut World, step: &Value) -> bool {
    let Some(ordered) = given(&step["order"]) else { return false };
    let order = order_of(world, step);
    let queue: Option<Vec<Order>> =
        given(&step["queue"]).map(|queue| list(queue).iter().map(|queued| order_of(world, queued)).collect());
    if whole(ordered) < world.units.len() {
        world.set_order(whole(ordered), order, flag(&step["keep"]));
        if let Some(queue) = queue {
            world.units[whole(ordered)].queue = queue;
        }
    }
    true
}

fn pair_or_null(check: &mut Check<'_>, what: &str, port: Option<[f64; 2]>, reference: &Value) {
    match port {
        Some(pair) => check.numbers(what, &pair, reference),
        None => check.text(what, "null", reference),
    }
}

pub(super) fn order(check: &mut Check<'_>, what: &str, port: &Order, reference: &Value) {
    check.text(&format!("{what} kind"), name_of(port.kind), &reference["kind"]);
    pair_or_null(check, &format!("{what} point"), port.point, &reference["point"]);
    check.text(&format!("{what} target"), &optional(port.target), &reference["target"]);
    check.text(&format!("{what} wing"), &optional(port.wing), &reference["wing"]);
    check.text(&format!("{what} guard"), &optional(port.guard), &reference["guard"]);
    check.text(&format!("{what} force"), &optional(port.force), &reference["force"]);
    check.text(&format!("{what} hardpoint"), &super::fire::hardpoint_of(port.hardpoint), &reference["hp"]);
    let [check_x, check_y, check_at] = port.check.unwrap_or([f64::NAN; 3]);
    let numbers = [
        port.face.unwrap_or(f64::NAN),
        port.start_at.unwrap_or(f64::NAN),
        port.pace.unwrap_or(f64::NAN),
        port.reach,
        port.meet_at.unwrap_or(f64::NAN),
        check_x,
        check_y,
        check_at,
        f64::from(port.through),
        port.group,
    ];
    check.numbers(&format!("{what} numbers"), &numbers, &reference["numbers"]);
    pair_or_null(check, &format!("{what} offset"), port.offset, &reference["offset"]);
    let flags = [port.reached, port.hunt, port.auto, port.was_alone];
    check.flags(&format!("{what} flags"), &flags, &reference["flags"]);
}

/// How a unit moves, against how the reference's does.
pub fn unit(check: &mut Check<'_>, world: &World, port: &Unit, reference: &Value) {
    let moving = &reference["moving"];
    order(check, "order", &port.order, &moving["order"]);
    pair_or_null(check, "stops at", world.paths.slot_of(u64::from(port.id)), &moving["slotAt"]);
    let queue = list(&moving["queue"]);
    check.number("queued", port.queue.len() as f64, &Value::from(queue.len()));
    for (port, reference) in port.queue.iter().zip(queue) {
        order(check, "queued order", port, reference);
    }
    pair_or_null(check, "home", port.home_of.map(|_| port.home), &moving["home"]);
    let home_is_order = port.home_of == Some(port.order.id);
    check.flags("home is order", &[home_is_order], &Value::from(vec![moving["homeIsOrder"].clone()]));
    check.numbers("moving", &[port.tip.unwrap_or(f64::NAN), port.cruise, port.hunt_timer], &moving["numbers"]);
    check.flags("going", &[port.going], &Value::from(vec![moving["going"].clone()]));
    let guard = &moving["guard"];
    check.text("guard follows", &optional(port.guard_follow), &guard[0]);
    pair_or_null(check, "guard at", port.guard_at, &guard[1]);
    check.text("guard of", &optional(port.guard_of), &guard[2]);
    match port.sides {
        Some(sides) => check.numbers("sides", &sides, &moving["sides"]),
        None => check.text("sides", "null", &moving["sides"]),
    }
    let given_route = &moving["route"];
    let Some(route) = world.paths.route(u64::from(port.id)) else {
        check.text("route", "null", given_route);
        return;
    };
    check.numbers("route goal", &route.goal, &given_route["goal"]);
    let points = route.points.as_ref().map_or(-1.0, |points| points.len() as f64);
    check.numbers(
        "route",
        &[points, route.next as f64],
        &Value::from(vec![given_route["points"].clone(), given_route["next"].clone()]),
    );
    let is_order = route.order == Some(port.order.id);
    check.flags("route is order's", &[is_order], &Value::from(vec![given_route["isOrder"].clone()]));
}
