//! What the space world's comparison takes and compares of building: what is started, asked about, cancelled,
//! finished and raised, pads and types locked, a pad's holder and a player's credits set, and what may be built where;
//! and after the steps, what each ask answered, each unit's queues, building rising and pad, each side's types ever
//! bought and locked, the units holding queues, and finished upgrades' own objects.

use serde_json::{Value, json};
use space::{Unbuildable, World};
use xml::Database;

use super::check::{Check, type_name};
use super::{given, integer, text};
use crate::cases::{flag, list, number, whole};

/// Why a type cannot be built, as the reference words it: what is still needed is named by its key, which the
/// reference words with no text table as `db.t` does.
pub fn worded(why: &Unbuildable) -> String {
    match why {
        Unbuildable::Requires(key) => {
            format!("Requires {}", key.strip_prefix("TEXT_").unwrap_or(key).replace('_', " "))
        }
        other => other.words(),
    }
}

/// A step about building: whether the step was one. Units are by their places among the world's, the type by its name,
/// and a player the world lacks is none, for the builder's own. What a step asks is kept with its answer.
pub fn take(database: &Database, world: &mut World, step: &Value, answers: &mut Vec<(&'static str, Value)>) -> bool {
    let player = |world: &World, key: &str| given(&step[key]).map(integer).filter(|&id| world.player(id).is_some());
    // A unit by its place among the world's, or among a player's builders, counted round, where the step names one.
    let at = |world: &World, key: &str| {
        let index = given(&step[key]).map(whole)?;
        let among: Vec<usize> = if given(&step["pads"]).is_some_and(flag) {
            (0..world.units.len()).filter(|&place| world.units[place].is_pad).collect()
        } else if given(&step["among"]).is_some() {
            let builders = player(world, "among").map(|among| world.builders_of(database, among)).unwrap_or_default();
            builders.iter().filter_map(|&id| world.place_of(id)).collect()
        } else {
            return (index < world.units.len()).then_some(index);
        };
        among.get(index % among.len().max(1)).copied()
    };
    let kind = given(&step["type"])
        .map(|name| database.object_type(text(name)).unwrap_or_else(|| panic!("no type: {step}")).place());
    let words = |why: Option<Unbuildable>| why.map_or(Value::Null, |why| Value::from(worded(&why)));
    // The type named, or the one at its place among what the builder offers the player it builds for, counted round.
    let kind_at = |world: &World, builder: usize, player: Option<i32>| match given(&step["pick"]) {
        None => kind,
        Some(pick) => {
            let offered = player.map(|player| world.build_options(database, builder, player)).unwrap_or_default();
            (!offered.is_empty()).then(|| offered[whole(pick) % offered.len()])
        }
    };
    let builds = |world: &World, builder: usize| {
        let unit = &world.units[builder];
        player(world, "player").or(if unit.is_pad { unit.pad_owner } else { Some(unit.player) })
    };
    if given(&step["build"]).is_some() {
        if let Some(builder) = at(world, "build")
            && let Some(kind) = kind_at(world, builder, builds(world, builder))
        {
            let player = player(world, "player");
            answers.push(("build", words(world.start_build(database, builder, kind, player))));
        }
    } else if given(&step["cantBuild"]).is_some() {
        if let Some(builder) = at(world, "cantBuild")
            && let Some(kind) = kind_at(world, builder, builds(world, builder))
        {
            let player = player(world, "player");
            answers.push(("cant", words(world.cant_build(database, builder, kind, player))));
        }
    } else if given(&step["cancel"]).is_some() {
        if let Some(builder) = at(world, "cancel") {
            let queues = &world.units[builder].building.queues;
            let name =
                queues.get_index(whole(&step["queue"])).map_or_else(|| "none".to_owned(), |(name, _)| name.clone());
            world.cancel_build(database, builder, &name, whole(&step["index"]));
        }
    } else if given(&step["scriptBuild"]).is_some() {
        if let Some(pad) = at(world, "scriptBuild") {
            let holder = if world.units[pad].is_pad { world.units[pad].pad_owner } else { None };
            let kind = kind_at(world, pad, holder);
            answers.push(("script", Value::from(world.script_build(database, pad, kind, flag(&step["check"])))));
        }
    } else if given(&step["complete"]).is_some() {
        if let Some(builder) = at(world, "complete") {
            let player = player(world, "player");
            if let Some(kind) = kind_at(world, builder, player.or(Some(world.units[builder].player))) {
                world.complete_build(database, builder, kind, player);
            }
        }
    } else if given(&step["arrive"]).is_some() {
        if let (Some(id), Some(kind), Some(builder)) = (player(world, "arrive"), kind, at(world, "builder")) {
            let builder = world.units[builder].id;
            answers.push(("arrive", world.arrive(database, id, kind, builder).map_or(Value::Null, Value::from)));
        }
    } else {
        return take_more(database, world, step, answers, kind);
    }
    true
}

/// The rest of the steps about building, as [`take`] takes them.
fn take_more(
    database: &Database,
    world: &mut World,
    step: &Value,
    answers: &mut Vec<(&'static str, Value)>,
    kind: Option<usize>,
) -> bool {
    let player = |world: &World, key: &str| given(&step[key]).map(integer).filter(|&id| world.player(id).is_some());
    let at = |world: &World, key: &str| {
        let index = given(&step[key]).map(whole)?;
        if !given(&step["pads"]).is_some_and(flag) {
            return (index < world.units.len()).then_some(index);
        }
        let pads: Vec<usize> = (0..world.units.len()).filter(|&place| world.units[place].is_pad).collect();
        pads.get(index % pads.len().max(1)).copied()
    };
    if given(&step["raise"]).is_some() {
        if let Some(id) = player(world, "raise") {
            let at = at(world, "at").map(|at| world.units[at].id);
            world.upgrade_station(database, id, at);
        }
    } else if given(&step["lockPad"]).is_some() {
        if let Some(pad) = at(world, "lockPad") {
            world.units[pad].building.pad_locked = true;
        }
    } else if given(&step["lockTech"]).is_some() {
        if let (Some(id), Some(kind)) = (player(world, "lockTech"), kind)
            && let Some(owner) = world.player_mut(id)
        {
            owner.locked_tech.insert(kind);
        }
    } else if given(&step["padOwner"]).is_some() {
        if let Some(pad) = at(world, "padOwner") {
            world.units[pad].pad_owner = player(world, "player");
        }
    } else if given(&step["credits"]).is_some() {
        if let Some(owner) = player(world, "credits").and_then(|id| world.player_mut(id)) {
            owner.credits = number(&step["amount"]);
        }
    } else if given(&step["builders"]).is_some() {
        if let Some(id) = player(world, "builders") {
            answers.push(("builders", json!(world.builders_of(database, id))));
        }
    } else if given(&step["options"]).is_some() {
        if let (Some(builder), Some(id)) = (at(world, "options"), player(world, "player")) {
            let names: Vec<String> =
                world.build_options(database, builder, id).iter().map(|&kind| type_name(database, kind)).collect();
            answers.push(("options", json!(names)));
        }
    } else if given(&step["owned"]).is_some() {
        if let Some(id) = player(world, "owned") {
            answers.push(("owned", json!(world.owned_count(database, id, text(&step["name"])))));
        }
    } else if given(&step["queued"]).is_some() {
        if let (Some(id), Some(kind)) = (player(world, "queued"), kind) {
            answers.push(("queued", json!(world.queued_count(id, kind, flag(&step["teamWide"])))));
        }
    } else if given(&step["queuedPop"]).is_some() {
        if let Some(id) = player(world, "queuedPop") {
            answers.push(("pop", Value::from(world.queued_pop(database, id))));
        }
    } else {
        return false;
    }
    true
}

/// What each ask answered, and the world's building at the end.
pub fn check(check: &mut Check<'_>, database: &Database, world: &World, answers: &[(&str, Value)], reference: &Value) {
    let asked = list(&reference["answers"]);
    check.number("build answers", answers.len() as f64, &Value::from(asked.len()));
    for ((kind, port), reference) in answers.iter().zip(asked) {
        check.text("build ask", kind, &reference[0]);
        if *kind == "pop" {
            check.number("build answer", port.as_f64().unwrap_or(f64::NAN), &reference[1]);
        } else {
            check.text("build answer", &port.to_string(), &Value::from(reference[1].to_string()));
        }
    }
    for (port, reference) in world.units.iter().zip(list(&reference["units"])) {
        let building = &port.building;
        // A station an upgrade replaced keeps, in the reference, the very queues the new one took: read them there.
        let mut holder = port;
        while let Some(next) = holder.building.replaced_by.and_then(|id| world.unit(id)) {
            holder = next;
        }
        let queues = list(&reference["queues"]);
        check.number("queues", holder.building.queues.len() as f64, &Value::from(queues.len()));
        for ((name, queue), reference) in holder.building.queues.iter().zip(queues) {
            check.text("queue", name, &reference[0]);
            let items = list(&reference[1]);
            check.number("queued", queue.len() as f64, &Value::from(items.len()));
            for (item, reference) in queue.iter().zip(items) {
                check.text("queued type", &type_name(database, item.kind), &reference[0]);
                check.number("queued player", f64::from(item.player), &reference[1]);
                check.numbers("queued time", &[item.total, item.left], &Value::from(list(reference)[2..].to_vec()));
            }
        }
        match building.construction {
            Some(rising) => {
                let result = rising.result.map_or_else(|| "null".to_owned(), |kind| type_name(database, kind));
                let given = &reference["construction"];
                check.text("rising into", &result, &Value::from(optional_name(&given[0])));
                check.numbers("rising", &[rising.left, rising.total], &Value::from(list(given)[1..].to_vec()));
            }
            None => check.text("rising", "null", &reference["construction"]),
        }
        let pad = [building.pad_child, building.pad_of].map(|id| id.map_or(f64::NAN, f64::from));
        let reference_pad: Vec<Value> = list(&reference["pad"])[..2]
            .iter()
            .map(|id| if id.is_null() { Value::from("NaN") } else { id.clone() })
            .collect();
        check.numbers("pad", &pad, &Value::from(reference_pad));
        check.flags("pad locked", &[building.pad_locked], &Value::from(vec![reference["pad"][2].clone()]));
    }
    let players = std::iter::once(&world.neutral).chain(&world.players);
    for (port, reference) in players.zip(list(&reference["players"])) {
        let bought: Vec<String> =
            port.ever_bought.iter().map(|(&kind, &count)| format!("{} {count:?}", type_name(database, kind))).collect();
        let reference_bought: Vec<String> = list(&reference["everBought"])
            .iter()
            .map(|row| format!("{} {:?}", text(&row[0]), number(&row[1])))
            .collect();
        check.texts("ever bought", &bought, &Value::from(reference_bought));
        let locked: Vec<String> = port.locked_tech.iter().map(|&kind| type_name(database, kind)).collect();
        check.texts("locked tech", &locked, &reference["lockedTech"]);
    }
    let holders: Vec<f64> = world.queue_holders.iter().map(|&id| f64::from(id)).collect();
    check.numbers("queue holders", &holders, &reference["holders"]);
    let objects = list(&reference["upgradeObjects"]);
    check.number("upgrade objects", world.upgrade_objects.len() as f64, &Value::from(objects.len()));
    for (port, reference) in world.upgrade_objects.iter().zip(objects) {
        check.number("upgrade object id", f64::from(port.id), &reference[0]);
        check.text("upgrade object type", &type_name(database, port.kind), &reference[1]);
        check.number("upgrade object player", f64::from(port.player), &reference[2]);
        let [x, y, z] = port.place;
        check.numbers("upgrade object", &[x, y, z, port.heading], &Value::from(list(reference)[3..].to_vec()));
    }
}

/// A type's name the reference gives, or null where none.
fn optional_name(given: &Value) -> String {
    given.as_str().map_or_else(|| "null".to_owned(), str::to_owned)
}
