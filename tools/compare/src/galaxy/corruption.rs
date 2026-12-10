//! Corruption (`reference/galaxy/corruption.mjs`): choices, checks, requirements, the AI's picks, corruption activated
//! and executed, the step, corruption set at once, missions' results, removal and siphons, on a random galaxy.

use galaxy::{CorruptionWork, Fleet, GalacticUnit, Galaxy, Leg, Link, Planet, Player, UnitPlace};
use game::Random;
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, optional, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

mod steps;

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: database.object_type(text(&held["type"])).expect("a type").place(),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let units = |value: &Value| list(value).iter().map(|each| unit(database, each)).collect::<Vec<_>>();
    let planets: Vec<Planet> = list(&held["planets"])
        .iter()
        .map(|planet| {
            let index = whole(&planet["index"]);
            let work = name(&planet["work"]);
            let siphon = owned(&planet["siphon"]);
            let station = flag(&planet["station"]);
            #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
            let pos = [index as f64 * 20.0, 0.0, 0.0];
            Planet {
                index,
                kind: kind(text(&planet["type"])),
                pos,
                owner: owned(&planet["owner"]),
                political_owner: owned(&planet["politicalOwner"]),
                background: flag(&planet["background"]),
                destroyed: flag(&planet["destroyed"]),
                current_corruption: optional(&planet["corruption"]).map(|value| value as i32),
                corruption_work: work
                    .map(|work| if work == "corrupt" { CorruptionWork::Corrupt } else { CorruptionWork::Remove }),
                corruption_pending: work.map(|_| number(&planet["pending"]) as i32),
                corruption_end: if work.is_some() { number(&planet["end"]) } else { 0.0 },
                corruption_restricted: flag(&planet["restricted"]),
                credit_siphon_pct: siphon.as_ref().map(|_| 0.2),
                credit_siphon_owner: siphon,
                station: station.then(|| kind("Base")),
                space_level: if station { 1.0 } else { 0.0 },
                garrison: units(&planet["garrison"]),
                ground_structures: units(&planet["ground"]),
                ..Planet::default()
            }
        })
        .collect();
    let count = planets.len();
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let at = whole(&fleet["planet"]);
        let leg = flag(&fleet["leg"]).then(|| Leg {
            a: at,
            b: (at + 1) % count,
            to: [1.0, 0.0, 0.0],
            dir: [1.0, 0.0, 0.0],
            speed: 1.0,
            t: Some(0.0),
            ..Leg::default()
        });
        Fleet {
            owner: owned(&fleet["owner"]),
            planet: if leg.is_some() { -1 } else { i64::try_from(at).expect("a planet") },
            leg,
            dest: -1,
            units: units(&fleet["units"]),
            ..Fleet::default()
        }
    });
    let links = list(&held["links"]).iter().map(|links| {
        list(links)
            .iter()
            .map(|link| Link { to: whole(&link["to"]), route: None, cost: number(&link["cost"]) })
            .collect()
    });
    let players = list(&held["players"]).iter().map(|player| {
        let mut missions = [0.0; 8];
        for (at, done) in list(&player["missions"]).iter().enumerate() {
            missions[at] = number(done);
        }
        Player {
            faction: text(&player["faction"]).to_owned(),
            credits: number(&player["credits"]),
            corruption_missions: missions,
            unlocked_types: list(&player["unlocked"]).iter().map(|name| text(name).to_owned()).collect(),
            ..Player::default()
        }
    });
    let seed = u32::try_from(whole(&held["seed"])).expect("a seed");
    Galaxy {
        planets,
        links: links.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        time: number(&held["time"]),
        random: Random::seeded(seed),
        ..Galaxy::default()
    }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn units_value(database: &Database, units: &[GalacticUnit]) -> Vec<Value> {
    units
        .iter()
        .map(|unit| {
            json!([type_name(database, Some(unit.kind)), type_name(database, unit.carries), unit.owner, unit.dead])
        })
        .collect()
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|at| {
            let work =
                at.corruption_work.map(|work| if work == CorruptionWork::Corrupt { "corrupt" } else { "remove" });
            let killed: Vec<Value> =
                at.killed_heroes.iter().map(|entry| json!([entry.kind, encoded(entry.due)])).collect();
            json!([
                at.owner,
                at.current_corruption,
                work,
                at.corruption_pending,
                encoded(at.corruption_end),
                encoded(at.corruption_last),
                type_name(database, at.station),
                units_value(database, &at.garrison),
                units_value(database, &at.ground_structures),
                killed,
                at.credit_siphon_owner,
                at.credit_siphon_pct.map_or(Value::Null, encoded),
                encoded(at.credit_siphon_end),
                at.credit_siphon_type
            ])
        })
        .collect();
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let leg = fleet.leg.as_ref().map(|leg| json!([leg.a, leg.b]));
            json!([fleet.owner, fleet.planet, leg, fleet.dest, units_value(database, &fleet.units)])
        })
        .collect();
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| json!([encoded(player.credits), player.corruption_missions, player.unlocked_types]))
        .collect();
    json!({ "planets": planets, "fleets": fleets, "players": players, "random": galaxy.random.state() })
}

fn place_value(place: UnitPlace) -> Value {
    match place {
        UnitPlace::Fleet { fleet, unit } => json!(["fleet", fleet, unit]),
        UnitPlace::Garrison { planet, unit } => json!(["garrison", planet, unit]),
        _ => Value::Null,
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        let campaign = xml::CampaignData::default();
        for step in list(&case["steps"]) {
            let op = text(&step["op"]);
            let done = steps::step(&mut galaxy, (&database, &campaign), step);
            same(tally, index, op, &done.answer, &step["answer"]);
            if !step["after"].is_null() {
                same(tally, index, &format!("{op} despawned"), &json!(done.despawned), &step["despawned"]);
                same(tally, index, &format!("{op} mission"), &done.mission, &step["mission"]);
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &step["after"]);
            }
        }
    }
}
