//! The room units have on the ground (`reference/land/rooms.mjs`): each case's world made on its terrain, some cells
//! closed, with its movement classes; the needs found for classes and the masks the world kept, then for each need its
//! mask, rooms, open places and nearest open cells compared.

use std::collections::BTreeSet;

use land::{LandSetup, LandWorld};
use maps::Terrain;
use serde_json::{Value, json};
use xml::{Database, LandTables};

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

fn world(database: &Database, case: &Value) -> LandWorld {
    let size = whole(&case["size"]);
    let terrain = Terrain {
        size,
        width: 0,
        depth: 0,
        shade: vec![0; size * size],
        heights: vec![0.0; size * size],
        layer_index: vec![0; size * size],
        layers: vec![layer("grass.dds")],
        water: None,
        clouds: None,
        passability: Some(list(&case["passability"]).iter().map(|kind| number(kind) as u32).collect()),
    };
    let setup = LandSetup::default();
    let mut world = LandWorld::new(database, &terrain, &setup);
    for cell in list(&case["closed"]) {
        world.ground.open[whole(cell)] = 0;
    }
    if !case["moves"].is_null() {
        let moves = list(&case["moves"]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]) as u32));
        world.tables = Some(LandTables { moves: moves.collect(), ..LandTables::default() });
    }
    world
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    let database = database(&json!({
        "Data/XML/GameObjectFiles.xml": "<Files></Files>",
        "Data/XML/GameConstants.xml": "<GameConstants></GameConstants>",
        "Data/XML/Factions.xml": "<Factions><Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/></Factions>",
    }));
    for (index, case) in cases.iter().enumerate() {
        let mut world = world(&database, case);
        for ask in list(&case["asks"]) {
            let need = world.need_of(text(&ask["moveClass"]), whole(&ask["room"]) as u32);
            tally.number(index, "need", f64::from(need), number(&ask["need"]));
        }
        let masks: Vec<f64> = world.ground.masks.iter().map(|&mask| f64::from(mask)).collect();
        let reference = numbers(&case["masks"]);
        tally.number(index, "masks length", masks.len() as f64, reference.len() as f64);
        for (port, reference) in masks.iter().zip(&reference) {
            tally.number(index, "mask kept", *port, *reference);
        }
        for check in list(&case["checks"]) {
            let need = whole(&check["need"]) as u32;
            let mask = world.mask_of(need).map_or(f64::NAN, f64::from);
            tally.number(index, "mask", mask, number(&check["mask"]));
            let rooms = world.rooms(need);
            let reference = numbers(&check["rooms"]);
            tally.number(index, "rooms length", rooms.len() as f64, reference.len() as f64);
            for (port, reference) in rooms.iter().zip(&reference) {
                tally.number(index, "room", f64::from(*port), *reference);
            }
            for asked in list(&check["places"]) {
                let open = world.is_open(number(&asked["x"]), number(&asked["y"]), need);
                tally.number(index, "open", f64::from(u8::from(open)), f64::from(u8::from(flag(&asked["open"]))));
            }
            for asked in list(&check["nearest"]) {
                let taken: Option<BTreeSet<i64>> = (!asked["taken"].is_null())
                    .then(|| list(&asked["taken"]).iter().map(|cell| whole(cell) as i64).collect());
                let found = world.nearest_open(number(&asked["x"]), number(&asked["y"]), need, taken.as_ref());
                let reference = (!asked["found"].is_null()).then(|| numbers(&asked["found"]));
                tally.number(
                    index,
                    "found",
                    f64::from(u8::from(found.is_some())),
                    f64::from(u8::from(reference.is_some())),
                );
                if let (Some(found), Some(reference)) = (found, reference) {
                    tally.number(index, "found x", found[0], reference[0]);
                    tally.number(index, "found y", found[1], reference[1]);
                }
            }
        }
    }
}
