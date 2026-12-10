//! Heroes respawning and panels (`reference/galaxy/respawn.mjs`): kills scheduled, time passing, heroes forced back,
//! abilities' respawn times and panels chosen, on a random galaxy.

use galaxy::{
    GalacticUnit, Galaxy, KilledHero, OrbitEntry, PanelSide, Planet, ability_respawn_time, force_hero_respawn,
    panel_side, schedule_hero_respawn, step_hero_respawns, type_abilities,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, optional, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let planets = list(&held["planets"]).iter().map(|planet| {
        let pos: Vec<f64> = list(&planet["pos"]).iter().map(number).collect();
        let shipyard = &planet["shipyard"];
        Planet {
            index: whole(&planet["index"]),
            kind: kind(text(&planet["type"])),
            pos: [pos[0], pos[1], pos[2]],
            owner: owned(&planet["owner"]),
            political_owner: owned(&planet["politicalOwner"]),
            background: flag(&planet["background"]),
            garrison: if flag(&planet["heroCo"]) {
                vec![GalacticUnit { kind: kind("HeroCo"), owner: owned(&planet["owner"]), ..GalacticUnit::default() }]
            } else {
                Vec::new()
            },
            orbital_structures: if planet.get("shipyard").is_some() {
                vec![GalacticUnit { kind: kind("Shipyard"), owner: owned(shipyard), ..GalacticUnit::default() }]
            } else {
                Vec::new()
            },
            killed_heroes: list(&planet["killed"])
                .iter()
                .map(|entry| KilledHero {
                    kind: text(&entry["type"]).to_owned(),
                    owner: owned(&entry["owner"]),
                    killer: owned(&entry["killer"]),
                    start: number(&entry["startFrame"]),
                    due: number(&entry["dueFrame"]),
                })
                .collect(),
            ..Planet::default()
        }
    });
    Galaxy {
        planets: planets.collect(),
        time: number(&held["time"]),
        hero_respawn_next: optional(&held["next"]),
        ..Galaxy::default()
    }
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let names =
        |units: &[GalacticUnit]| units.iter().map(|unit| type_name(database, Some(unit.kind))).collect::<Vec<_>>();
    let killed: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!(
                planet
                    .killed_heroes
                    .iter()
                    .map(|entry| json!([
                        entry.kind,
                        entry.owner,
                        entry.killer,
                        encoded(entry.start),
                        encoded(entry.due)
                    ]))
                    .collect::<Vec<_>>()
            )
        })
        .collect();
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let units: Vec<Value> = fleet
                .units
                .iter()
                .map(|unit| json!([type_name(database, Some(unit.kind)), type_name(database, unit.carries)]))
                .collect();
            json!([fleet.planet, fleet.owner, units])
        })
        .collect();
    let garrisons: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!([names(&planet.garrison), names(&planet.ground_structures), names(&planet.orbital_structures)])
        })
        .collect();
    json!({ "killed": killed, "next": galaxy.hero_respawn_next.map_or(Value::Null, encoded), "fleets": fleets, "garrisons": garrisons })
}

fn orbit(database: &Database, entry: &OrbitEntry) -> Value {
    let owner = (!entry.owner.is_empty()).then_some(entry.owner.as_str());
    let units: Vec<Value> = entry.units.iter().map(|unit| type_name(database, Some(unit.kind))).collect();
    json!(["orbit", entry.planet, owner, units])
}

fn step(galaxy: &mut Galaxy, database: &Database, step: &Value, calls: &mut Vec<Value>) -> Value {
    let kind = |name: &str| database.object_type(name).map(|object| object.place());
    match text(&step["op"]) {
        "schedule" => {
            let held = &step["unit"];
            let unit = GalacticUnit {
                kind: kind(text(&held["type"])).expect("a type"),
                carries: name(&held["carries"]).and_then(kind),
                final_blow_owner: owned(&held["finalBlowOwner"]),
                ..GalacticUnit::default()
            };
            let (owner, killer) = (owned(&step["owner"]), owned(&step["killer"]));
            json!(schedule_hero_respawn(
                galaxy,
                database,
                (&unit, whole(&step["p"])),
                (owner.as_deref(), killer.as_deref()),
                (number(&step["time"]), flag(&step["ability"]))
            ))
        }
        "step" => {
            galaxy.time += number(&step["dt"]);
            for back in step_hero_respawns(galaxy, database) {
                calls.extend(back.entered.iter().map(|entry| orbit(database, entry)));
                calls.extend(back.fleets.iter().map(|&fleet| json!(["arrive", fleet, back.planet])));
                calls.push(json!(["hero", type_name(database, Some(back.kind)), back.owner]));
            }
            Value::Null
        }
        "force" => json!(force_hero_respawn(galaxy, text(&step["type"]))),
        "ability" => {
            let draw = number(&step["draw"]);
            let abilities = type_abilities(database, kind("Hero").expect("a hero"));
            let ability = if flag(&step["none"]) { None } else { abilities.first().copied() };
            encoded(ability_respawn_time(ability, &mut || draw))
        }
        _ => {
            let is_human = step["isHuman"].as_bool();
            let ai = &step["ai"];
            let owner = owned(&step["owner"]);
            let (me, local) = (owned(&step["me"]), owned(&step["local"]));
            let side = panel_side(is_human, (ai.is_null(), owner.as_deref()), (me.as_deref(), local.as_deref()));
            json!(match side {
                PanelSide::Ai => "ai",
                PanelSide::Local => "local",
                PanelSide::Remote => "remote",
            })
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for each in list(&case["steps"]) {
            let mut calls = Vec::new();
            let answer = step(&mut galaxy, &database, each, &mut calls);
            let op = text(&each["op"]);
            same(tally, index, op, &answer, &each["answer"]);
            if !each["after"].is_null() {
                same(tally, index, &format!("{op} calls"), &json!(calls), &each["calls"]);
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &each["after"]);
            }
        }
    }
}
