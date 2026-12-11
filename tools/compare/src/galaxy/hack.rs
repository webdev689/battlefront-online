//! Hacking, spying and destroying planets (`reference/galaxy/hack.mjs`): checks, hacks activated and executed, spies
//! and planets destroyed, on a random galaxy.

use galaxy::{CorruptionWork, Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, TacticalStructure};
use game::Random;
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, flag, list, number, numbers, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: kind(database, text(&held["type"])),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        final_blow_owner: owned(&held["killer"]),
        ..GalacticUnit::default()
    }
}

fn planet(database: &Database, held: &Value) -> Planet {
    let pos = numbers(&held["pos"]);
    let siphon = owned(&held["siphon"]);
    Planet {
        index: whole(&held["index"]),
        kind: kind(database, "Moon"),
        owner: owned(&held["owner"]),
        background: flag(&held["background"]),
        destroyed: flag(&held["destroyed"]),
        pos: [pos[0], pos[1], pos[2]],
        garrison: list(&held["garrison"]).iter().map(|held| unit(database, held)).collect(),
        ground_structures: list(&held["ground"]).iter().map(|held| unit(database, held)).collect(),
        tactical_structures: list(&held["tactical"])
            .iter()
            .map(|held| TacticalStructure {
                kind: kind(database, text(&held["type"])),
                owner: owned(&held["owner"]),
                position: Vec::new(),
            })
            .collect(),
        #[expect(clippy::cast_possible_truncation, reason = "a kind of corruption")]
        current_corruption: super::optional(&held["corruption"]).map(|value| value as i32),
        credit_siphon_pct: siphon.as_ref().map(|_| 0.25),
        credit_siphon_owner: siphon,
        credit_siphon_found: flag(&held["found"]),
        ..Planet::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: i64::try_from(whole(&fleet["planet"])).expect("a planet"),
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"])
            .iter()
            .map(|held| {
                let mut unit = unit(database, held);
                if flag(&held["carried"]) {
                    unit.carries = Some(unit.kind);
                    unit.kind = kind(database, "Man");
                }
                unit
            })
            .collect(),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        ..Player::default()
    });
    let seed = u32::try_from(whole(&held["seed"])).expect("a seed");
    Galaxy {
        planets: list(&held["planets"]).iter().map(|held| planet(database, held)).collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        time: number(&held["time"]),
        random: Random::seeded(seed),
        ..Galaxy::default()
    }
}

fn type_name(database: &Database, kind: usize) -> Value {
    database.types.at(kind).map_or(Value::Null, |object| json!(object.name()))
}

fn units(database: &Database, units: &[GalacticUnit]) -> Vec<Value> {
    units.iter().map(|unit| json!([type_name(database, unit.carries.unwrap_or(unit.kind)), unit.dead])).collect()
}

fn dump_planet(database: &Database, at: &Planet) -> Value {
    let tactical: Vec<Value> =
        at.tactical_structures.iter().map(|unit| json!([type_name(database, unit.kind), unit.owner])).collect();
    let killed: Vec<Value> = at
        .killed_heroes
        .iter()
        .map(|entry| json!([entry.kind, entry.owner, entry.killer, encoded(entry.due)]))
        .collect();
    let seen: Vec<Value> = at
        .visibility_modifiers
        .iter()
        .map(|modifier| json!([modifier.owner, modifier.source, modifier.mask, modifier.expires.map(encoded)]))
        .collect();
    let work = at.corruption_work.map(|work| match work {
        CorruptionWork::Remove => "remove",
        CorruptionWork::Corrupt => "corrupt",
    });
    json!([
        at.owner,
        at.destroyed,
        units(database, &at.garrison),
        units(database, &at.ground_structures),
        tactical,
        at.ground_level.map(encoded),
        at.structure_slots.map(encoded),
        at.current_corruption,
        work,
        encoded(at.corruption_end),
        at.credit_siphon_owner,
        at.credit_siphon_pct.map(encoded),
        at.credit_siphon_found,
        at.political_owner,
        killed,
        seen
    ])
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let planets: Vec<Value> = galaxy.planets.iter().map(|at| dump_planet(database, at)).collect();
    let fleets: Vec<Value> =
        galaxy.fleets.iter().map(|fleet| json!([fleet.owner, fleet.planet, units(database, &fleet.units)])).collect();
    let credits: Vec<Value> = galaxy.players.iter().map(|player| encoded(player.credits)).collect();
    let rewards: Vec<Value> = galaxy.players.iter().map(|player| json!(player.capture_rewards)).collect();
    json!({ "planets": planets, "fleets": fleets, "credits": credits, "rewards": rewards, "random": galaxy.random.state() })
}

mod steps;

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            let op = text(&step["op"]);
            let (answer, offered) = steps::step(&mut galaxy, &database, step);
            same(tally, index, op, &answer, &step["answer"]);
            if op == "activate" {
                same(tally, index, "offered", &offered, &step["offered"]);
            }
            if !step["after"].is_null() {
                same(tally, index, &format!("{op} after"), &dump(&database, &galaxy), &step["after"]);
            }
        }
    }
}
