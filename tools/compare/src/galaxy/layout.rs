//! A planet's base layout (`reference/galaxy/layout.mjs`): markers grouped, bases laid out, who may see them, the
//! companies in orbit, and companies embarked and landed, on a random galaxy.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Intel, LayoutMarker, Leg, Planet, Visibility, assign_base_layout,
    can_view_base_layout, embark_layout_company, land_layout_company, layout_marker_groups, layout_orbit_companies,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn marker_id(value: &Value) -> Option<i64> {
    value.as_f64().map(|id| id as i64)
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        let owner = owned(&planet["owner"]);
        let unit = |held: &Value| GalacticUnit {
            kind: kind(database, text(&held["type"])),
            owner: if held["owner"].as_str() == Some("own") { owner.clone() } else { owned(&held["owner"]) },
            marker_id: marker_id(&held["markerId"]),
            ..GalacticUnit::default()
        };
        Planet {
            index,
            kind: kind(database, &format!("P{index}")),
            owner: owner.clone(),
            destroyed: flag(&planet["destroyed"]),
            ground_structures: list(&planet["ground"]).iter().map(unit).collect(),
            garrison: list(&planet["garrison"]).iter().map(unit).collect(),
            ..Planet::default()
        }
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let planet = whole(&fleet["planet"]);
        let unit = |held: &Value| GalacticUnit {
            kind: kind(database, text(&held["type"])),
            carries: name(&held["carries"]).map(|carried| kind(database, carried)),
            ..GalacticUnit::default()
        };
        Fleet {
            planet: planet as i64,
            dest: -1,
            owner: owned(&fleet["owner"]),
            leg: flag(&fleet["leg"]).then(|| Leg { a: planet, ..Leg::default() }),
            units: list(&fleet["units"]).iter().map(unit).collect(),
            ..Fleet::default()
        }
    });
    let visibility = Visibility {
        planets: list(&held["planets"])
            .iter()
            .map(|planet| {
                planet["groundContents"].as_bool().map(|seen| Intel { ground_contents: seen, ..Intel::default() })
            })
            .collect(),
        ..Visibility::default()
    };
    Galaxy { planets: planets.collect(), fleets: fleets.collect(), visibility: Some(visibility), ..Galaxy::default() }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let unit = |unit: &GalacticUnit| {
        json!([type_name(database, Some(unit.kind)), type_name(database, unit.carries), unit.owner, unit.marker_id])
    };
    let units = |units: &[GalacticUnit]| units.iter().map(unit).collect::<Vec<_>>();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| json!([units(&planet.ground_structures), units(&planet.garrison)]))
        .collect();
    let fleets: Vec<Value> =
        galaxy.fleets.iter().map(|fleet| json!([fleet.planet, fleet.owner, units(&fleet.units)])).collect();
    json!({ "planets": planets, "fleets": fleets })
}

fn step(galaxy: &mut Galaxy, database: &Database, markers: &[LayoutMarker], step: &Value) -> (Value, Vec<Value>) {
    let planet = if step["p"].is_null() { 0 } else { whole(&step["p"]) };
    let owner = owned(&step["owner"]);
    match text(&step["op"]) {
        "groups" => {
            let groups = layout_marker_groups(database, markers);
            (json!([groups.inside, groups.outside, groups.specific, groups.units]), Vec::new())
        }
        "assign" => {
            let laid = assign_base_layout(database, &mut galaxy.planets[planet], markers, flag(&step["persist"]));
            let buildings: Vec<Value> = laid
                .buildings
                .iter()
                .map(|slot| {
                    json!([
                        slot.marker,
                        slot.record,
                        type_name(database, slot.kind),
                        slot.fixed,
                        slot.alpha.map(encoded)
                    ])
                })
                .collect();
            let units: Vec<Value> = laid.units.iter().map(|slot| json!([slot.marker, slot.record])).collect();
            (json!([buildings, units]), Vec::new())
        }
        "view" => (json!(can_view_base_layout(galaxy, database, planet, text(&step["viewer"]))), Vec::new()),
        "orbit" => {
            let companies = layout_orbit_companies(galaxy, database, planet, owner.as_deref());
            let answer: Vec<Value> = companies
                .iter()
                .map(|&(fleet, unit, company)| json!([fleet, unit, type_name(database, Some(company))]))
                .collect();
            (json!(answer), Vec::new())
        }
        "embark" => (
            json!(embark_layout_company(galaxy, database, planet, owner.as_deref(), whole(&step["record"]))),
            Vec::new(),
        ),
        _ => {
            let target = (
                number(&step["id"]) as i64,
                text(&step["marker"]),
                step["record"].as_f64().map(|record| record as usize),
            );
            let landed = land_layout_company(
                galaxy,
                database,
                (planet, owner.as_deref()),
                (whole(&step["fleet"]), whole(&step["unit"])),
                target,
            );
            let calls = landed
                .map(|place| {
                    let kind = galaxy.planets[planet].garrison[place].kind;
                    json!(["landed", galaxy.planets[planet].index, type_name(database, Some(kind))])
                })
                .into_iter()
                .collect();
            (json!(landed.is_some()), calls)
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        let markers: Vec<LayoutMarker> = list(&held["markers"])
            .iter()
            .map(|marker| LayoutMarker {
                kind: kind(&database, text(&marker["type"])),
                x: number(&marker["x"]),
                y: number(&marker["y"]),
                id: number(&marker["id"]) as i64,
            })
            .collect();
        for each in list(&case["steps"]) {
            let op = text(&each["op"]);
            let (answer, calls) = step(&mut galaxy, &database, &markers, each);
            same(tally, index, op, &answer, &each["answer"]);
            if !each["calls"].is_null() {
                same(tally, index, &format!("{op} calls"), &json!(calls), &each["calls"]);
            }
            if !each["after"].is_null() {
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &each["after"]);
            }
        }
    }
}
