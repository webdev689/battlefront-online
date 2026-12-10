//! Production (`reference/galaxy/production.mjs`): what may be built where, costs, times, populations, queues and
//! production's step with an AI that pays within a budget, and the galaxy after.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, ProductionAi, ProductionItem, QueueKind, UnitPlace,
    ai_production_block, ai_type_blocked, available_units, cancel_production, current_count, owned_types,
    population_cap, population_used, production_block, production_context, production_cost, production_snapshot,
    production_time, queue_ai_production, queue_unit, step_production, strategic_prerequisite,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, name, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn type_name(database: &Database, kind: usize) -> String {
    database.types.at(kind).expect("a type").name().to_owned()
}

fn owned(value: &Value) -> Option<String> {
    name(value).map(str::to_owned)
}

fn encoded(value: f64) -> Value {
    if value.is_nan() {
        json!("NaN")
    } else if value.is_infinite() {
        json!(if value > 0.0 { "Infinity" } else { "-Infinity" })
    } else if value == 0.0 && value.is_sign_negative() {
        json!("-0")
    } else {
        json!(value)
    }
}

/// Whole numbers as integers, so 3 and 3.0 read alike.
fn normalised(value: &Value) -> Value {
    match value {
        Value::Number(number) => number
            .as_f64()
            .filter(|value| value.fract() == 0.0 && value.abs() < 1e15)
            .map_or_else(|| value.clone(), |value| json!(value as i64)),
        Value::Array(items) => Value::Array(items.iter().map(normalised).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(key, value)| (key.clone(), normalised(value))).collect()),
        other => other.clone(),
    }
}

fn same(tally: &mut Tally, index: usize, what: &str, port: &Value, expected: &Value) {
    let normal = |value: &Value| serde_json::to_string(&normalised(value)).expect("written");
    tally.text(index, what, &normal(port), &normal(expected));
}

fn galaxy(held: &Value, database: &Database) -> Galaxy {
    let unit = |held: &Value| GalacticUnit {
        kind: kind(database, text(&held["type"])),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        carries: held.get("carries").and_then(|carried| name(carried)).map(|carried| kind(database, carried)),
        ..GalacticUnit::default()
    };
    let units = |value: &Value| list(value).iter().map(unit).collect::<Vec<_>>();
    let item = |held: &Value, planet: usize| ProductionItem {
        kind: kind(database, text(&held["type"])),
        owner: owned(&held["owner"]),
        cost: number(&held["cost"]),
        total: number(&held["total"]),
        left: number(&held["left"]),
        pay_as_you_go: flag(&held["payg"]),
        ai: flag(&held["ai"]),
        planet: flag(&held["ai"]).then_some(planet),
        paid: if held["paid"].is_null() { f64::NAN } else { number(&held["paid"]) },
    };
    let planets = list(&held["planets"]).iter().enumerate().map(|(index, planet)| {
        let mut made = Planet {
            kind: kind(database, text(&planet["type"])),
            index,
            name: text(&planet["type"]).to_owned(),
            owner: owned(&planet["owner"]),
            destroyed: flag(&planet["destroyed"]),
            current_corruption: (!planet["corruption"].is_null()).then(|| number(&planet["corruption"]) as i32),
            station: name(&planet["station"]).map(|station| kind(database, station)),
            station_owner: owned(&planet["stationOwner"]),
            space_level: number(&planet["spaceLevel"]),
            ground_structures: units(&planet["ground"]),
            orbital_structures: units(&planet["orbital"]),
            garrison: units(&planet["garrison"]),
            special_production: list(&planet["special"]).iter().map(|name| text(name).to_owned()).collect(),
            ..Planet::default()
        };
        made.production.space = list(&planet["space"]).iter().map(|held| item(held, index)).collect();
        made.production.ground = list(&planet["groundQueue"]).iter().map(|held| item(held, index)).collect();
        made
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: units(&fleet["units"]),
        dest: -1,
        ..Fleet::default()
    });
    let names = |value: &Value| list(value).iter().map(|name| text(name).to_owned()).collect::<Vec<_>>();
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tech: number(&player["tech"]),
        max_tech: number(&player["maxTech"]),
        unlocked_types: names(&player["unlocked"]),
        locked_types: names(&player["locked"]),
        disabled_types: names(&player["disabled"]),
        built_counts: player["built"]
            .as_object()
            .expect("counts")
            .iter()
            .map(|(name, count)| (name.clone(), number(count)))
            .collect(),
        ..Player::default()
    });
    Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        humans: (!held["humans"].is_null()).then(|| names(&held["humans"])),
        active: text(&held["active"]).to_owned(),
        pop_cap_override: number(&held["popCap"]),
        ..Galaxy::default()
    }
}

fn place_of(place: Option<UnitPlace>) -> Value {
    match place {
        None => Value::Null,
        Some(UnitPlace::Fleet { fleet, unit }) => json!(["fleet", fleet, unit]),
        Some(UnitPlace::Garrison { planet, unit }) => json!(["garrison", planet, unit]),
        Some(UnitPlace::GroundStructure { planet, unit }) => json!(["groundStructures", planet, unit]),
        Some(UnitPlace::OrbitalStructure { planet, unit }) => json!(["orbitalStructures", planet, unit]),
    }
}

/// The comparison's AI: it pays what it is asked within a budget, and notes every call.
struct Budget<'a> {
    database: &'a Database,
    budget: f64,
    calls: Vec<Value>,
}

impl ProductionAi for Budget<'_> {
    fn pay(&mut self, item: &ProductionItem, amount: f64) -> bool {
        let paid = amount <= self.budget;
        self.calls.push(json!(["pay", type_name(self.database, item.kind), encoded(amount), paid]));
        if paid {
            self.budget -= amount;
        }
        paid
    }

    fn failed(&mut self, item: &ProductionItem) {
        self.calls.push(json!(["failed", type_name(self.database, item.kind)]));
    }

    fn complete(&mut self, item: &ProductionItem, record: Option<UnitPlace>) {
        self.calls.push(json!(["complete", type_name(self.database, item.kind), place_of(record)]));
    }
}

fn queue_named(value: &Value) -> QueueKind {
    if text(value) == "space" { QueueKind::Space } else { QueueKind::Ground }
}

fn step(galaxy: &mut Galaxy, database: &Database, step: &Value, tally: &mut Tally, index: usize) {
    let answer = &step["answer"];
    let planet = step.get("planet").map(whole);
    let owner = step.get("owner").and_then(|owner| name(owner));
    let type_kind = step.get("type").map(|type_name| kind(database, text(type_name)));
    let why = |why: Option<&str>| json!(why);
    match text(&step["op"]) {
        "why" => {
            let (planet, kind) = (planet.expect("a planet"), type_kind.expect("a type"));
            let snapshot = flag(&step["snap"]).then(|| production_snapshot(galaxy, database, owner));
            let strategic = (flag(&step["strategic"]))
                .then(|| strategic_prerequisite(galaxy, database, (planet, owner.unwrap_or("null"), kind)));
            let room = (!step["room"].is_null()).then(|| number(&step["room"]));
            let port = json!([
                strategic.flatten(),
                ai_production_block(galaxy, database, (planet, owner.unwrap_or("null"), kind), room, snapshot.as_ref()),
                ai_type_blocked(galaxy, database, owner.unwrap_or("null"), kind, None, snapshot.as_ref())
            ]);
            same(tally, index, "why", &port, answer);
        }
        "price" => {
            let (planet, kind) = (planet.expect("a planet"), type_kind.expect("a type"));
            let context = production_context(galaxy, database, planet, owner);
            let port = json!([
                encoded(production_cost(galaxy, database, planet, owner, kind, &context)),
                encoded(production_time(galaxy, database, planet, owner, kind, &context)),
                production_block(galaxy, database, (planet, owner.unwrap_or("Empire"), kind), &context)
            ]);
            same(tally, index, "price", &port, answer);
        }
        "population" => {
            let owner = owner.expect("an owner");
            let owned: Vec<String> =
                owned_types(galaxy, Some(owner)).into_iter().map(|kind| type_name(database, kind)).collect();
            let port = json!([
                encoded(population_cap(galaxy, database, owner)),
                encoded(population_used(galaxy, database, owner)),
                encoded(current_count(galaxy, database, Some(owner), type_kind.expect("a type"), None)),
                owned
            ]);
            same(tally, index, "population", &port, answer);
        }
        "available" => {
            let offered = available_units(
                galaxy,
                database,
                planet.expect("a planet"),
                owner.expect("an owner"),
                queue_named(&step["kind"]),
            );
            let names: Vec<String> = offered.into_iter().map(|kind| type_name(database, kind)).collect();
            same(tally, index, "available", &json!(names), answer);
        }
        "queue" => {
            let refused = queue_unit(
                galaxy,
                database,
                planet.expect("a planet"),
                owner.expect("an owner"),
                type_kind.expect("a type"),
            );
            same(tally, index, "queue", &why(refused), answer);
        }
        "ai" => {
            let queued = queue_ai_production(
                galaxy,
                database,
                (planet.expect("a planet"), owner.expect("an owner"), type_kind.expect("a type")),
                number(&step["multiplier"]),
            );
            let port = queued.map(|(queue, at)| {
                let planet = &galaxy.planets[planet.expect("a planet")];
                let item = match queue {
                    QueueKind::Space => &planet.production.space[at],
                    QueueKind::Ground => &planet.production.ground[at],
                };
                json!([encoded(item.left), if queue == QueueKind::Space { "space" } else { "ground" }])
            });
            same(tally, index, "ai queued", &json!(port), answer);
        }
        "cancel" => {
            let cancelled = cancel_production(
                galaxy,
                database,
                planet.expect("a planet"),
                owner.unwrap_or("Empire"),
                (queue_named(&step["kind"]), whole(&step["at"])),
            );
            same(tally, index, "cancelled", &json!(cancelled), answer);
        }
        "raze" => {
            let at = &mut galaxy.planets[planet.expect("a planet")];
            match owned(&step["station"]) {
                Some(holder) => at.station_owner = Some(holder),
                None => {
                    at.ground_structures.pop();
                }
            }
        }
        "step" => {
            let battle = number(&step["battle"]);
            let in_battle = move |planet: usize| planet as f64 == battle;
            let mut ai = Budget { database, budget: number(&step["budget"]), calls: Vec::new() };
            let built = if flag(&step["withAi"]) {
                step_production(galaxy, database, number(&step["seconds"]), Some(&mut ai), &in_battle)
            } else {
                step_production(galaxy, database, number(&step["seconds"]), None, &in_battle)
            };
            let completed: Vec<Value> = built
                .completed
                .iter()
                .map(|done| {
                    let tech = match done.tech {
                        None => json!("none"),
                        Some(None) => json!("null"),
                        Some(Some(level)) => encoded(level),
                    };
                    json!([done.planet, type_name(database, done.kind), done.owner, place_of(done.record), tech])
                })
                .collect();
            let interrupted: Vec<Value> = built
                .interrupted
                .iter()
                .map(|(planet, owner, kind)| json!([planet, owner, type_name(database, *kind)]))
                .collect();
            let entered: Vec<Value> = built
                .entered
                .iter()
                .map(|entry| {
                    json!([
                        entry.planet,
                        entry.owner,
                        entry.units.iter().map(|unit| type_name(database, unit.kind)).collect::<Vec<_>>()
                    ])
                })
                .collect();
            same(tally, index, "completed", &json!(completed), &answer[0]);
            same(tally, index, "interrupted", &json!(interrupted), &answer[1]);
            same(tally, index, "ai calls", &json!(ai.calls), &answer[2]);
            same(tally, index, "entered", &json!(entered), &answer[3]);
        }
        _ => {}
    }
}

fn dump(galaxy: &Galaxy, database: &Database) -> Value {
    let unit = |unit: &GalacticUnit| {
        json!([
            type_name(database, unit.kind),
            unit.carries.map(|kind| type_name(database, kind)),
            unit.owner,
            unit.dead
        ])
    };
    let units = |list: &[GalacticUnit]| list.iter().map(unit).collect::<Vec<_>>();
    let item = |item: &ProductionItem| {
        let paid = if item.paid.is_nan() { Value::Null } else { encoded(item.paid) };
        json!([
            type_name(database, item.kind),
            item.owner,
            encoded(item.cost),
            encoded(item.total),
            encoded(item.left),
            item.pay_as_you_go,
            item.ai,
            paid
        ])
    };
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!([
                planet.production.space.iter().map(item).collect::<Vec<_>>(),
                planet.production.ground.iter().map(item).collect::<Vec<_>>(),
                units(&planet.ground_structures),
                units(&planet.orbital_structures),
                units(&planet.garrison),
                planet.station.map(|kind| type_name(database, kind)),
                planet.station_owner,
                encoded(planet.space_level)
            ])
        })
        .collect();
    let fleets: Vec<Value> =
        galaxy.fleets.iter().map(|fleet| json!([fleet.owner, fleet.planet, fleet.slot, units(&fleet.units)])).collect();
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| {
            json!([
                player.faction,
                encoded(player.credits),
                encoded(player.tech),
                Value::Object(
                    player.built_counts.iter().map(|(name, count)| (name.clone(), encoded(*count))).collect()
                ),
                player.unlocked_types,
                player.tech_unlocked
            ])
        })
        .collect();
    json!({ "planets": planets, "fleets": fleets, "players": players })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&case["galaxy"], &database);
        for each in list(&case["steps"]) {
            step(&mut galaxy, &database, each, tally, index);
        }
        let port = dump(&galaxy, &database);
        for key in ["planets", "fleets", "players"] {
            same(tally, index, &format!("end {key}"), &port[key], &case["end"][key]);
        }
    }
}
