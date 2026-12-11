//! The galactic ability slot a unit offers (`reference/galaxy/slots.mjs`), and whether it is a hero.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, PanelSide, Planet, Player, SlotContext, UnitPlace, black_market_items, is_hero,
    set_ability_override, slot_for,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    let named = kind(database, text(&held["type"]));
    let carried = flag(&held["carried"]);
    GalacticUnit {
        kind: if carried { kind(database, "Ship") } else { named },
        carries: carried.then_some(named),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().enumerate().map(|(index, planet)| Planet {
        index,
        name: format!("P{index}"),
        kind: kind(database, "World"),
        owner: owned(&planet["owner"]),
        political_owner: owned(&planet["politicalOwner"]),
        political_target_owner: owned(&planet["politicalTargetOwner"]),
        background: flag(&planet["background"]),
        destroyed: flag(&planet["destroyed"]),
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        pos: [index as f64, 0.0, 0.0],
        #[expect(clippy::cast_possible_truncation, reason = "a kind of corruption")]
        current_corruption: super::optional(&planet["corruption"]).map(|value| value as i32),
        credit_siphon_owner: owned(&planet["siphon"]),
        abilities_restricted: flag(&planet["abilities"]),
        market_restricted: flag(&planet["market"]),
        sabotage_restricted: flag(&planet["sabotage"]),
        corruption_restricted: flag(&planet["corruptionRestricted"]),
        garrison: list(&planet["garrison"]).iter().map(|held| unit(database, held)).collect(),
        ..Planet::default()
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: i64::try_from(whole(&fleet["planet"])).expect("a planet"),
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"]).iter().map(|held| unit(database, held)).collect(),
        ..Fleet::default()
    });
    let switches: Vec<(usize, String, String, bool)> = list(&held["players"])
        .iter()
        .enumerate()
        .flat_map(|(at, player)| {
            list(&player["overrides"])
                .iter()
                .map(move |row| (at, text(&row[0]).to_owned(), text(&row[1]).to_owned(), flag(&row[2])))
        })
        .collect();
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        black_market: list(&player["blackMarket"]).iter().map(|name| text(name).to_owned()).collect(),
        ..Player::default()
    });
    let mut galaxy = Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        active: "Rebel".to_owned(),
        sabotage_off: flag(&held["sabotageOff"]),
        ..Galaxy::default()
    };
    for (at, kind, ability, disabled) in switches {
        set_ability_override(&mut galaxy, Some(at), &kind, &ability, disabled);
    }
    galaxy
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let items = black_market_items(Some(text(&case["items"]).as_bytes()));
        let galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            let held = &step["place"];
            let place = if text(&held[0]) == "fleet" {
                UnitPlace::Fleet { fleet: whole(&held[1]), unit: whole(&held[2]) }
            } else {
                UnitPlace::Garrison { planet: whole(&held[1]), unit: whole(&held[2]) }
            };
            let mut record = galaxy.unit(place).clone();
            record.contested_space_ignored = flag(&step["ignore"]);
            let side = match text(&step["side"]) {
                "ai" => PanelSide::Ai,
                "local" => PanelSide::Local,
                _ => PanelSide::Remote,
            };
            let context = SlotContext { side, items: Some(&items), can_neutralize: step["neutralize"].as_bool() };
            let owner = owned(&step["owner"]);
            let slot = slot_for(&galaxy, &database, (&record, owner.as_deref(), whole(&step["p"])), &context);
            let answer = slot.map_or(Value::Null, |slot| json!([slot.code, slot.text]));
            same(tally, index, "slot", &answer, &step["answer"]);
            same(tally, index, "hero", &json!(is_hero(&database, &record)), &step["hero"]);
        }
    }
}
