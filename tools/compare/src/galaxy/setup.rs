//! A space battle's record (`reference/galaxy/setup.mjs`): each battle's sides, units, station, orbital structures,
//! upgrades, planet's owner and superweapons, on random galaxies with units named and leading.

use galaxy::{SetupSide, SetupUnit, space_setup};
use serde_json::{Map, Value, json};
use xml::Database;

use super::fight::{galaxy, given, type_name};
use super::{database, name, owned, same};
use crate::cases::{Tally, list, whole};

fn unit(database: &Database, unit: &SetupUnit) -> Value {
    json!([
        unit.id,
        type_name(database, Some(unit.kind)),
        unit.unit_name,
        type_name(database, unit.company),
        // the reference names a leader only among ships
        if unit.id.starts_with("o:") { Value::Null } else { json!(unit.pathfinder) }
    ])
}

fn side(database: &Database, side: &SetupSide, defender: bool) -> Value {
    let units: Vec<Value> = side.units.iter().map(|one| unit(database, one)).collect();
    let orbital: Vec<Value> = side.orbital.iter().map(|one| unit(database, one)).collect();
    json!([side.team, units, type_name(database, side.station), if defender { json!(orbital) } else { Value::Null }])
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        galaxy.ai_pathfinders = given(&held["aiPathfinders"]);
        for (fleet, from) in galaxy.fleets.iter_mut().zip(list(&held["fleets"])) {
            for (record, from) in fleet.units.iter_mut().zip(list(&from["units"])) {
                record.unit_name = Some(owned(&from["name"]));
                record.pathfinder = given(&from["pathfinder"]);
            }
        }
        for (planet, from) in galaxy.planets.iter_mut().zip(list(&held["planets"])) {
            for (record, named) in planet.orbital_structures.iter_mut().zip(list(&from["orbitalNames"])) {
                record.unit_name = Some(owned(named));
            }
        }
        for battle in list(&case["battles"]) {
            let planet = whole(&battle["p"]);
            let sides = (name(&battle["attacker"]), name(&battle["defender"]));
            let Some(setup) = space_setup(&galaxy, &database, planet, sides) else {
                same(tally, index, "setup", &Value::Null, &battle["answer"]);
                continue;
            };
            let mut upgrades = Map::new();
            for (faction, own) in &setup.upgrades {
                upgrades.insert(faction.clone(), json!({ "space": own.space, "land": own.land }));
            }
            let weapons: Vec<Value> =
                setup.planet_weapons.iter().map(|&kind| type_name(&database, Some(kind))).collect();
            let port = json!([
                setup.planet,
                type_name(&database, Some(setup.planet_kind)),
                upgrades,
                setup.sides,
                setup.planet_owner,
                weapons,
                side(&database, &setup.attacker, false),
                side(&database, &setup.defender, true),
            ]);
            same(tally, index, "setup", &port, &battle["answer"]);
        }
    }
}
