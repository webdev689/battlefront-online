//! Routes over the ground (`reference/land/routes.mjs`): each case's world and units made, then each step taken in
//! turn and what it answered, every unit's place and way, and the units waiting, compared.

use land::{LandSetup, LandWorld};
use maps::Terrain;
use paths::LandPoint;
use serde_json::{Value, json};
use xml::{Database, LandTables};

use crate::cases::{Tally, flag, list, number, numbers, whole};
use crate::galaxy::{database, text};
use crate::land::world::layer;

const UNITS: &str = r#"<Units>
<GroundInfantry Name="Small"/>
<GroundInfantry Name="Wide"><Custom_Hard_XExtent>30</Custom_Hard_XExtent><Custom_Hard_YExtent>12</Custom_Hard_YExtent></GroundInfantry>
<GroundInfantry Name="Scaled"><Custom_Hard_XExtent>8</Custom_Hard_XExtent><Scale_Factor>3</Scale_Factor></GroundInfantry>
</Units>"#;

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
    let mut world = LandWorld::new(database, &terrain, &LandSetup::default());
    for cell in list(&case["closed"]) {
        world.ground.open[whole(cell)] = 0;
    }
    if !case["moves"].is_null() {
        let moves = list(&case["moves"]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]) as u32));
        world.tables = Some(LandTables { moves: moves.collect(), ..LandTables::default() });
    }
    world.need_of("Hover", 1);
    world.need_of("Hover", 2);
    for given in list(&case["units"]) {
        let place = database.object_type(text(&given["type"])).expect("a type of the case").place();
        let id = world.add_unit(place, 0);
        let unit = world.unit_mut(id).expect("the unit just made");
        (unit.x, unit.y, unit.need) = (number(&given["x"]), number(&given["y"]), whole(&given["need"]) as u32);
        (unit.foot, unit.body, unit.flies, unit.dead) =
            (flag(&given["foot"]), number(&given["body"]), flag(&given["flies"]), flag(&given["dead"]));
        unit.hit_radius = number(&given["hitRadius"]);
        unit.path = way(&given["path"]).unwrap_or_default();
    }
    world
}

fn way(value: &Value) -> Option<Vec<LandPoint>> {
    (!value.is_null()).then(|| {
        list(value)
            .iter()
            .map(|point| {
                let [x, y] = numbers(point).try_into().expect("two numbers");
                LandPoint { x, y }
            })
            .collect()
    })
}

fn compare_way(tally: &mut Tally, index: usize, what: &str, port: Option<&[LandPoint]>, reference: &Value) {
    let reference = way(reference);
    tally.number(
        index,
        &format!("{what} found"),
        f64::from(u8::from(port.is_some())),
        f64::from(u8::from(reference.is_some())),
    );
    if let (Some(port), Some(reference)) = (port, reference) {
        tally.number(index, &format!("{what} length"), port.len() as f64, reference.len() as f64);
        for (port, reference) in port.iter().zip(&reference) {
            tally.number(index, &format!("{what} x"), port.x, reference.x);
            tally.number(index, &format!("{what} y"), port.y, reference.y);
        }
    }
}

fn pair(value: &Value) -> [f64; 2] {
    numbers(value).try_into().expect("two numbers")
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    let database = database(&json!({
        "Data/XML/GameObjectFiles.xml": "<Files><File>Units.xml</File></Files>",
        "Data/XML/GameConstants.xml": "<GameConstants></GameConstants>",
        "Data/XML/Factions.xml": "<Factions><Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/></Factions>",
        "Data/XML/Units.xml": UNITS,
    }));
    for (index, case) in cases.iter().enumerate() {
        let mut world = world(&database, case);
        for step in list(&case["steps"]) {
            let (need, from, to) = (whole(&step["need"]) as u32, pair(&step["from"]), pair(&step["to"]));
            match text(&step["kind"]) {
                "route" => {
                    let found = world.route(from, to, need, number(&step["clearance"]));
                    compare_way(tally, index, "route", found.as_deref(), &step["way"]);
                }
                "reaches" => {
                    let port = world.reaches(from, to, need);
                    tally.number(
                        index,
                        "reaches",
                        f64::from(u8::from(port)),
                        f64::from(u8::from(flag(&step["reaches"]))),
                    );
                }
                "goal" => {
                    let goal = world.move_goal(from, to, need).map(|goal| vec![LandPoint { x: goal[0], y: goal[1] }]);
                    let reference = if step["goal"].is_null() { Value::Null } else { json!([step["goal"]]) };
                    compare_way(tally, index, "goal", goal.as_deref(), &reference);
                }
                "zone" => {
                    let port = world.same_zone(from, to, need);
                    tally.number(
                        index,
                        "same zone",
                        f64::from(u8::from(port)),
                        f64::from(u8::from(flag(&step["same"]))),
                    );
                }
                "start" => {
                    let start = world.move_start(from, to, need, number(&step["radius"]));
                    let reference = pair(&step["start"]);
                    tally.number(index, "start x", start[0], reference[0]);
                    tally.number(index, "start y", start[1], reference[1]);
                }
                "change" => {
                    let cells: Vec<usize> = list(&step["cells"]).iter().map(whole).collect();
                    world.ground.occupy(1, &cells, number(&step["bits"]) as u16);
                    if !cells.is_empty() {
                        world.ground.changed();
                    }
                    world.reroute(&database, Some(&cells));
                }
                "whole" => world.reroute(&database, None),
                _ => world.repath_some(),
            }
            let units = list(&step["units"]);
            tally.number(index, "units", world.units.len() as f64, units.len() as f64);
            for (unit, reference) in world.units.iter().zip(units) {
                tally.number(index, "unit x", unit.x, number(&reference[0]));
                tally.number(index, "unit y", unit.y, number(&reference[1]));
                compare_way(tally, index, "path", Some(&unit.path), &reference[2]);
            }
            let waiting: Vec<f64> = world.to_repath.iter().map(|&id| f64::from(id)).collect();
            let reference = numbers(&step["waiting"]);
            tally.number(index, "waiting length", waiting.len() as f64, reference.len() as f64);
            for (port, reference) in waiting.iter().zip(&reference) {
                tally.number(index, "waiting", *port, *reference);
            }
        }
    }
}
