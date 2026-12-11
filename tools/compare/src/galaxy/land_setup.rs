//! A land battle's record (`reference/galaxy/land_setup.mjs`): each battle's owners in orbit, bombing run, sides,
//! upgrades, companies sent and leading, and the defender's units, structures and technology, on random galaxies.

use galaxy::{Engagement, GroundUnit, LandingForce, land_records, land_setup, local_team};
use serde_json::{Map, Value, json};
use xml::Database;

use super::fight::{galaxy, given, type_name};
use super::{database, encoded, name, owned, same};
use crate::cases::{Tally, list, number, numbers, whole};

fn ground(database: &Database, unit: &GroundUnit) -> Value {
    json!([unit.id, type_name(database, Some(unit.kind)), unit.marker, unit.unit_name, Value::Null, Value::Null])
}

fn landing(unit: &LandingForce) -> Value {
    let force = &unit.force;
    // the reference writes the markers of none, and a leader or the lead only where so
    json!([
        force.gid,
        force.kind,
        Value::Null,
        force.unit_name,
        if force.pathfinder { json!(true) } else { Value::Null },
        if unit.lead { json!(true) } else { Value::Null }
    ])
}

fn ids(value: &Value) -> Option<Vec<String>> {
    (!value.is_null()).then(|| list(value).iter().map(|id| super::text(id).to_owned()).collect())
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        for (fleet, from) in galaxy.fleets.iter_mut().zip(list(&held["fleets"])) {
            if given(&from["legAt"]) {
                fleet.planet = from["planet"].as_i64().expect("a planet");
            }
            for (record, from) in fleet.units.iter_mut().zip(list(&from["units"])) {
                record.unit_name = Some(owned(&from["name"]));
                record.pathfinder = given(&from["pathfinder"]);
            }
        }
        for (planet, from) in galaxy.planets.iter_mut().zip(list(&held["planets"])) {
            let units = planet.garrison.iter_mut().zip(list(&from["garrison"]));
            for (record, from) in units.chain(planet.ground_structures.iter_mut().zip(list(&from["ground"]))) {
                record.unit_name = Some(owned(&from["name"]));
                record.marker_id = from["marker"].as_i64();
            }
            for (left, at) in planet.tactical_structures.iter_mut().zip(list(&from["positions"])) {
                left.position = numbers(at);
            }
        }
        for (player, from) in galaxy.players.iter_mut().zip(list(&held["players"])) {
            player.tech = number(&from["tech"]);
        }
        let net = given(&case["net"]);
        let me = name(&case["me"]);
        for battle in list(&case["battles"]) {
            let planet = whole(&battle["p"]);
            let (attacker, defender) = (name(&battle["attacker"]), name(&battle["defender"]));
            let mut galaxy = galaxy.clone();
            let mut hold = |value: &Value| {
                ids(value).map(|ids| {
                    let places = land_records(&galaxy, &ids);
                    galaxy.hold_all(&places)
                })
            };
            let records = hold(&battle["records"]);
            let leads = hold(&battle["leads"]);
            let engagement = Engagement {
                planet,
                attacker: attacker.map(str::to_owned),
                defender: defender.map(str::to_owned),
                land: true,
                raid: given(&battle["raid"]),
                leads,
                records,
                invasion_ids: ids(&battle["ids"]),
            };
            let my_team = local_team(&galaxy, net, me, (attacker, defender));
            let Some(setup) = land_setup(&galaxy, &database, &engagement, my_team) else {
                same(tally, index, "land setup", &Value::Null, &battle["answer"]);
                continue;
            };
            let mut upgrades = Map::new();
            for (faction, own) in &setup.upgrades {
                upgrades.insert(faction.clone(), json!({ "space": own.space, "land": own.land }));
            }
            let run = setup.bombing_run.as_ref().map(|run| json!([run.owner, run.kind, run.count]));
            let attacker = &setup.attacker;
            let defender = &setup.defender;
            let left: Vec<Value> = defender
                .tactical_structures
                .iter()
                .map(|left| json!([type_name(&database, Some(left.kind)), left.owner, left.position]))
                .collect();
            let port = json!([
                setup.planet,
                type_name(&database, Some(setup.planet_kind)),
                setup.orbit_owners,
                run,
                setup.sides,
                upgrades,
                [
                    json!(attacker.side),
                    json!(attacker.raid),
                    json!(attacker.units.iter().map(landing).collect::<Vec<_>>())
                ],
                [
                    json!(defender.side),
                    json!(defender.units.iter().map(|unit| ground(&database, unit)).collect::<Vec<_>>()),
                    json!(left),
                    encoded(defender.tech),
                    json!(defender.structures.iter().map(|unit| ground(&database, unit)).collect::<Vec<_>>()),
                ],
            ]);
            same(tally, index, "land setup", &port, &battle["answer"]);
        }
    }
}
