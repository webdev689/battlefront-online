//! The AI's picture of forces (`reference/ai/picture.mjs`): the picture whole, then its sums and the types found at
//! planets, in the reference's order on one galaxy's caches.

use ai::{ForceEntry, GalacticForces, Listed, Side, types_present};
use galaxy::{Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, UnitPlace};
use serde_json::{Value, json};
use xml::Database;

use crate::cases::{Tally, flag, list, number};
use crate::galaxy::{database, encoded, name, owned, same, text};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).map(|kind| kind.place()).expect("a type")
}

fn unit(database: &Database, record: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: kind(database, text(&record["type"])),
        carries: name(&record["carries"]).map(|carried| kind(database, carried)),
        owner: owned(&record["owner"]),
        dead: flag(&record["dead"]),
        ..GalacticUnit::default()
    }
}

fn galaxy(database: &Database, case: &Value) -> Galaxy {
    let units = |records: &Value| list(records).iter().map(|record| unit(database, record)).collect::<Vec<_>>();
    let planets = list(&case["planets"]).iter().enumerate().map(|(index, planet)| Planet {
        index,
        kind: kind(database, text(&planet["type"])),
        owner: owned(&planet["owner"]),
        station: name(&planet["station"]).map(|station| kind(database, station)),
        station_owner: owned(&planet["stationOwner"]),
        garrison: units(&planet["garrison"]),
        ground_structures: units(&planet["groundStructures"]),
        orbital_structures: units(&planet["orbitalStructures"]),
        ..Planet::default()
    });
    let fleets = list(&case["fleets"]).iter().map(|fleet| Fleet {
        planet: number(&fleet["planet"]) as i64,
        leg: flag(&fleet["leg"]).then(Leg::default),
        owner: owned(&fleet["owner"]),
        units: units(&fleet["units"]),
        ..Fleet::default()
    });
    let players = list(&case["players"]).iter().map(|player| {
        let player = list(player);
        Player { faction: text(&player[0]).to_owned(), tech: number(&player[1]), ..Player::default() }
    });
    Galaxy { planets: planets.collect(), fleets: fleets.collect(), players: players.collect(), ..Galaxy::default() }
}

fn place(record: Option<UnitPlace>) -> Value {
    match record {
        None => Value::Null,
        Some(UnitPlace::Fleet { fleet, unit }) => json!(format!("f{fleet}.{unit}")),
        Some(UnitPlace::Garrison { planet, unit }) => json!(format!("g{planet}.{unit}")),
        Some(UnitPlace::GroundStructure { planet, unit }) => json!(format!("s{planet}.{unit}")),
        Some(UnitPlace::OrbitalStructure { planet, unit }) => json!(format!("o{planet}.{unit}")),
    }
}

fn picture(database: &Database, forces: &GalacticForces) -> Value {
    let named = |kind: usize| database.types.at(kind).map(|object| object.name().to_owned());
    let entry = |entry: &ForceEntry| {
        let categories: Vec<&String> = entry.categories.iter().collect();
        json!([named(entry.kind), entry.owner, encoded(entry.power), categories, place(entry.record)])
    };
    let lists = |lists: &[Vec<ForceEntry>]| -> Vec<Vec<Value>> {
        lists.iter().map(|list| list.iter().map(entry).collect()).collect()
    };
    let units: Vec<Value> = forces
        .units
        .iter()
        .map(|unit| json!([place(Some(unit.record)), named(unit.kind), unit.owner, unit.planet, unit.fleet]))
        .collect();
    let objects: Vec<Value> = forces
        .objects
        .iter()
        .map(|object| json!([place(object.record), named(object.kind), object.owner, object.planet]))
        .collect();
    json!({ "space": lists(&forces.space), "ground": lists(&forces.ground), "units": units, "objects": objects })
}

fn categories(value: &Value) -> Option<Vec<&str>> {
    (!value.is_null()).then(|| list(value).iter().map(text).collect())
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let galaxy = galaxy(&database, case);
        let forces = GalacticForces::new(&database, &galaxy);
        same(tally, index, "picture", &picture(&database, &forces), &case["picture"]);
        for step in list(&case["steps"]) {
            let answer = &step["answer"];
            let flagged = |field: &str| flag(&step[field]);
            let planet = || (!step["planet"].is_null()).then(|| number(&step["planet"]) as usize);
            if step.get("maintenance").is_some() {
                let port = forces.maintenance(&database, name(&step["maintenance"]));
                tally.number(index, "maintenance", port, number(answer));
            } else if step.get("total").is_some() {
                let side = Side { owner: name(&step["total"]), friendly: flagged("friendly") };
                let named = categories(&step["cats"]).unwrap_or_default();
                let port = forces.total(&database, &galaxy, side, flagged("space"), &named, planet());
                tally.number(index, "total", port, number(answer));
            } else if step.get("aggregate").is_some() {
                let side = Side { owner: name(&step["aggregate"]), friendly: flagged("friendly") };
                let named = categories(&step["cats"]);
                let port =
                    forces.aggregate(&database, &galaxy, side, flagged("space"), named.as_deref(), flagged("most"));
                tally.number(index, "aggregate", port, number(answer));
            } else if step.get("self").is_some() {
                let named = categories(&step["cats"]).unwrap_or_default();
                let port = forces.self_total(&database, &galaxy, name(&step["self"]), flagged("space"), &named);
                tally.number(index, "self total", port, number(answer));
            } else {
                let types = list(&step["types"]).iter().map(|listed| Listed::Type(kind(&database, text(listed))));
                let kinds = list(&step["kinds"]).iter().map(|listed| Listed::Category(text(listed).to_owned()));
                let entries: Vec<Listed> = types.chain(kinds).collect();
                let port = types_present(&database, &galaxy, name(&step["list"]), planet(), &entries);
                same(tally, index, "types present", &json!(port), answer);
            }
        }
    }
}
