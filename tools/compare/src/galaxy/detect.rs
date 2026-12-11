//! Detecting stealthed heroes (`reference/galaxy/detect.mjs`): time passing and detection stepped, and how likely the
//! units hostile to a viewer are to see through stealth, on a random galaxy.

use galaxy::{Fleet, GalacticUnit, Galaxy, Leg, Planet, anti_stealth, step_detection};
use game::Random;
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: kind(database, text(&held["type"])),
        carries: name(&held["carries"]).map(|carried| kind(database, carried)),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        stealth: held["stealth"].as_bool(),
        ..GalacticUnit::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let units = |value: &Value| list(value).iter().map(|each| unit(database, each)).collect::<Vec<_>>();
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        let siphon = planet["siphon"].as_str();
        Planet {
            index,
            kind: kind(database, "Moon"),
            pos: [index as f64 * 10.0, 0.0, 0.0],
            owner: owned(&planet["owner"]),
            political_owner: owned(&planet["politicalOwner"]),
            background: flag(&planet["background"]),
            destroyed: flag(&planet["destroyed"]),
            credit_siphon_owner: siphon.map(str::to_owned),
            credit_siphon_pct: Some(number(&planet["siphonPct"])),
            credit_siphon_end: 5.0,
            credit_siphon_amount: 7.0,
            credit_siphon_type: (!planet["siphon"].is_null()).then(|| "Pirates".to_owned()),
            garrison: units(&planet["garrison"]),
            ..Planet::default()
        }
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let planet = whole(&fleet["planet"]);
        Fleet {
            planet: planet as i64,
            owner: owned(&fleet["owner"]),
            leg: flag(&fleet["leg"]).then(|| Leg { a: planet, ..Leg::default() }),
            units: units(&fleet["units"]),
            ..Fleet::default()
        }
    });
    Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        time: number(&held["time"]),
        random: Random::seeded(whole(&held["seed"]) as u32),
        ..Galaxy::default()
    }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn unit_dump(database: &Database, unit: &GalacticUnit) -> Value {
    let marks: Vec<Value> = unit.detect_next.iter().map(|(name, at)| json!([name, encoded(*at)])).collect();
    json!([type_name(database, Some(unit.kind)), type_name(database, unit.carries), unit.dead, marks])
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let units = |units: &[GalacticUnit]| units.iter().map(|unit| unit_dump(database, unit)).collect::<Vec<_>>();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            let killed: Vec<Value> = planet
                .killed_heroes
                .iter()
                .map(|entry| json!([entry.kind, entry.owner, entry.killer, encoded(entry.start), encoded(entry.due)]))
                .collect();
            json!([
                units(&planet.garrison),
                planet.credit_siphon_owner,
                planet.credit_siphon_pct.map_or(json!("NaN"), encoded),
                planet.credit_siphon_found,
                encoded(planet.credit_siphon_end),
                encoded(planet.credit_siphon_amount),
                planet.credit_siphon_type,
                killed
            ])
        })
        .collect();
    let fleets: Vec<Value> =
        galaxy.fleets.iter().map(|fleet| json!([fleet.planet, fleet.owner, units(&fleet.units)])).collect();
    json!({
        "planets": planets,
        "fleets": fleets,
        "next": galaxy.hero_respawn_next.map_or(Value::Null, encoded),
        "random": galaxy.random.state()
    })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            if text(&step["op"]) == "step" {
                galaxy.time += number(&step["dt"]);
                let despawned = step_detection(&mut galaxy, &database);
                let calls: Vec<Value> = despawned
                    .iter()
                    .map(|unit| {
                        json!(["despawn", type_name(&database, Some(unit.kind)), type_name(&database, unit.carries)])
                    })
                    .collect();
                same(tally, index, "step calls", &json!(calls), &step["calls"]);
                same(tally, index, "step after", &dump(&database, &galaxy), &step["after"]);
            } else {
                let hostile = |owner: Option<&str>, viewer: &str| {
                    owner.unwrap_or_default().to_uppercase() != viewer.to_uppercase()
                };
                let chance = anti_stealth(&galaxy, &database, (whole(&step["p"]), text(&step["viewer"])), &hostile);
                same(tally, index, "anti", &encoded(chance), &step["answer"]);
            }
        }
    }
}
