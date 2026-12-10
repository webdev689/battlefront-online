//! Selling (`reference/galaxy/sell.mjs`): units located, asked about and sold, on a random galaxy.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, Player, UnitPlace, can_sell, is_hero, locate_record, sell_price,
    sell_record,
};
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, name, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let unit = |held: &Value| GalacticUnit {
        kind: kind(text(&held["type"])),
        carries: name(&held["carries"]).map(kind),
        owner: owned(&held["owner"]),
        dead: flag(&held["dead"]),
        ..GalacticUnit::default()
    };
    let units = |value: &Value| list(value).iter().map(unit).collect::<Vec<_>>();
    let planets = list(&held["planets"]).iter().map(|planet| Planet {
        index: whole(&planet["index"]),
        kind: kind("Moon"),
        owner: owned(&planet["owner"]),
        garrison: units(&planet["garrison"]),
        ground_structures: units(&planet["ground"]),
        orbital_structures: units(&planet["orbital"]),
        ..Planet::default()
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| {
        let at = whole(&fleet["planet"]);
        let leg = flag(&fleet["leg"]).then(|| Leg { a: at, b: 0, ..Leg::default() });
        Fleet {
            owner: owned(&fleet["owner"]),
            planet: if leg.is_some() { -1 } else { i64::try_from(at).expect("a planet") },
            leg,
            units: units(&fleet["units"]),
            ..Fleet::default()
        }
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        ..Player::default()
    });
    Galaxy { planets: planets.collect(), fleets: fleets.collect(), players: players.collect(), ..Galaxy::default() }
}

fn place(held: &Value) -> UnitPlace {
    let (at, unit) = (whole(&held[1]), whole(&held[2]));
    match text(&held[0]) {
        "fleet" => UnitPlace::Fleet { fleet: at, unit },
        "garrison" => UnitPlace::Garrison { planet: at, unit },
        "ground" => UnitPlace::GroundStructure { planet: at, unit },
        _ => UnitPlace::OrbitalStructure { planet: at, unit },
    }
}

fn dump(database: &Database, galaxy: &Galaxy) -> Value {
    let names = |units: &[GalacticUnit]| {
        units.iter().map(|unit| database.types.at(unit.kind).map(|kind| kind.name().to_owned())).collect::<Vec<_>>()
    };
    let fleets: Vec<Value> = galaxy.fleets.iter().map(|fleet| json!([fleet.owner, names(&fleet.units)])).collect();
    let planets: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!([names(&planet.garrison), names(&planet.ground_structures), names(&planet.orbital_structures)])
        })
        .collect();
    let credits: Vec<Value> = galaxy.players.iter().map(|player| encoded(player.credits)).collect();
    json!({ "fleets": fleets, "planets": planets, "credits": credits })
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        for step in list(&case["steps"]) {
            let at = place(&step["place"]);
            let faction = owned(&step["faction"]);
            let faction = faction.as_deref();
            match text(&step["op"]) {
                "locate" => {
                    let (owner, fleet, planet) = locate_record(&galaxy, at).expect("a unit");
                    same(tally, index, "locate", &json!([owner, fleet, planet]), &step["answer"]);
                }
                "ask" => {
                    let unit = galaxy.unit(at);
                    let port = json!([
                        can_sell(&galaxy, &database, at, faction),
                        is_hero(&database, unit),
                        encoded(sell_price(&database, unit))
                    ]);
                    same(tally, index, "ask", &port, &step["answer"]);
                }
                _ => {
                    let sold = sell_record(&mut galaxy, &database, at, faction);
                    same(tally, index, "sell", &encoded(sold), &step["answer"]);
                    same(tally, index, "sell after", &dump(&database, &galaxy), &step["after"]);
                }
            }
        }
    }
}
