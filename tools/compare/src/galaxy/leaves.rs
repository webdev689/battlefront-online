//! The galaxy's leaves (`reference/galaxy/leaves.mjs`): planets' values, game speeds, owners changed and story
//! switches of abilities.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Planet, Player, UnitPlace, ability_enabled, change_galactic_owner,
    planet_credit_value, planet_max_ground_slots, planet_max_starbase, planet_politics, set_ability_override,
    ship_owner, strategic_index_of, strategic_multiplier,
};
use serde_json::Value;
use xml::Database;

use super::{database, name, text};
use crate::cases::{Tally, flag, list, number, whole};

fn shown(owner: Option<&str>) -> String {
    owner.map_or_else(|| "none".to_owned(), |owner| format!("{owner:?}"))
}

fn planets(case: &Value, database: &Database, tally: &mut Tally, index: usize) {
    for (at, (planet, answers)) in list(&case["planets"]).iter().zip(list(&case["planetAnswers"])).enumerate() {
        let kind = database.object_type(&format!("Planet{at}")).map(|kind| kind.place()).expect("a planet type");
        let set = list(&planet["given"]);
        let field = |at: usize, name: &str| flag(&set[at]).then(|| number(&planet[name]));
        let planet = Planet {
            kind,
            stat_credit_value: field(0, "statCreditValue"),
            stat_political: field(1, "statPolitical"),
            stat_max_starbase: field(2, "statMaxStarbase"),
            structure_slots: field(3, "structureSlots"),
            ..Planet::default()
        };
        let answers = list(answers);
        let fallback = number(&answers[4]);
        let (starbase, slots) = if fallback.is_nan() { (5.0, 3.0) } else { (fallback, fallback) };
        tally.number(index, "credit value", planet_credit_value(database, &planet), number(&answers[0]));
        tally.number(index, "politics", planet_politics(database, &planet), number(&answers[1]));
        tally.number(index, "max starbase", planet_max_starbase(database, &planet, starbase), number(&answers[2]));
        tally.number(index, "ground slots", planet_max_ground_slots(database, &planet, slots), number(&answers[3]));
    }
}

fn speeds(case: &Value, tally: &mut Tally, index: usize) {
    for (at, multiplier) in list(&case["speedAnswers"]["multipliers"]).iter().enumerate() {
        tally.number(index, "multiplier", strategic_multiplier(at), number(multiplier));
    }
    for (speed, nearest) in list(&case["speeds"]).iter().zip(list(&case["speedAnswers"]["nearest"])) {
        tally.text(index, "nearest", &strategic_index_of(number(speed)).to_string(), &whole(nearest).to_string());
    }
}

fn owners(case: &Value, database: &Database, tally: &mut Tally, index: usize) {
    let ship = database.object_type("Ship").map(|kind| kind.place()).expect("a ship type");
    let unit =
        |owner: &Value| GalacticUnit { kind: ship, owner: name(owner).map(str::to_owned), ..GalacticUnit::default() };
    let start = &case["start"];
    let fleets = list(&start["fleets"]).iter().map(|fleet| Fleet {
        owner: name(&fleet["owner"]).map(str::to_owned),
        units: list(&fleet["units"]).iter().map(unit).collect(),
        ..Fleet::default()
    });
    let mut galaxy = Galaxy { fleets: fleets.collect(), planets: vec![Planet::default()], ..Galaxy::default() };
    galaxy.planets[0].garrison.push(unit(&start["garrison"]));
    for change in list(&case["changes"]) {
        let at = &change["where"];
        let place = if at.get("fleet").is_some() {
            UnitPlace::Fleet { fleet: whole(&at["fleet"]), unit: whole(&at["unit"]) }
        } else {
            UnitPlace::Garrison { planet: 0, unit: 0 }
        };
        let found = change_galactic_owner(&mut galaxy, place, name(&change["to"]));
        let expected = if change["found"].is_null() { "none".to_owned() } else { whole(&change["found"]).to_string() };
        tally.text(index, "fleet of", &found.map_or_else(|| "none".to_owned(), |at| at.to_string()), &expected);
        tally.text(index, "owner", &shown(galaxy.unit(place).owner.as_deref()), &shown(name(&change["owner"])));
        for (fleet, ships) in galaxy.fleets.iter().zip(list(&change["ships"])) {
            for (ship, expected) in fleet.units.iter().zip(list(ships)) {
                tally.text(index, "ship owner", &shown(ship_owner(ship, fleet)), &shown(name(expected)));
            }
        }
    }
}

fn switches(case: &Value, database: &Database, tally: &mut Tally, index: usize) {
    let players =
        list(&case["players"]).iter().map(|faction| Player { faction: text(faction).to_owned(), ..Player::default() });
    let mut galaxy = Galaxy { players: players.collect(), ..Galaxy::default() };
    for step in list(&case["steps"]) {
        if let Some(set) = step.get("set") {
            let player = (!set["player"].is_null()).then(|| whole(&set["player"]));
            let changed = set_ability_override(
                &mut galaxy,
                player,
                text(&set["type"]),
                text(&set["ability"]),
                flag(&set["disabled"]),
            );
            tally.text(index, "switch changed", &changed.to_string(), &flag(&set["changed"]).to_string());
        } else {
            let read = &step["read"];
            let kind = database.object_type(text(&read["type"])).expect("a unit type");
            let abilities: Vec<_> = kind.sub("Abilities").iter().flat_map(|block| &block.children).collect();
            let ability = abilities[whole(&read["ability"])];
            let enabled = ability_enabled(&galaxy, name(&read["owner"]), text(&read["named"]), ability);
            tally.text(index, "enabled", &enabled.to_string(), &flag(&read["enabled"]).to_string());
        }
    }
    tally.text(index, "overridden", &galaxy.ability_overridden.to_string(), &flag(&case["overridden"]).to_string());
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        planets(case, &database, tally, index);
        speeds(case, tally, index);
        owners(case, &database, tally, index);
        switches(case, &database, tally, index);
    }
}
