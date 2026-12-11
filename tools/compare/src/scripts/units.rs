//! Units as scripts read them (`reference/scripts/units.mjs`): each case's units and squadrons made in the port's
//! space world, handed to its game scoring script, changed between rounds as the case says, and every message and
//! error the script left, and the numbers drawn, compared.

use std::cell::RefCell;
use std::rc::Rc;

use scripts::{HostSetup, Record, ScriptFile, ScriptHost, SpaceBattle};
use serde_json::Value;
use space::{Hit, Order, OrderKind, PlayerSetup, World};

use crate::cases::{Tally, flag, list, number, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

#[expect(clippy::cast_possible_truncation, reason = "the case's whole numbers fit")]
fn integer(value: &Value) -> i32 {
    number(value) as i32
}

fn world_of(case: &Value, database: &xml::Database) -> (World, Vec<u32>) {
    let seed = u32::try_from(whole(&case["seed"])).unwrap_or_default();
    let mut world = World::new(database, [-1000.0, -1000.0], [1000.0, 1000.0], seed)
        .unwrap_or_else(|refused| panic!("no world: {refused:?}"));
    for faction in ["Empire", "Rebel"] {
        world.add_team(faction);
    }
    for id in 0..2 {
        let setup = PlayerSetup {
            human: id == 0,
            credits: 0.0,
            pop_cap: 0.0,
            name: String::new(),
            difficulty: "easy".to_owned(),
        };
        world.add_player(database, id, id, &setup).unwrap_or_else(|refused| panic!("{refused:?}"));
    }
    let mut things = Vec::new();
    for spawn in list(&case["spawns"]) {
        let kind = database.object_type(text(&spawn["type"])).unwrap_or_else(|| panic!("no type: {spawn}"));
        let place = [number(&spawn["x"]), number(&spawn["y"]), number(&spawn["heading"])];
        if let Some(made) = world.spawn(database, &kind, integer(&spawn["player"]), place) {
            things.push(made);
        }
    }
    (world, things)
}

/// A unit or squadron's first member: a squadron's first fighter, else itself.
fn lead(world: &World, id: u32) -> Option<u32> {
    match world.squad(id) {
        Some(squad) => squad.fighters.first().copied(),
        None => Some(id),
    }
}

/// A change of the case's made to the world, as the reference's side makes it.
fn apply(world: &mut World, database: &xml::Database, things: &[u32], step: &Value) {
    let thing = things[whole(&step["thing"])];
    let other = |key: &str| step.get(key).filter(|value| !value.is_null()).map(|value| things[whole(value)]);
    let kind = text(&step["kind"]);
    if kind == "order" {
        let order = match text(&step["order"]) {
            "idle" => Order::default(),
            ordered => {
                let kind = match ordered {
                    "move" => OrderKind::Move,
                    "attack" => OrderKind::Attack,
                    _ => OrderKind::Guard,
                };
                Order { kind, target: other("target"), ..Order::default() }
            }
        };
        if let Some(squad) = world.squads.iter_mut().find(|squad| squad.id == thing) {
            squad.order = order;
        } else if let Some(place) = world.place_of(thing) {
            world.units[place].order = order;
        }
        return;
    }
    if kind == "wipe" {
        let fighters = world.squad(thing).map_or_else(|| vec![thing], |squad| squad.fighters.clone());
        for fighter in fighters {
            world.kill(database, fighter, None);
        }
        return;
    }
    let member = step.get("member").filter(|value| !value.is_null()).map(whole);
    let picked = match (world.squad(thing), member) {
        (Some(squad), Some(member)) => squad.fighters.get(member % squad.fighters.len().max(1)).copied(),
        _ => lead(world, thing),
    };
    let Some(unit) = picked else { return };
    let Some(place) = world.place_of(unit) else { return };
    match kind {
        "damage" => world.damage(database, unit, number(&step["amount"]), &Hit::default()),
        "kill" => world.kill(database, unit, None),
        "target" => {
            let target = other("target").and_then(|target| lead(world, target));
            world.units[place].target = target;
        }
        "field" => {
            let fields = &mut world.units[place].fields;
            let on = flag(&step["on"]);
            match text(&step["field"]) {
                "nebula" => fields.nebula = on,
                "asteroids" => fields.asteroids = on,
                _ => fields.ion = on,
            }
        }
        "engine" => {
            for hardpoint in &mut world.units[place].hardpoints {
                if hardpoint.kind == "HARD_POINT_ENGINE" {
                    hardpoint.alive = false;
                }
            }
        }
        "selectable" => world.units[place].selectable = flag(&step["on"]),
        _ => {
            let carrier = other("carrier").and_then(|carrier| lead(world, carrier));
            world.units[place].carrier = carrier;
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = Rc::new(crate::galaxy::database(&case["texts"]));
        let (world, things) = world_of(case, &database);
        let battle = Rc::new(RefCell::new(SpaceBattle { world, database: Rc::clone(&database) }));
        let path = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA".to_owned();
        let files = vec![ScriptFile { path, text: text(&case["script"]).as_bytes().to_vec() }];
        let setup = HostSetup {
            map_file: "Space".to_owned(),
            campaign: false,
            net: false,
            human: Some(0),
            global_values: Record::new(),
        };
        let mut host = ScriptHost::new(Rc::clone(&battle), files, setup);
        for &thing in &things {
            let object = host.object(thing).unwrap_or_else(|| panic!("no object for {thing}"));
            host.tell(b"Unit_Given", vec![object]);
        }
        host.prime();
        let changes = list(&case["changes"]);
        for (round, length) in list(&case["lengths"]).iter().enumerate() {
            for step in changes.get(round).map_or(&[][..], list) {
                apply(&mut battle.borrow_mut().world, &database, &things, step);
            }
            battle.borrow_mut().world.time += number(length);
            host.update();
        }
        let world = &battle.borrow().world;
        tally.number(index, "units", things.len() as f64, number(&case["made"]));
        tally.number(index, "draws", world.random.draws() as f64, number(&case["draws"]));
        let messages = host.messages();
        let expected = list(&case["messages"]);
        tally.number(index, "message files", messages.len() as f64, expected.len() as f64);
        for ((_, written), wanted) in messages.iter().zip(expected) {
            let wanted = list(&wanted[1]);
            tally.number(index, "messages", written.len() as f64, wanted.len() as f64);
            for (line, (got, want)) in written.iter().zip(wanted).enumerate() {
                tally.text(index, &format!("message {line}"), &String::from_utf8_lossy(got), text(want));
            }
        }
        let errors = host.errors();
        let expected = list(&case["errors"]);
        tally.number(index, "errors", errors.len() as f64, expected.len() as f64);
        for ((_, error), wanted) in errors.iter().zip(expected) {
            tally.text(index, "error", &String::from_utf8_lossy(error), text(&wanted[1]));
        }
    }
}
