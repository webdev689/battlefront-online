//! Each faction's history (`reference/galaxy/history.mjs`): time passing and the history brought up to date, frames
//! sampled, and credits, technology and owners changed between, on a random galaxy.

use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, Player, sample_history, update_history};
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn units(database: &Database, held: &Value) -> Vec<GalacticUnit> {
    let unit = |held: &Value| GalacticUnit {
        kind: kind(database, text(&held["type"])),
        carries: name(&held["carries"]).map(|carried| kind(database, carried)),
        owner: owned(&held["owner"]),
        ..GalacticUnit::default()
    };
    list(held).iter().map(unit).collect()
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        Planet {
            index,
            kind: kind(database, &format!("P{index}")),
            owner: owned(&planet["owner"]),
            background: flag(&planet["background"]),
            station: flag(&planet["station"]).then(|| kind(database, "Station")),
            station_owner: owned(&planet["stationOwner"]),
            ground_structures: units(database, &planet["ground"]),
            orbital_structures: units(database, &planet["orbital"]),
            garrison: units(database, &planet["garrison"]),
            ..Planet::default()
        }
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        planet: whole(&fleet["planet"]) as i64,
        owner: owned(&fleet["owner"]),
        units: units(database, &fleet["units"]),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tech: number(&player["tech"]),
        ..Player::default()
    });
    Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        time: number(&held["time"]),
        ..Galaxy::default()
    }
}

fn dump(galaxy: &Galaxy) -> Value {
    let history: Vec<Value> = galaxy
        .history
        .iter()
        .map(|(faction, rows)| {
            let rows: Vec<Value> = rows
                .iter()
                .map(|row| {
                    json!([row.frame, encoded(row.economy), row.planets, encoded(row.tech), encoded(row.military)])
                })
                .collect();
            json!([faction, rows])
        })
        .collect();
    json!({ "history": history, "frame": galaxy.history_frame })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            match text(&step["op"]) {
                "player" => {
                    let player = &mut galaxy.players[whole(&step["player"])];
                    player.credits = number(&step["credits"]);
                    player.tech = number(&step["tech"]);
                }
                "owner" => galaxy.planets[whole(&step["p"])].owner = owned(&step["owner"]),
                "sample" => {
                    sample_history(&mut galaxy, &database, number(&step["frame"]));
                    same(tally, index, "sample", &dump(&galaxy), &step["after"]);
                }
                _ => {
                    galaxy.time += number(&step["dt"]);
                    update_history(&mut galaxy, &database);
                    same(tally, index, "update", &dump(&galaxy), &step["after"]);
                }
            }
        }
    }
}
