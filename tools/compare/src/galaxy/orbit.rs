//! Who a viewer sees in orbit (`reference/galaxy/orbit.mjs`): whether a fleet is stealthed, who holds an orbit, and
//! whether a viewer may see the fleets there, on a random galaxy.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Intel, Planet, Player, Visibility, fleet_stealthed, fleets_visible_at,
    orbit_controller, set_ability_override, set_relation,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, name, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        Planet {
            index,
            kind: kind(database, &format!("P{index}")),
            owner: owned(&planet["owner"]),
            station: flag(&planet["station"]).then(|| kind(database, "Star")),
            station_owner: owned(&planet["stationOwner"]),
            space_level: if planet["spaceLevel"].is_null() { 0.0 } else { number(&planet["spaceLevel"]) },
            ..Planet::default()
        }
    });
    let unit = |held: &Value| GalacticUnit {
        kind: kind(database, text(&held["type"])),
        carries: name(&held["carries"]).map(|carried| kind(database, carried)),
        dead: flag(&held["dead"]),
        stealth: held["stealth"].as_bool(),
        ..GalacticUnit::default()
    };
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        planet: whole(&fleet["planet"]) as i64,
        owner: owned(&fleet["owner"]),
        units: list(&fleet["units"]).iter().map(unit).collect(),
        ..Fleet::default()
    });
    let visibility = flag(&held["visibility"]).then(|| Visibility {
        planets: list(&held["planets"])
            .iter()
            .map(|planet| {
                planet["overlay"].as_bool().map(|overlay| Intel { fleet_overlay: overlay, ..Intel::default() })
            })
            .collect(),
        ..Visibility::default()
    });
    let mut galaxy = Galaxy { planets: planets.collect(), fleets: fleets.collect(), visibility, ..Galaxy::default() };
    galaxy.players = ["Empire", "Rebel", "Hutts", "Pirates"]
        .into_iter()
        .map(|faction| Player { faction: faction.to_owned(), ..Player::default() })
        .collect();
    for set in list(&held["switches"]) {
        set_ability_override(&mut galaxy, Some(whole(&set["player"])), "Cloak", "Hide", flag(&set["disabled"]));
    }
    for set in list(&held["diplomacy"]) {
        set_relation(&mut galaxy, Some(text(&set[0])), Some(text(&set[1])), whole(&set[2]) as i32);
    }
    galaxy
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let galaxy = galaxy(&database, &case["galaxy"]);
        for question in list(&case["questions"]) {
            let fleets: Vec<usize> =
                question["fleets"].as_array().map(|fleets| fleets.iter().map(whole).collect()).unwrap_or_default();
            let op = text(&question["op"]);
            let answer = match op {
                "stealthed" => json!(fleet_stealthed(&galaxy, &database, &galaxy.fleets[whole(&question["fleet"])])),
                "controller" => json!(orbit_controller(&galaxy, &database, whole(&question["p"]), &fleets)),
                _ => {
                    let at = (whole(&question["p"]), text(&question["viewer"]));
                    json!(fleets_visible_at(&galaxy, &database, at, &fleets))
                }
            };
            same(tally, index, op, &answer, &question["answer"]);
        }
    }
}
