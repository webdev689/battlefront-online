//! The starting galaxy (`reference/galaxy/start.mjs`): the galaxy a random campaign starts with, then forces placed,
//! fleets moved, ids, names, technology and humans, and the galaxy after.

use galaxy::{
    GalacticUnit, Galaxy, UnitPlace, is_human_faction, name_galactic_units, place_starting_force, replace_first_fleet,
    set_tech_level, stamp_ids, starting_galaxy,
};
use game::{Random, UnitNames};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, text};
use crate::cases::{Tally, flag, list, number, whole};

fn type_name(database: &Database, kind: usize) -> Value {
    json!(database.types.at(kind).expect("a type").name())
}

fn encoded(value: f64) -> Value {
    if value.is_nan() {
        json!("NaN")
    } else if value == f64::INFINITY {
        json!("Infinity")
    } else if value == f64::NEG_INFINITY {
        json!("-Infinity")
    } else if value == 0.0 && value.is_sign_negative() {
        json!("-0")
    } else {
        json!(value)
    }
}

fn unit(database: &Database, unit: &GalacticUnit) -> Value {
    let unit_name = match &unit.unit_name {
        None => json!("unnamed"),
        Some(named) => json!(named),
    };
    json!([
        type_name(database, unit.kind),
        unit.carries.map(|kind| type_name(database, kind)),
        unit.owner,
        unit.group,
        unit.id,
        unit.dead,
        unit_name
    ])
}

fn dump(database: &Database, data: &CampaignData, galaxy: &Galaxy) -> Value {
    let units = |list: &[GalacticUnit]| list.iter().map(|each| unit(database, each)).collect::<Vec<_>>();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            let forces: Vec<Value> =
                planet.forces.iter().map(|(faction, kind)| json!([faction, type_name(database, *kind)])).collect();
            json!([
                planet.name,
                planet.index,
                planet.pos.map(encoded),
                planet.background,
                planet.selectable,
                planet.owner,
                forces,
                planet.current_corruption,
                planet.station.map(|kind| type_name(database, kind)),
                planet.station_owner,
                encoded(planet.space_level),
                units(&planet.ground_structures),
                units(&planet.orbital_structures),
                units(&planet.garrison),
                planet.special_production,
                encoded(planet.radius),
                planet.fleet_seq
            ])
        })
        .collect();
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| json!([fleet.owner, fleet.planet, fleet.slot, fleet.dest, units(&fleet.units), fleet.id]))
        .collect();
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| {
            json!([
                player.faction,
                player.ai,
                encoded(player.credits),
                encoded(player.tech),
                encoded(player.max_tech),
                player.home,
                player.unlocked_types,
                player.tech_unlocked
            ])
        })
        .collect();
    let routes: Vec<Value> = galaxy
        .routes
        .iter()
        .map(|route| json!([data.routes.at(route.kind).expect("a route").name(), route.a, route.b]))
        .collect();
    let links: Vec<Value> = galaxy
        .links
        .iter()
        .map(|links| {
            links.iter().map(|link| json!([link.to, link.route, encoded(link.cost)])).collect::<Vec<_>>().into()
        })
        .collect();
    json!({ "planets": planets, "fleets": fleets, "players": players, "routes": routes, "links": links,
        "active": galaxy.active, "autoReveal": galaxy.auto_reveal, "aiPathfinders": galaxy.ai_pathfinders, "nextId": galaxy.next_id })
}

/// Two dumps compared part by part, numbers written as JavaScript writes them.
fn same(tally: &mut Tally, index: usize, what: &str, port: &Value, expected: &Value) {
    for key in ["planets", "fleets", "players", "routes", "links", "active", "autoReveal", "aiPathfinders", "nextId"] {
        let normal = |value: &Value| serde_json::to_string(&normalised(value)).expect("written");
        tally.text(index, &format!("{what} {key}"), &normal(&port[key]), &normal(&expected[key]));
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

fn place_of(place: Option<UnitPlace>) -> Value {
    match place {
        None => Value::Null,
        Some(UnitPlace::Fleet { fleet, unit }) => json!(["fleet", fleet, unit]),
        Some(UnitPlace::Garrison { planet, unit }) => json!(["garrison", planet, unit]),
        Some(UnitPlace::GroundStructure { planet, unit }) => json!(["groundStructures", planet, unit]),
        Some(UnitPlace::OrbitalStructure { planet, unit }) => json!(["orbitalStructures", planet, unit]),
    }
}

fn step(
    galaxy: &mut Galaxy,
    database: &Database,
    names: &mut UnitNames,
    step: &Value,
    tally: &mut Tally,
    index: usize,
) {
    let answer = &step["answer"];
    let normal = |value: &Value| serde_json::to_string(&normalised(value)).expect("written");
    match text(&step["op"]) {
        "place" => {
            let kind = database.object_type(text(&step["type"])).expect("a type").place();
            let mut entered = Vec::new();
            let placed = place_starting_force(
                galaxy,
                database,
                (whole(&step["planet"]), Some(text(&step["owner"])), kind),
                &mut entered,
            );
            tally.text(index, "placed", &normal(&place_of(placed)), &normal(&answer[0]));
            let entries: Vec<Value> = entered
                .iter()
                .map(|entry| {
                    json!([
                        entry.planet,
                        entry.owner,
                        entry.units.iter().map(|unit| type_name(database, unit.kind)).collect::<Vec<_>>()
                    ])
                })
                .collect();
            tally.text(index, "entered", &normal(&json!(entries)), &normal(&answer[1]));
        }
        "replace" => {
            let moved = replace_first_fleet(galaxy, whole(&step["planet"]));
            tally.text(index, "replaced", &normal(&json!(moved)), &normal(answer));
        }
        "stamp" => {
            if !step["seeded"].is_null() {
                let seeded = number(&step["seeded"]);
                galaxy.fleets[0].id = (seeded.fract() == 0.0 && seeded >= 0.0).then_some(seeded as u32);
            }
            stamp_ids(galaxy);
        }
        "name" => name_galactic_units(galaxy, database, names),
        "muster" => {
            let kind = database.object_type("Troops").expect("a type").place();
            for _ in 0..10 {
                place_starting_force(
                    galaxy,
                    database,
                    (whole(&step["planet"]), Some(text(&step["owner"])), kind),
                    &mut Vec::new(),
                );
            }
        }
        "kill" => {
            let (at, unit) = (number(&step["at"]) as i64, whole(&step["index"]));
            match usize::try_from(at) {
                Ok(fleet) => galaxy.fleets[fleet].units[unit].dead = true,
                Err(_) => galaxy.planets[usize::try_from(-1 - at).expect("a planet")].garrison[unit].dead = true,
            }
        }
        "none" => {}
        "tech" => {
            let level =
                set_tech_level(galaxy, database, text(&step["owner"]), number(&step["level"]), flag(&step["unlock"]));
            let expected =
                if answer.as_str() == Some("none") { "none".to_owned() } else { format!("{:?}", number(answer)) };
            tally.text(
                index,
                "tech",
                &level.map_or_else(|| "none".to_owned(), |level| format!("{level:?}")),
                &expected,
            );
        }
        _ => {
            galaxy.humans = (!step["humans"].is_null())
                .then(|| list(&step["humans"]).iter().map(|faction| text(faction).to_owned()).collect());
            let human = is_human_faction(galaxy, text(&step["faction"]));
            tally.text(index, "human", &human.to_string(), &flag(answer).to_string());
        }
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let texts = &case["texts"];
        let database = database(texts);
        let bytes = |text: &str| -> Vec<u8> {
            text.chars().map(|character| u8::try_from(character).expect("windows-1252")).collect()
        };
        let read = |path: &str| texts.get(path).map(|text| bytes(self::text(text)));
        let data = CampaignData::load(&read);
        let tuples = database.constants().tuples("ShipNameTextFiles");
        let mut names = UnitNames::new(&tuples, |file| {
            let text = read(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
            text.split('\n')
                .map(|line| js::trim(line.strip_suffix('\r').unwrap_or(line)).to_owned())
                .filter(|line| !line.is_empty())
                .collect()
        });
        let campaign = data.campaigns.place("MAIN").expect("a campaign");
        let mut galaxy = starting_galaxy(&database, &data, campaign);
        galaxy.random = Random::seeded(u32::try_from(whole(&case["seed"])).expect("a seed"));
        same(tally, index, "start", &dump(&database, &data, &galaxy), &case["start"]);
        for each in list(&case["steps"]) {
            step(&mut galaxy, &database, &mut names, each, tally, index);
        }
        same(tally, index, "end", &dump(&database, &data, &galaxy), &case["end"]);
    }
}
