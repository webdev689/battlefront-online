//! What the space world's comparison takes and compares of arrivals: reinforcements waited on, called in and asked
//! about, companies' bonuses left to carry and jumps held; and after the steps, what each call-in and ask answered,
//! the bonuses left to carry, each unit's jump and arrival vulnerability, each squadron's jump, and each side's
//! reinforcements waiting.

use serde_json::Value;
use space::{Barred, World};
use xml::Database;

use super::check::{Check, optional, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number};

/// A step about arrivals: whether the step was one. What a call-in or an ask answers is kept, a player the world
/// lacks answering as one with nothing waiting.
pub fn take(database: &Database, world: &mut World, step: &Value, calls: &mut Vec<Option<String>>) -> bool {
    let kind = |key: &str| {
        given(&step[key]).map(|name| database.object_type(text(name)).unwrap_or_else(|| panic!("no type: {step}")))
    };
    let player = |world: &World, key: &str| given(&step[key]).map(integer).filter(|&id| world.player(id).is_some());
    let point = || [number(&step["x"]), number(&step["y"])];
    let heading = given(&step["heading"]).map(number);
    let words = |barred: Barred| barred.words().to_owned();
    if given(&step["wait"]).is_some() {
        if let (Some(id), Some(kind)) = (player(world, "wait"), kind("type"))
            && let Some(owner) = world.player_mut(id)
        {
            owner.reinforcements.push(kind.place());
        }
    } else if given(&step["reinforce"]).is_some() {
        let answer = match (player(world, "reinforce"), kind("type")) {
            (Some(id), Some(kind)) => world.deploy_reinforcement(database, id, kind.place(), point(), heading).err(),
            _ => Some(Barred::NotAvailable),
        };
        calls.push(answer.map(words));
    } else if given(&step["cant"]).is_some() {
        if let Some(id) = player(world, "cant") {
            let kind = kind("type");
            calls.push(world.cant_reinforce(database, id, point(), kind.as_ref(), heading).map(words));
        }
    } else if given(&step["carry"]).is_some() {
        if let (Some(id), Some(kind), Some(company)) = (player(world, "carry"), kind("type"), kind("company")) {
            world.carry_on_arrival(id, kind.place(), company.place());
        }
    } else if let Some(held) = given(&step["holdJumps"]) {
        world.hold_hyperspace = flag(held);
    } else {
        return false;
    }
    true
}

/// What each call-in and ask answered, and the world's arrivals at the end.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, calls: &[Option<String>], reference: &Value) {
    let port: Vec<String> = calls.iter().map(|answer| optional(answer.as_ref())).collect();
    let answers: Vec<String> = list(&reference["calls"]).iter().map(|answer| optional(answer.as_str())).collect();
    check.tally.text(check.case, "call-ins", &format!("{port:?}"), &format!("{answers:?}"));
    let carried = list(&reference["carried"]);
    check.number("carried", world.carried.len() as f64, &Value::from(carried.len()));
    for (port, reference) in world.carried.iter().zip(carried) {
        check.number("carried player", f64::from(port.player), &reference[0]);
        check.text("carried type", &type_name(database, port.kind), &reference[1]);
        check.text("carried company", &type_name(database, port.company), &reference[2]);
    }
    for (port, reference) in world.units.iter().zip(list(&reference["units"])) {
        let jump =
            port.hyper.map(|jump| [jump.frame, jump.to[0], jump.to[1], jump.heading, f64::from(u8::from(jump.shown))]);
        maybe_numbers(check, "unit jump", jump.as_ref().map(|jump| &jump[..]), &reference[0]);
        let vulnerable = port.vulnerable.map(|vulnerable| [vulnerable.until, vulnerable.factor]);
        maybe_numbers(check, "unit vulnerable", vulnerable.as_ref().map(|numbers| &numbers[..]), &reference[1]);
    }
    let squads: Vec<f64> = world.squads.iter().map(|squad| squad.hyper).collect();
    check.numbers("squad jumps", &squads, &reference["squads"]);
    let sides = std::iter::once(&world.neutral).chain(&world.players);
    let waiting = list(&reference["waiting"]);
    check.number("sides waiting", (world.players.len() + 1) as f64, &Value::from(waiting.len()));
    for (side, reference) in sides.zip(waiting) {
        let names: Vec<String> = side.reinforcements.iter().map(|&kind| type_name(database, kind)).collect();
        check.texts("waiting", &names, reference);
    }
}

/// Numbers both sides have, or else whether each has any: a jump or a vulnerability on one side only is a difference.
fn maybe_numbers(check: &mut Check<'_>, what: &str, port: Option<&[f64]>, reference: &Value) {
    match port {
        Some(port) if !reference.is_null() => check.numbers(what, port, reference),
        _ => {
            let has = |some: bool| if some { "some" } else { "null" };
            check.text(what, has(port.is_some()), &Value::from(has(!reference.is_null())));
        }
    }
}
