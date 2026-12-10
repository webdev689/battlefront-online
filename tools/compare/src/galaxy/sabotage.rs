//! Sabotage (`reference/galaxy/sabotage.mjs`): prices, options, checks, structures sabotaged, sabotage activated and
//! a story's rewards, on a random galaxy.

use galaxy::{GalacticUnit, Galaxy, Planet, Player, Production, ProductionItem, UnitPlace, type_abilities};
use game::Random;
use serde_json::{Value, json};
use xml::{Database, Node};

use super::{database, encoded, name, optional, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let unit = |held: &Value| GalacticUnit {
        kind: kind(text(&held["type"])),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    };
    let item = |held: &Value| ProductionItem {
        kind: kind(text(&held["type"])),
        owner: owned(&held["owner"]),
        cost: number(&held["cost"]),
        ai: flag(&held["ai"]),
        paid: optional(&held["paid"]).unwrap_or(f64::NAN),
        ..ProductionItem::default()
    };
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        let pos = [index as f64, 0.0, 0.0];
        Planet {
            index,
            kind: kind("Moon"),
            pos,
            owner: owned(&planet["owner"]),
            political_owner: owned(&planet["politicalOwner"]),
            background: flag(&planet["background"]),
            station: name(&planet["station"]).map(kind),
            station_owner: owned(&planet["stationOwner"]),
            space_level: number(&planet["spaceLevel"]),
            ground_structures: list(&planet["ground"]).iter().map(unit).collect(),
            orbital_structures: list(&planet["orbital"]).iter().map(unit).collect(),
            production: Production {
                space: list(&planet["space"]).iter().map(item).collect(),
                ground: list(&planet["groundQueue"]).iter().map(item).collect(),
            },
            current_corruption: optional(&planet["corruption"]).map(|value| value as i32),
            income_halt_until: number(&planet["halt"]),
            sabotage_count: number(&planet["count"]),
            ..Planet::default()
        }
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tutorial: flag(&player["tutorial"]),
        ..Player::default()
    });
    let seed = u32::try_from(whole(&held["seed"])).expect("a seed");
    Galaxy {
        planets: planets.collect(),
        players: players.collect(),
        time: number(&held["time"]),
        random: Random::seeded(seed),
        ..Galaxy::default()
    }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn place_value(place: UnitPlace) -> Value {
    match place {
        UnitPlace::GroundStructure { unit, .. } => json!(["ground", unit]),
        UnitPlace::OrbitalStructure { unit, .. } => json!(["orbital", unit]),
        _ => Value::Null,
    }
}

fn place(planet: usize, held: &Value) -> UnitPlace {
    let unit = whole(&held[1]);
    if text(&held[0]) == "ground" {
        UnitPlace::GroundStructure { planet, unit }
    } else {
        UnitPlace::OrbitalStructure { planet, unit }
    }
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let units = |units: &[GalacticUnit]| {
        units.iter().map(|unit| json!([type_name(database, Some(unit.kind)), unit.dead])).collect::<Vec<_>>()
    };
    let items =
        |items: &[ProductionItem]| items.iter().map(|item| type_name(database, Some(item.kind))).collect::<Vec<_>>();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|at| {
            let killed: Vec<Value> =
                at.killed_heroes.iter().map(|entry| json!([entry.kind, encoded(entry.due)])).collect();
            json!([
                type_name(database, at.station),
                at.station_owner,
                encoded(at.space_level),
                units(&at.ground_structures),
                units(&at.orbital_structures),
                items(&at.production.space),
                items(&at.production.ground),
                encoded(at.income_halt_until),
                at.sabotage_count,
                killed
            ])
        })
        .collect();
    let credits: Vec<Value> = galaxy.players.iter().map(|player| encoded(player.credits)).collect();
    json!({ "planets": planets, "credits": credits, "random": galaxy.random.state() })
}

fn ability(database: &Database) -> &Node {
    type_abilities(database, database.object_type("Saboteur").expect("a saboteur").place())[0]
}

mod steps;

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            let op = text(&step["op"]);
            let (answer, offered) = steps::step(&mut galaxy, &database, step);
            same(tally, index, op, &answer, &step["answer"]);
            if op == "activate" {
                same(tally, index, "offered", &offered, &step["offered"]);
            }
            if !step["after"].is_null() {
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &step["after"]);
            }
        }
    }
}
