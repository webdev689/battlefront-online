//! The AI's network of routes (`reference/ai/network.mjs`): each side's network, rows and paths, as time passes and
//! fleets and planets change.

use ai::{GalacticForces, GalacticNetwork, Seen};
use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, Route, key};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use crate::cases::{Tally, flag, list, number, whole};
use crate::galaxy::{database, encoded, name, owned, same, text};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).map(|kind| kind.place()).expect("a type")
}

fn galaxy(held: &Value, database: &Database, campaign: &CampaignData) -> Galaxy {
    let planets = list(&held["planets"]).iter().enumerate().map(|(index, planet)| {
        let pos = list(&planet["pos"]).iter().map(number).collect::<Vec<_>>();
        Planet {
            index,
            kind: kind(database, text(&planet["type"])),
            pos: [pos[0], pos[1], pos[2]],
            background: flag(&planet["background"]),
            destroyed: flag(&planet["destroyed"]),
            restricted: flag(&planet["restricted"]),
            revealed: flag(&planet["revealed"]),
            owner: owned(&planet["owner"]),
            station: name(&planet["station"]).map(|station| kind(database, station)),
            station_owner: owned(&planet["stationOwner"]),
            ..Planet::default()
        }
    });
    let routes = list(&held["routes"]).iter().map(|route| Route {
        kind: campaign.routes.place(text(&route["name"])).expect("a route"),
        a: whole(&route["a"]),
        b: whole(&route["b"]),
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        units: list(&fleet["units"])
            .iter()
            .map(|unit| {
                let unit = list(unit);
                GalacticUnit { kind: kind(database, text(&unit[0])), dead: flag(&unit[1]), ..GalacticUnit::default() }
            })
            .collect(),
        ..Fleet::default()
    });
    Galaxy {
        planets: planets.collect(),
        routes: routes.collect(),
        fleets: fleets.collect(),
        humans: flag(&held["humans"]).then(|| vec!["EMPIRE".to_owned()]),
        auto_reveal: held["autoReveal"].as_bool(),
        ..Galaxy::default()
    }
}

fn change(galaxy: &mut Galaxy, change: &Value) {
    galaxy.time += number(&change["time"]);
    if let Some(moved) = change.get("fleet") {
        let moved = list(moved);
        let fleet = &mut galaxy.fleets[whole(&moved[0])];
        fleet.planet = number(&moved[1]) as i64;
        if flag(&moved[2]) {
            fleet.units.iter_mut().for_each(|unit| unit.dead = true);
        }
    }
    if let Some(planet) = change.get("restricted") {
        let planet = &mut galaxy.planets[whole(planet)];
        planet.restricted = !planet.restricted;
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
        let controllers: Vec<&str> = list(&case["galaxy"]["controllers"]).iter().map(text).collect();
        let mut network = GalacticNetwork::default();
        for step in list(&case["steps"]) {
            change(&mut galaxy, &step["change"]);
            let forces = GalacticForces::new(&database, &galaxy);
            let seen = Seen { database: &database, campaign: &campaign, galaxy: &galaxy, forces: &forces };
            let ask = &step["ask"];
            if let Some(faction) = ask.get("matrix") {
                let matrix = network.matrix(seen, text(faction));
                let (time, usable, weight, lengths) =
                    (matrix.time, matrix.usable.clone(), matrix.weight.clone(), matrix.lengths.clone());
                let row = matrix.row(whole(&ask["row"]));
                let usable: Vec<u8> = usable.into_iter().map(u8::from).collect();
                let port = json!([encoded(time), usable, weight, lengths, row.cost, row.previous]);
                same(tally, index, "matrix", &port, &ask["answer"]);
            } else {
                let owner = key(name(&ask["path"]));
                let controller = controllers.iter().find(|faction| key(Some(faction)) == owner).copied();
                let point = |field: &str| (!ask[field].is_null()).then(|| whole(&ask[field]));
                let port = network.path(seen, controller, point("from"), point("to"));
                same(tally, index, "path", &json!(port), &ask["answer"]);
            }
        }
    }
}
