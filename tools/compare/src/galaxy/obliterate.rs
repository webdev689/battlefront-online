//! The story's effects that wipe a faction's forces or hand a planet over (`reference/galaxy/obliterate.mjs`), on a
//! random galaxy.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, TacticalStructure, Wiped, obliterate, planet_faction_change,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn units(database: &Database, held: &Value) -> Vec<GalacticUnit> {
    let unit = |held: &Value| GalacticUnit {
        kind: kind(database, text(&held["type"])),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    };
    list(held).iter().map(unit).collect()
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().map(|planet| Planet {
        index: whole(&planet["index"]),
        kind: kind(database, "Moon"),
        owner: owned(&planet["owner"]),
        station: flag(&planet["station"]).then(|| kind(database, "Station")),
        station_owner: owned(&planet["stationOwner"]),
        space_level: if planet["spaceLevel"].is_null() { 0.0 } else { number(&planet["spaceLevel"]) },
        ground_base_owner: owned(&planet["groundBaseOwner"]),
        political_owner: owned(&planet["politicalOwner"]),
        orbital_structures: units(database, &planet["orbital"]),
        ground_structures: units(database, &planet["ground"]),
        garrison: units(database, &planet["garrison"]),
        tactical_structures: list(&planet["tactical"])
            .iter()
            .map(|structure| TacticalStructure {
                kind: kind(database, "Turret"),
                owner: owned(&structure["owner"]),
                position: vec![0.0, 0.0],
            })
            .collect(),
        ..Planet::default()
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let planet = whole(&fleet["planet"]);
        Fleet {
            planet: planet as i64,
            owner: owned(&fleet["owner"]),
            leg: flag(&fleet["leg"]).then(|| Leg { a: planet, ..Leg::default() }),
            units: units(database, &fleet["units"]),
            ..Fleet::default()
        }
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        capture_rewards: if flag(&player["rewarded"]) { vec!["Moon".to_owned()] } else { Vec::new() },
        ..Player::default()
    });
    Galaxy { planets: planets.collect(), fleets: fleets.collect(), players: players.collect(), ..Galaxy::default() }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let units = |units: &[GalacticUnit]| {
        units.iter().map(|unit| json!([type_name(database, Some(unit.kind)), unit.owner])).collect::<Vec<_>>()
    };
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!([
                planet.owner,
                type_name(database, planet.station),
                planet.station_owner,
                encoded(planet.space_level),
                planet.political_owner,
                units(&planet.orbital_structures),
                units(&planet.ground_structures),
                units(&planet.garrison),
                planet.tactical_structures.iter().map(|structure| json!(structure.owner)).collect::<Vec<_>>()
            ])
        })
        .collect();
    let fleets: Vec<Value> =
        galaxy.fleets.iter().map(|fleet| json!([fleet.planet, fleet.owner, units(&fleet.units)])).collect();
    let players: Vec<Value> =
        galaxy.players.iter().map(|player| json!([encoded(player.credits), player.capture_rewards])).collect();
    json!({ "planets": planets, "fleets": fleets, "players": players })
}

fn calls(database: &Database, galaxy: &Galaxy, planet: usize, wiped: &[Wiped]) -> Value {
    let call = |each: &Wiped| match each {
        Wiped::Despawned(unit) => json!(["despawn", type_name(database, Some(unit.kind)), unit.owner]),
        Wiped::StationLost(station) => {
            json!(["station", galaxy.planets[planet].index, type_name(database, Some(*station)), null, null])
        }
    };
    json!(wiped.iter().map(call).collect::<Vec<_>>())
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            let (planet, owner) = (whole(&step["p"]), text(&step["owner"]));
            let op = text(&step["op"]);
            let (answer, wiped) = if op == "obliterate" {
                (Value::Null, obliterate(&mut galaxy, planet, Some(owner)))
            } else {
                let before = galaxy.planets[planet].owner.clone();
                match planet_faction_change(&mut galaxy, &database, planet, owner) {
                    Some((wiped, handover)) => (json!(handover.old), wiped),
                    None => (json!(before), Vec::new()),
                }
            };
            same(tally, index, op, &answer, &step["answer"]);
            same(tally, index, &format!("{op} calls"), &calls(&database, &galaxy, planet, &wiped), &step["calls"]);
            same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &step["after"]);
        }
    }
}
