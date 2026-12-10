//! Politics (`reference/galaxy/politics.mjs`): random steps on a random galaxy, and the galaxy after.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, PoliticalEffect, Presence, Production, ProductionItem, Route,
    TacticalStructure, add_political_effect, change_controller, faction_political_max, political_goal,
    political_groups, presence_controller, step_politics,
};
use serde_json::Value;
use xml::{CampaignData, Database};

use super::{database, name, text};
use crate::cases::{Tally, flag, list, number, whole};

const BY: [(&str, Presence); 8] = [
    ("base", Presence::Base),
    ("troops", Presence::Troops),
    ("starbase", Presence::Starbase),
    ("production", Presence::Production),
    ("orbit", Presence::Orbit),
    ("residual", Presence::Residual),
    ("leaning", Presence::Leaning),
    ("neutral", Presence::Neutral),
];

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

fn owned(value: &Value) -> Option<String> {
    name(value).map(str::to_owned)
}

fn optional(value: &Value) -> Option<f64> {
    (!value.is_null()).then(|| number(value))
}

fn unit(database: &Database, held: &Value) -> GalacticUnit {
    GalacticUnit {
        kind: kind(database, text(&held["type"])),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        carries: name(&held["carries"]).map(|carried| kind(database, carried)),
        ..GalacticUnit::default()
    }
}

fn units(database: &Database, value: &Value) -> Vec<GalacticUnit> {
    list(value).iter().map(|held| unit(database, held)).collect()
}

fn planet(database: &Database, index: usize, held: &Value) -> Planet {
    let queue = |at: usize| {
        let item = |owner: &Value| ProductionItem { owner: owned(owner), ..ProductionItem::default() };
        list(&held["production"][at]).iter().map(item).collect()
    };
    let effect = |effect: &Value| PoliticalEffect {
        group: number(&effect["group"]) as i32,
        value: number(&effect["value"]),
        until: number(&effect["until"]),
        source: text(&effect["source"]).to_owned(),
    };
    let tactical = |unit: &Value| TacticalStructure { owner: owned(&unit["owner"]), ..TacticalStructure::default() };
    Planet {
        kind: kind(database, text(&held["type"])),
        index,
        owner: owned(&held["owner"]),
        destroyed: flag(&held["destroyed"]),
        background: flag(&held["background"]),
        station: flag(&held["station"]).then(|| kind(database, "Plain")),
        station_owner: owned(&held["stationOwner"]),
        space_level: number(&held["spaceLevel"]),
        production: Production { space: queue(0), ground: queue(1) },
        ground_structures: units(database, &held["ground"]),
        orbital_structures: units(database, &held["orbital"]),
        garrison: units(database, &held["garrison"]),
        political_effects: list(&held["effects"]).iter().map(effect).collect(),
        political_protected: flag(&held["protected"]),
        tactical_structures: list(&held["tactical"]).iter().map(tactical).collect(),
        political_value: optional(&held["value"]),
        political_checked: optional(&held["checked"]),
        political_target: optional(&held["target"]),
        political_rate: optional(&held["rate"]),
        stat_political: optional(&held["stat"]),
        political_owner: owned(&held["politicalOwner"]),
        ..Planet::default()
    }
}

fn galaxy(held: &Value, database: &Database, campaign: &CampaignData) -> Galaxy {
    let routes = list(&held["routes"]).iter().filter_map(|route| {
        let kind = campaign.routes.place(text(&route["name"]))?;
        Some(Route { kind, a: whole(&route["a"]), b: whole(&route["b"]) })
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: units(database, &fleet["units"]),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        capture_rewards: list(&player["rewards"]).iter().map(|name| text(name).to_owned()).collect(),
        ..Player::default()
    });
    Galaxy {
        planets: list(&held["planets"]).iter().enumerate().map(|(index, held)| planet(database, index, held)).collect(),
        routes: routes.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        time: number(&held["time"]),
        ..Galaxy::default()
    }
}

fn orbit_at(galaxy: &Galaxy, planet: usize) -> Vec<usize> {
    let here = |fleet: &&Fleet| fleet.leg.is_none() && fleet.planet == planet as i64 && !fleet.units.is_empty();
    galaxy.fleets.iter().enumerate().filter(|(_, fleet)| here(fleet)).map(|(place, _)| place).collect()
}

fn by_name(by: Presence) -> &'static str {
    BY.iter().find(|(_, presence)| *presence == by).map(|(name, _)| *name).expect("every presence is named")
}

fn shown(value: Option<&str>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| format!("{value:?}"))
}

fn number_or_none(value: Option<f64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| format!("{value:?}"))
}

fn expected_number(value: &Value) -> String {
    if value.is_null() { "none".to_owned() } else { format!("{:?}", number(value)) }
}

fn step(galaxy: &mut Galaxy, data: (&Database, &CampaignData), step: &Value, tally: &mut Tally, index: usize) {
    let database = data.0;
    let answer = &step["answer"];
    let planet = step.get("planet").map(whole);
    match text(&step["op"]) {
        "claim" => {
            let planet = planet.expect("a planet");
            let claim = presence_controller(galaxy, database, &galaxy.planets[planet], &orbit_at(galaxy, planet));
            tally.text(index, "claim owner", &shown(claim.owner.as_deref()), &shown(name(&answer[0])));
            tally.text(index, "claim by", by_name(claim.by), text(&answer[1]));
        }
        "goal" => {
            let planet = planet.expect("a planet");
            let by = name(&step["by"]).map(|by| BY.iter().find(|(named, _)| *named == by).expect("a presence").1);
            let goal = political_goal(galaxy, data, planet, &orbit_at(galaxy, planet), by);
            tally.number(index, "goal target", goal.target, number(&answer[0]));
            tally.number(index, "goal rate", goal.rate, number(&answer[1]));
            tally.text(index, "goal protect", &goal.protect.to_string(), &flag(&answer[2]).to_string());
        }
        "groups" => {
            let planet = planet.expect("a planet");
            let groups = political_groups(galaxy, database, planet, &orbit_at(galaxy, planet));
            let port: Vec<String> = groups.iter().map(|(group, value)| format!("{group}={value:?}")).collect();
            let expected: Vec<String> =
                list(answer).iter().map(|row| format!("{}={:?}", number(&row[0]), number(&row[1]))).collect();
            tally.text(index, "groups", &port.join(","), &expected.join(","));
        }
        "effect" => {
            let object = database.object_type(text(&step["type"])).expect("a type");
            let abilities: Vec<_> = object.sub("Abilities").iter().flat_map(|block| &block.children).collect();
            let ability = abilities[whole(&step["ability"])];
            let actor = name(&step["actor"]).map(|actor| kind(database, actor));
            let group = (number(&step["group"]) as i32, number(&step["sign"]));
            let added = add_political_effect(galaxy, database, planet.expect("a planet"), ability, actor, group);
            tally.text(index, "effect added", &added.to_string(), &flag(answer).to_string());
        }
        "change" => {
            let handover = change_controller(
                galaxy,
                database,
                planet.expect("a planet"),
                text(&step["faction"]),
                flag(&step["withGalaxy"]),
            );
            tally.text(index, "change old", &shown(handover.old.as_deref()), &shown(name(answer)));
        }
        "max" => {
            let object = database.types.at(galaxy.planets[planet.expect("a planet")].kind).expect("a type");
            tally.number(index, "max", faction_political_max(&object, name(&step["owner"])), number(answer));
        }
        "time" => galaxy.time += number(&step["seconds"]),
        "step" => {
            galaxy.time = number(&step["time"]);
            let captured = step_politics(galaxy, data, number(&step["seconds"]));
            let port: Vec<String> = captured
                .iter()
                .map(|capture| format!("{}:{}:{}", capture.planet, shown(capture.old.as_deref()), by_name(capture.by)))
                .collect();
            let expected: Vec<String> = list(answer)
                .iter()
                .map(|row| format!("{}:{}:{}", whole(&row[0]), shown(name(&row[1])), text(&row[2])))
                .collect();
            tally.text(index, "captured", &port.join(","), &expected.join(","));
        }
        _ => {}
    }
}

fn end(galaxy: &Galaxy, expected: &Value, tally: &mut Tally, index: usize) {
    for (planet, row) in galaxy.planets.iter().zip(list(&expected["planets"])) {
        tally.text(index, "owner", &shown(planet.owner.as_deref()), &shown(name(&row[0])));
        tally.text(index, "value", &number_or_none(planet.political_value), &expected_number(&row[1]));
        tally.text(index, "target", &number_or_none(planet.political_target), &expected_number(&row[2]));
        tally.text(index, "rate", &number_or_none(planet.political_rate), &expected_number(&row[3]));
        tally.text(index, "protected", &planet.political_protected.to_string(), &flag(&row[4]).to_string());
        tally.text(index, "checked", &number_or_none(planet.political_checked), &expected_number(&row[5]));
        let effects: Vec<String> = planet
            .political_effects
            .iter()
            .map(|effect| format!("{}:{:?}:{:?}:{}", effect.group, effect.value, effect.until, effect.source))
            .collect();
        let expected_effects: Vec<String> = list(&row[6])
            .iter()
            .map(|effect| {
                format!("{}:{:?}:{:?}:{}", number(&effect[0]), number(&effect[1]), number(&effect[2]), text(&effect[3]))
            })
            .collect();
        tally.text(index, "effects", &effects.join(","), &expected_effects.join(","));
        tally.text(index, "political owner", &shown(planet.political_owner.as_deref()), &shown(name(&row[7])));
        tally.text(index, "tactical", &planet.tactical_structures.len().to_string(), &whole(&row[8]).to_string());
    }
    for (player, row) in galaxy.players.iter().zip(list(&expected["players"])) {
        tally.number(index, "credits", player.credits, number(&row[0]));
        let rewards: Vec<&str> = list(&row[1]).iter().map(text).collect();
        tally.text(index, "rewards", &player.capture_rewards.join(","), &rewards.join(","));
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let texts = &case["texts"];
        let database = database(texts);
        let bytes = |text: &str| -> Vec<u8> {
            text.chars().map(|character| u8::try_from(character).expect("windows-1252")).collect()
        };
        let campaign = CampaignData::load(&|path| texts.get(path).map(|text| bytes(self::text(text))));
        let mut galaxy = galaxy(&case["galaxy"], &database, &campaign);
        for each in list(&case["steps"]) {
            step(&mut galaxy, (&database, &campaign), each, tally, index);
        }
        end(&galaxy, &case["end"], tally, index);
    }
}
