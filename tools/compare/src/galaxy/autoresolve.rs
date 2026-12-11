//! Auto-resolving galactic battles (`reference/galaxy/autoresolve.mjs`): the contrast table ordered, weights,
//! combatants, bombers, overruns and whole battles, on random databases.

use galaxy::{
    AutoOptions, Bucket, Combatant, CombatantOptions, Contrast, ContrastList, Fleet, GalacticUnit, Galaxy, Leg, Player,
    StrategicCache, auto_combatant, contrast_weight, land_bomber, named_hero, native_auto_contrast, orbit_bombing_run,
    overrun_side, resolve_auto_battle, special_combatant,
};
use game::Random;
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, same, text};
use crate::cases::{Tally, list, number, whole};

/// A flag the case may leave out.
fn given(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

/// Pairs as a JavaScript `Map` holds them: a key given twice keeps its first place and its last value.
fn as_map<K: PartialEq>(pairs: impl Iterator<Item = (K, f64)>) -> Vec<(K, f64)> {
    let mut out: Vec<(K, f64)> = Vec::new();
    for (key, value) in pairs {
        match out.iter_mut().find(|(held, _)| *held == key) {
            Some(entry) => entry.1 = value,
            None => out.push((key, value)),
        }
    }
    out
}

fn contrast(database: &Database, raw: &Value) -> Contrast {
    list(raw)
        .iter()
        .map(|entry| {
            let held = &entry[1];
            let types = as_map(list(&held["types"]).iter().filter_map(|pair| {
                database.object_type(text(&pair[0])).map(|object| (object.place(), number(&pair[1])))
            }));
            let kinds = as_map(list(&held["kinds"]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]))));
            (text(&entry[0]).to_owned(), ContrastList { types, kinds })
        })
        .collect()
}

fn type_name(database: &Database, kind: Option<usize>) -> Value {
    kind.and_then(|kind| database.types.at(kind)).map_or(Value::Null, |object| json!(object.name()))
}

fn build(database: &Database, cache: &StrategicCache, held: &Value) -> Combatant {
    let owner = name(&held["owner"]);
    if given(&held["base"]) {
        let options = CombatantOptions { space: false, ..CombatantOptions::default() };
        let mut base = auto_combatant(database, cache, (kind(database, "Moon"), owner), options);
        base.ground_base = true;
        base.parts = list(&held["tactical"]).iter().map(|part| kind(database, text(part))).collect();
        base.power = 0.0;
        return base;
    }
    let options = CombatantOptions {
        record: None,
        station: given(&held["station"]),
        transport: given(&held["transport"]),
        space: given(&held["space"]),
        tech: number(&held["tech"]),
    };
    auto_combatant(database, cache, (kind(database, text(&held["type"])), owner), options)
}

fn combatant(database: &Database, unit: &Combatant) -> Value {
    let parts: Vec<Value> = unit.parts.iter().map(|&part| type_name(database, Some(part))).collect();
    let spawns: Vec<Value> =
        unit.spawns.iter().map(|spawn| json!([type_name(database, Some(spawn.kind)), encoded(spawn.count)])).collect();
    json!([
        type_name(database, Some(unit.kind)),
        type_name(database, Some(unit.original)),
        unit.owner,
        unit.station,
        unit.transport,
        unit.hero,
        parts,
        encoded(unit.power),
        spawns,
        encoded(unit.spawn_power),
        unit.ground_base
    ])
}

fn buckets(rows: &[Bucket]) -> Value {
    json!(rows.iter().map(|row| json!([row.category, encoded(row.power)])).collect::<Vec<_>>())
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        planet: whole(&fleet["planet"]) as i64,
        owner: name(&fleet["owner"]).map(str::to_owned),
        leg: given(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"])
            .iter()
            .map(|unit| GalacticUnit {
                kind: kind(database, text(&unit["type"])),
                dead: given(&unit["dead"]),
                ..GalacticUnit::default()
            })
            .collect(),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        tech: number(&player["tech"]),
        ..Player::default()
    });
    Galaxy { fleets: fleets.collect(), players: players.collect(), ..Galaxy::default() }
}

fn step(database: &Database, (cache, galaxy): (&StrategicCache, &Galaxy), contrast: &Contrast, step: &Value) -> Value {
    let data = (database, cache);
    let rosters = || -> [Vec<Combatant>; 2] {
        let side = |side: &Value| list(side).iter().map(|held| build(database, cache, held)).collect::<Vec<_>>();
        [side(&step["sides"][0]), side(&step["sides"][1])]
    };
    match text(&step["op"]) {
        "weight" => {
            let wanted = step["listName"].as_str();
            let list = wanted.and_then(|wanted| contrast.iter().find(|(name, _)| name == wanted)).map(|(_, list)| list);
            encoded(contrast_weight(database, cache, kind(database, text(&step["type"])), list))
        }
        "combatant" => {
            let unit = build(database, cache, &step["held"]);
            let (is_super, killer) = special_combatant(database, cache, &unit);
            json!([
                combatant(database, &unit),
                [is_super, killer],
                named_hero(database, kind(database, text(&step["held"]["type"])))
            ])
        }
        "bombers" => {
            let (planet, owner) = (whole(&step["p"]), name(&step["owner"]));
            let run =
                orbit_bombing_run(galaxy, database, planet, owner).map(|run| json!([run.owner, run.kind, run.count]));
            json!([type_name(database, land_bomber(galaxy, database, planet, owner)), run])
        }
        "overrun" => {
            let [attacker, defender] = rosters();
            json!(overrun_side(data, (&attacker, &defender), contrast).map_or(-1, |side| side as i64))
        }
        _ => {
            let [attacker, defender] = rosters();
            let options = AutoOptions {
                space: given(&step["space"]),
                bombardment: name(&step["bombardment"]).map(|bomber| kind(database, bomber)),
                scale: 1.0,
            };
            let mut random = Random::seeded(whole(&step["seed"]) as u32);
            let result = resolve_auto_battle(data, (&attacker, &defender), contrast, options, &mut || random.draw());
            let sides: Vec<Value> = result
                .sides
                .iter()
                .map(|side| {
                    let stations: Vec<Value> = side
                        .stations
                        .iter()
                        .map(|&(unit, kind)| json!([unit, type_name(database, Some(kind))]))
                        .collect();
                    json!([side.alive, stations])
                })
                .collect();
            json!({
                "winner": result.winner,
                "initial": [buckets(&result.initial[0]), buckets(&result.initial[1])],
                "remaining": [buckets(&result.remaining[0]), buckets(&result.remaining[1])],
                "sides": sides,
                "retreat": result.retreat,
                "destroyed": result.superweapon_destroyed,
                "random": random.state()
            })
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let raw = contrast(&database, &case["contrast"]);
        let ordered = native_auto_contrast(&database, raw.clone());
        let names: Vec<&str> = ordered.iter().map(|(name, _)| name.as_str()).collect();
        same(tally, index, "order", &json!(names), &case["order"]);
        let cache = StrategicCache::default();
        let galaxy = galaxy(&database, &case["galaxy"]);
        let raw_names: Vec<&str> = list(&case["contrast"]).iter().map(|entry| text(&entry[0])).collect();
        for each in list(&case["steps"]) {
            let mut each = each.clone();
            if text(&each["op"]) == "weight" {
                let at = whole(&each["list"]);
                each["listName"] = raw_names.get(at).map_or(Value::Null, |name| json!(name));
            }
            let answer = step(&database, (&cache, &galaxy), &ordered, &each);
            same(tally, index, text(&each["op"]), &answer, &each["answer"]);
        }
    }
}
