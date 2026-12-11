//! The ground as it changes (`reference/land/grid.mjs`): each case's world made on its ground, then each change made
//! in turn and what the ground gives after it compared: kinds, rooms, openness, clear lines, open places and the
//! nearest open cells.

use std::collections::BTreeMap;

use land::{Dome, LandSetup, LandWorld};
use maps::Terrain;
use serde_json::{Value, json};
use xml::LandTables;

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

fn world(case: &Value) -> LandWorld {
    let database = database(&json!({
        "Data/XML/GameObjectFiles.xml": "<Files></Files>",
        "Data/XML/GameConstants.xml": "<GameConstants></GameConstants>",
        "Data/XML/Factions.xml": "<Factions><Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/></Factions>",
    }));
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
    let mut world = LandWorld::new(&database, &terrain, &LandSetup::default());
    if !case["moves"].is_null() {
        let moves = list(&case["moves"]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]) as u32));
        world.tables = Some(LandTables { moves: moves.collect(), ..LandTables::default() });
    }
    world
}

fn compare_cells(tally: &mut Tally, index: usize, what: &str, port: &[f64], reference: &Value) {
    let reference = numbers(reference);
    tally.number(index, &format!("{what} length"), port.len() as f64, reference.len() as f64);
    for (port, reference) in port.iter().zip(&reference) {
        tally.number(index, what, *port, *reference);
    }
}

fn change(world: &mut LandWorld, shields: &mut BTreeMap<u32, Dome>, given: &Value) {
    let cells: Vec<usize> = given["cells"].as_array().map_or_else(Vec::new, |cells| cells.iter().map(whole).collect());
    match text(&given["kind"]) {
        "occupy" => {
            world.ground.occupy(whole(&given["owner"]) as u32, &cells, number(&given["bits"]) as u16);
            if !cells.is_empty() {
                world.ground.changed();
            }
        }
        "vacate" => world.ground.vacate(whole(&given["owner"]) as u32, &cells),
        "shield" => {
            let id = whole(&given["shield"]) as u32;
            let dome = shields.entry(id).or_insert_with(|| Dome { radius: number(&given["r"]), cover: None });
            let centre = [number(&given["x"]), number(&given["y"])];
            world.shield_cover(dome, id, centre, text(&given["pass"]), flag(&given["on"]));
        }
        opening => {
            let open = u8::from(opening == "open");
            for &cell in &cells {
                world.ground.open[cell] = open;
            }
            if opening == "open" || !cells.is_empty() {
                world.ground.changed();
            }
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let mut world = world(case);
        world.need_of("Hover", 1);
        world.need_of("Hover", 2);
        let mut shields = BTreeMap::new();
        for given in list(&case["changes"]) {
            change(&mut world, &mut shields, given);
            let need = whole(&given["need"]) as u32;
            let floats = |values: &[u8]| values.iter().map(|&value| f64::from(value)).collect::<Vec<_>>();
            let kinds: Vec<f64> = world.ground.kind.iter().map(|&kind| f64::from(kind)).collect();
            compare_cells(tally, index, "kinds", &kinds, &given["kinds"]);
            compare_cells(tally, index, "rooms", &floats(&world.rooms(need)), &given["rooms"]);
            let openness = world.openness(need, whole(&given["wide"]) as u8);
            compare_cells(tally, index, "openness", &floats(&openness), &given["openness"]);
            for line in list(&given["lines"]) {
                let ends = numbers(&line["line"]);
                let clear = world.clear([ends[0], ends[1]], [ends[2], ends[3]], need);
                tally.number(index, "clear", f64::from(u8::from(clear)), f64::from(u8::from(flag(&line["clear"]))));
            }
            for asked in list(&given["places"]) {
                let (x, y) = (number(&asked["x"]), number(&asked["y"]));
                let open = world.is_open(x, y, need);
                tally.number(index, "open", f64::from(u8::from(open)), f64::from(u8::from(flag(&asked["open"]))));
                let found = world.nearest_open(x, y, need, None);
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
