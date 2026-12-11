//! What the space world's comparison takes and compares of squadrons and what units keep: the steps that order a
//! squadron and tell a unit to launch what it keeps; each squadron; and each fighter's place in its squadron, what
//! launched a unit or squadron, and what a unit keeps.

use serde_json::Value;
use space::{FighterState, RouteKey, Squad, SquadronMode, Unit, World};
use xml::Database;

use super::check::{Check, optional, type_name};
use super::moves::{order, order_of};
use crate::cases::{flag, list, number, whole};

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// Takes a step about squadrons, where it is one; whether it was. A squadron ordered is by its place among the
/// world's, the orders queued after replacing those queued; a unit told to launch is one of those that keep any, by
/// its place among them, and what it answered is kept. A squadron is held from opening fire, put in the dogfight cell
/// chosen about a point, set upon there by another squadron, or taken out of its cell, each by its place. A fighter
/// killed is one of the live ones, by its place among them, counted round.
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
    } else if let Some(held) = given(&step["squadOpportunity"]) {
        if let Some(squad) = world.squads.get_mut(whole(held)) {
            squad.no_opportunity = flag(&step["held"]);
        }
    } else if let Some(joins) = given(&step["dogJoin"]) {
        if whole(joins) < world.squads.len() {
            let key = world.dog_choose(number(&step["x"]), number(&step["y"]));
            world.dog_join(whole(joins), key);
        }
    } else if let Some(answers) = given(&step["dogAnswer"]) {
        let by = world.squads.get(whole(&step["by"])).map(|squad| squad.id);
        if let Some(by) = by.filter(|_| whole(answers) < world.squads.len()) {
            world.dog_answer(database, whole(answers), by);
        }
    } else if let Some(leaves) = given(&step["dogLeave"]) {
        if whole(leaves) < world.squads.len() {
            world.dog_remove(whole(leaves));
        }
    } else if let Some(lose) = given(&step["lose"]) {
        let fighters: Vec<u32> =
            world.units.iter().filter(|unit| unit.wing.is_some() && !unit.dead).map(|unit| unit.id).collect();
        if !fighters.is_empty() {
            world.kill(database, fighters[whole(lose) % fighters.len()], None);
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
        plan(check, port, &reference["plan"]);
        super::fields::squad(check, world, port, &reference["fields"]);
    }
}

/// What a squadron is set on after its turn, against the reference's.
fn plan(check: &mut Check<'_>, squad: &Squad, reference: &Value) {
    let plan = &squad.plan;
    let mode = plan.mode.map_or("null", |mode| match mode {
        SquadronMode::Idle => "idle",
        SquadronMode::Move => "move",
        SquadronMode::Combat => "combat",
    });
    check.text("squad mode", mode, &reference["mode"]);
    check.text("squad fire target", &optional(plan.fire_target), &reference["fireTarget"]);
    check.number("squad dogfight cell", plan.dog_key, &reference["dogKey"]);
    let flags = [plan.approach, plan.routed, plan.run_in, squad.no_opportunity];
    check.flags("squad plan flags", &flags, &reference["flags"]);
    let numbers = [plan.hunt_timer, plan.cruise, plan.error, plan.travel.unwrap_or(f64::NAN)];
    check.numbers("squad plan numbers", &numbers, &reference["numbers"]);
    point(check, "squad home", plan.home, &reference["home"]);
    let home_is_order = plan.home_of == Some(squad.order.id);
    check.flags("squad home is order", &[home_is_order], &Value::from(vec![reference["homeIsOrder"].clone()]));
    match plan.aim {
        Some(aim) => {
            if has(check, "squad aim", &reference["aim"]) {
                check.numbers("squad aim", &aim, &reference["aim"]);
            }
        }
        None => check.text("squad aim", "null", &reference["aim"]),
    }
    let aimed = plan.aim_hp.map(|(unit, which)| format!("[{unit},{which}]"));
    check.text("squad aim hardpoint", &optional(aimed), &reference["aimHp"]);
    let picked = plan.pick.map(|(of, which)| format!("[{of},{}]", optional(which)));
    check.text("squad pick", &optional(picked), &reference["pick"]);
    point(check, "squad goal", plan.goal_point(), &reference["goal"]);
    match plan.about {
        Some(about) if has(check, "squad about", &reference["about"]) => {
            point(check, "squad about", Some(about.at), &reference["about"]["at"]);
            check.flags("squad about cell", &[about.cell], &Value::from(vec![reference["about"]["cell"].clone()]));
        }
        Some(_) => {}
        None => check.text("squad about", "null", &reference["about"]),
    }
    point(check, "squad idle from", plan.idle_from, &reference["idleFrom"]);
    match plan.chase {
        Some(chase) if has(check, "squad chase", &reference["chase"]) => {
            let given = &reference["chase"];
            check.number("squad chase of", f64::from(chase.of), &given["of"]);
            point(check, "squad chase at", Some(chase.at), &given["at"]);
            check.number("squad chase looks at", chase.look_at, &given["lookAt"]);
        }
        Some(_) => {}
        None => check.text("squad chase", "null", &reference["chase"]),
    }
    match plan.route {
        Some(route) if has(check, "squad route", &reference["route"]) => {
            let given = &reference["route"];
            check.numbers(
                "squad route",
                &[route.goal, route.from, route.way].concat(),
                &[
                    given["goal"][0].clone(),
                    given["goal"][1].clone(),
                    given["from"][0].clone(),
                    given["from"][1].clone(),
                    given["way"][0].clone(),
                    given["way"][1].clone(),
                ]
                .into(),
            );
            let is_order = route.key == RouteKey::Order(squad.order.id);
            let is_chase = plan.chase.is_some_and(|chase| route.key == RouteKey::Chase(chase.number));
            let flags = Value::from(vec![given["done"].clone(), given["isOrder"].clone(), given["isChase"].clone()]);
            check.flags("squad route flags", &[route.done, is_order, is_chase], &flags);
            let wing = match route.key {
                RouteKey::Wing(wing) => Some(wing),
                _ => None,
            };
            check.text("squad route wing", &optional(wing), &given["wing"]);
        }
        Some(_) => {}
        None => check.text("squad route", "null", &reference["route"]),
    }
    let guard = &reference["guard"];
    check.text("squad guard follows", &optional(plan.guard_follow), &guard[0]);
    point(check, "squad guard at", plan.guard.0, &guard[1]);
    check.text("squad guard of", &optional(plan.guard.1), &guard[2]);
    match plan.resume.filter(|_| squad.order.auto) {
        Some(resume) => {
            if has(check, "squad resume", &reference["resume"]) {
                order(check, "squad resume", &resume, &reference["resume"]);
            }
        }
        None => check.text("squad resume", "null", &reference["resume"]),
    }
    super::groups::escort(check, squad, &reference["escort"]);
}

/// A point, or none, against the reference's.
fn point(check: &mut Check<'_>, what: &str, port: Option<[f64; 2]>, reference: &Value) {
    match port {
        Some(point) => {
            if has(check, what, reference) {
                check.numbers(what, &point, reference);
            }
        }
        None => check.text(what, "null", reference),
    }
}

/// Whether the reference has a value where the port has one: a difference counted where it has none.
fn has(check: &mut Check<'_>, what: &str, reference: &Value) -> bool {
    if reference.is_null() {
        check.text(what, "a value", reference);
    }
    !reference.is_null()
}

/// What a fighter keeps as it flies, against the reference's.
fn flight(check: &mut Check<'_>, port: &FighterState, reference: &Value) {
    check.text("fighter partner", &optional(port.partner), &reference["partner"]);
    check.flags("fighter attacking", &[port.attacking], &Value::from(vec![reference["attacking"].clone()]));
    check.text("fighter fires at", &optional(port.fire_at), &reference["fireAt"]);
    let numbers = [port.lock, port.looping, port.avoiding, port.yaw_rate];
    check.numbers("fighter flight", &numbers, &reference["numbers"]);
    match port.course {
        Some(course) if has(check, "fighter course", &reference["move"]) => {
            let given = &reference["move"];
            let [x, y, z] = course.goal;
            let numbers = [x, y, z, course.goal_height, course.want, course.want_if_hit, course.turn_factor];
            check.numbers("fighter course", &numbers, &given["numbers"]);
            check.flags("fighter course flags", &[course.loop_allowed, course.leader], &given["flags"]);
        }
        Some(_) => {}
        None => check.text("fighter course", "null", &reference["move"]),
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
            flight(check, &wing.flight, &given["flight"]);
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
