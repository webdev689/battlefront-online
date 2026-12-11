//! What each team and the local player see (`reference/land/sight.mjs`): each case's database, world and units made,
//! then each step taken in turn, and every side's sight of every unit, each unit's sightings and spots, the view's
//! units, eyes and fog cells, and places asked whether in the fog, compared.

use land::{LandSetup, LandWorld, Ping, Reveal, View};
use maps::{Ground, Terrain};
use serde_json::Value;
use xml::Database;

use crate::cases::{Tally, flag, list, number, numbers, pair, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

fn terrain(case: &Value) -> Terrain {
    let size = whole(&case["size"]);
    Terrain {
        size,
        width: 0,
        depth: 0,
        shade: vec![0; size * size],
        heights: numbers(&case["heights"]).iter().map(|&height| height as f32).collect(),
        layer_index: vec![0; size * size],
        layers: vec![layer("grass.dds")],
        water: None,
        clouds: None,
        passability: None,
    }
}

fn world(database: &Database, terrain: &Terrain, case: &Value) -> LandWorld {
    let area = &case["area"];
    let setup = LandSetup {
        factions: list(&case["factions"]).iter().map(|faction| text(faction).to_owned()).collect(),
        teams: (!case["teams"].is_null()).then(|| numbers(&case["teams"]).iter().map(|&team| team as i32).collect()),
        play_min: (!area.is_null()).then(|| pair(&area["playMin"])),
        play_max: (!area.is_null()).then(|| pair(&area["playMax"])),
        ..LandSetup::default()
    };
    let mut world = LandWorld::new(database, terrain, &setup);
    world.fog_on = flag(&case["fog"]);
    for given in list(&case["units"]) {
        let place = database.object_type(text(&given["type"])).expect("a type of the case").place();
        let id = world.add_unit(place, number(&given["side"]) as i32);
        let unit = world.unit_mut(id).expect("the unit just made");
        (unit.x, unit.y, unit.z, unit.aim_z) =
            (number(&given["x"]), number(&given["y"]), number(&given["z"]), number(&given["aimZ"]));
        (unit.dead, unit.flies, unit.structure, unit.cloaked) =
            (flag(&given["dead"]), flag(&given["flies"]), flag(&given["structure"]), flag(&given["cloaked"]));
        unit.hit_radius = number(&given["hitRadius"]);
        if !given["box"].is_null() {
            let corner = |at: usize| -> [f64; 3] { numbers(&given["box"][at]).try_into().expect("three numbers") };
            (unit.model_box, unit.scale) = (Some([corner(0), corner(1)]), number(&given["scale"]));
        }
    }
    for point in list(&case["points"]) {
        let place = database.object_type(text(&point["type"])).expect("a type of the case").place();
        let at = numbers(&point["pos"]).try_into().expect("a place");
        world.add_point(database, place, at, number(&point["side"]) as i32);
    }
    world.pings = list(&case["pings"])
        .iter()
        .map(|ping| Ping {
            x: number(&ping["x"]),
            y: number(&ping["y"]),
            radius: number(&ping["r"]),
            side: number(&ping["side"]) as i32,
            until: number(&ping["until"]),
        })
        .collect();
    world.reveals = list(&case["reveals"])
        .iter()
        .map(|reveal| Reveal {
            team: number(&reveal["team"]) as i32,
            x: number(&reveal["x"]),
            y: number(&reveal["y"]),
            radius: number(&reveal["r"]),
            until: number(&reveal["until"]),
            lapsed: flag(&reveal["lapsed"]),
        })
        .collect();
    world.reveal_until = numbers(&case["revealUntil"]);
    world
}

fn compare_numbers(tally: &mut Tally, index: usize, what: &str, port: &[f64], reference: &[f64]) {
    tally.number(index, &format!("{what} length"), port.len() as f64, reference.len() as f64);
    for (port, reference) in port.iter().zip(reference) {
        tally.number(index, what, *port, *reference);
    }
}

fn compare_view(tally: &mut Tally, index: usize, world: &LandWorld, database: &Database, view: &View, step: &Value) {
    let truth = |value: bool| f64::from(u8::from(value));
    let seen: Vec<f64> =
        world.units.iter().map(|unit| truth(view.seen.get(&unit.id).copied().unwrap_or(false))).collect();
    let reference: Vec<f64> = list(&step["seen"]).iter().map(|seen| truth(flag(seen))).collect();
    compare_numbers(tally, index, "seen", &seen, &reference);
    tally.number(index, "eyes", truth(view.eyes.is_some()), truth(!step["eyes"].is_null()));
    if let Some(eyes) = &view.eyes
        && !step["eyes"].is_null()
    {
        let port: Vec<f64> = eyes.iter().flatten().copied().collect();
        let reference: Vec<f64> = list(&step["eyes"]).iter().flat_map(numbers).collect();
        compare_numbers(tally, index, "eye", &port, &reference);
    }
    let Some(cells) = &view.cells else {
        tally.number(index, "cells", 0.0, 1.0);
        return;
    };
    let origin = [cells.column, cells.row, cells.columns, cells.rows];
    compare_numbers(tally, index, "cells' origin", &origin, &numbers(&step["cells"]["origin"]));
    tally.number(index, "all seen", truth(cells.all), truth(flag(&step["cells"]["all"])));
    let reference: Vec<f64> = list(&step["cells"]["runs"])
        .iter()
        .flat_map(|run| std::iter::repeat_n(number(&run[0]), whole(&run[1])))
        .collect();
    compare_numbers(tally, index, "cell seen at", &cells.seen_at, &reference);
    for (asked, fogged) in list(&step["asked"]).iter().zip(list(&step["fogged"])) {
        let [x, y] = pair(asked);
        tally.number(index, "fogged", truth(world.view_fogged(database, view, x, y)), truth(flag(fogged)));
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    let raised = Ground::default();
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["files"]);
        let terrain = terrain(case);
        let mut world = world(&database, &terrain, case);
        let mut view = View::new(number(&case["viewer"]) as i32);
        for step in list(&case["steps"]) {
            world.time += number(&step["dt"]);
            for moved in list(&step["moves"]) {
                let unit = &mut world.units[whole(&moved[0])];
                (unit.x, unit.y) = (number(&moved[1]), number(&moved[2]));
            }
            for fired in list(&step["fires"]) {
                let (shooter, target) = (world.units[whole(&fired[0])].id, world.units[whole(&fired[1])].id);
                world.fired_on(&database, shooter, target);
            }
            world.team_sight(&database, &terrain, &raised);
            for (at, sights) in list(&step["sightOf"]).iter().enumerate() {
                let side = at as i32 - 1;
                for (unit, sight) in world.units.iter().zip(list(sights)) {
                    let port = world.sight_of(&database, side, unit);
                    tally.number(index, "sight of", f64::from(u8::from(port)), f64::from(u8::from(flag(sight))));
                }
            }
            if flag(&step["view"]) {
                world.update_sight(&database, &terrain, &raised, &mut view);
                compare_view(tally, index, &world, &database, &view, step);
            }
            let units = list(&step["units"]);
            tally.number(index, "units", world.units.len() as f64, units.len() as f64);
            for (unit, reference) in world.units.iter().zip(units) {
                let vis: Vec<f64> =
                    unit.vis.iter().flat_map(|(&team, glimpse)| [f64::from(team), glimpse.at, glimpse.cell]).collect();
                let reference_vis: Vec<f64> = list(&reference["vis"]).iter().flat_map(numbers).collect();
                compare_numbers(tally, index, "sighting", &vis, &reference_vis);
                let spotted: Vec<f64> = unit
                    .spotted
                    .iter()
                    .flat_map(|spot| [f64::from(spot.side), spot.cell_x, spot.cell_y, spot.cells, spot.until])
                    .collect();
                let reference_spotted: Vec<f64> = list(&reference["spotted"]).iter().flat_map(numbers).collect();
                compare_numbers(tally, index, "spot", &spotted, &reference_spotted);
            }
            tally.number(index, "sight at", world.sight_at, number(&step["sightAt"]));
            tally.number(index, "reveals", world.reveals.len() as f64, number(&step["reveals"]));
        }
    }
}
