//! Stealth and relations (`reference/galaxy/stealth.mjs`): units asked about as stories switch abilities, types'
//! effects, relations as stories set them, and fleets and stations met at planets.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, conflict_at, diplomacy, enemy, hidden, relation,
    set_ability_override, set_relation, strategic_stealth,
};
use serde_json::Value;
use xml::Database;

use super::{database, name, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: kind(database, text(&held["type"])),
        carries: name(&held["carries"]).map(|carried| kind(database, carried)),
        stealth: (!held["stealth"].is_null()).then(|| flag(&held["stealth"])),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    }
}

fn owned(value: &Value) -> Option<String> {
    name(value).map(str::to_owned)
}

fn galaxy(case: &Value, database: &Database) -> Galaxy {
    let players =
        list(&case["players"]).iter().map(|faction| Player { faction: text(faction).to_owned(), ..Player::default() });
    let planets = list(&case["planets"]).iter().enumerate().map(|(index, planet)| Planet {
        index,
        owner: owned(&planet["owner"]),
        station_owner: owned(&planet["stationOwner"]),
        station: flag(&planet["station"]).then(|| kind(database, "T0")),
        space_level: number(&planet["spaceLevel"]),
        ..Planet::default()
    });
    let fleets = list(&case["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"]).iter().map(|held| unit(database, held)).collect(),
        ..Fleet::default()
    });
    Galaxy { players: players.collect(), planets: planets.collect(), fleets: fleets.collect(), ..Galaxy::default() }
}

fn step(galaxy: &mut Galaxy, database: &Database, step: &Value, tally: &mut Tally, index: usize) {
    let shown = |value: Option<i32>| value.map_or_else(|| "none".to_owned(), |value| value.to_string());
    let expected = |value: &Value| if value.is_null() { "none".to_owned() } else { whole(value).to_string() };
    if let Some(set) = step.get("switch") {
        let player = (!set["player"].is_null()).then(|| whole(&set["player"]));
        set_ability_override(galaxy, player, text(&set["type"]), text(&set["ability"]), flag(&set["disabled"]));
    } else if let Some(asked) = step.get("stealth") {
        let held = unit(database, &asked["unit"]);
        let owner = if flag(&asked["defaulted"]) { held.owner.clone() } else { owned(&asked["owner"]) };
        let stealthed = strategic_stealth(galaxy, database, &held, owner.as_deref());
        tally.text(index, "stealthed", &stealthed.to_string(), &flag(&asked["stealthed"]).to_string());
    } else if let Some(set) = step.get("relate") {
        set_relation(galaxy, name(&set["a"]), name(&set["b"]), i32::try_from(whole(&set["relation"])).expect("small"));
    } else if let Some(asked) = step.get("relation") {
        let (a, b) = (name(&asked["a"]), name(&asked["b"]));
        tally.text(index, "relation", &shown(relation(galaxy, database, a, b)), &expected(&asked["relation"]));
        tally.text(index, "enemy", &enemy(galaxy, database, a, b).to_string(), &flag(&asked["enemy"]).to_string());
        tally.text(index, "diplomacy", &shown(diplomacy(galaxy, a, b)), &expected(&asked["set"]));
    } else {
        let asked = &step["conflict"];
        let fleet = (!asked["fleet"].is_null()).then(|| whole(&asked["fleet"]));
        let met = conflict_at(galaxy, database, whole(&asked["planet"]), name(&asked["owner"]), fleet);
        tally.text(index, "conflict", &met.to_string(), &flag(&asked["met"]).to_string());
        for (fleet, expected) in galaxy.fleets.iter().zip(list(&asked["hidden"])) {
            tally.text(index, "hidden", &hidden(galaxy, database, fleet).to_string(), &flag(expected).to_string());
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(case, &database);
        for each in list(&case["steps"]) {
            step(&mut galaxy, &database, each, tally, index);
        }
        for expected in list(&case["effects"]) {
            let effects = galaxy.effects.effects(&database, kind(&database, text(&expected["name"])));
            tally.text(index, "effects stealth", &effects.stealth.to_string(), &flag(&expected["stealth"]).to_string());
            tally.text(index, "effects company", &effects.company.to_string(), &flag(&expected["company"]).to_string());
            tally.text(index, "cloaks", &effects.cloaks.len().to_string(), &whole(&expected["cloaks"]).to_string());
            let members: Vec<&str> =
                effects.members.iter().map(|&member| database.types.at(member).expect("a type").name()).collect();
            let expected_members: Vec<&str> = list(&expected["members"]).iter().map(text).collect();
            tally.text(index, "members", &members.join(","), &expected_members.join(","));
            let spies: Vec<String> = effects.spies.iter().map(|spy| format!("{}:{:?}", spy.mask, spy.range)).collect();
            let expected_spies: Vec<String> = list(&expected["spies"])
                .iter()
                .map(|spy| format!("{}:{:?}", whole(&spy[0]), number(&spy[1])))
                .collect();
            tally.text(index, "spies", &spies.join(","), &expected_spies.join(","));
        }
    }
}
