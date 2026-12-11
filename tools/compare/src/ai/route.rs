//! How the AI's fleets may move (`reference/ai/route.mjs`): statuses by name, hostile planets, what entering a planet
//! costs, first hops held back and the planets reachable for a plan.

use ai::{AiRoute, hostile_place, reach_list, status_of};
use galaxy::{AiRoutes, Fleet, GalacticUnit, Galaxy, Intel, Link, Planet, Visibility};
use serde_json::{Value, json};

use crate::cases::{Tally, flag, list, number, whole};
use crate::galaxy::{database, encoded, name, owned, same};

fn galaxy(held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().enumerate().map(|(index, planet)| Planet {
        index,
        owner: owned(&planet["owner"]),
        background: flag(&planet["background"]),
        destroyed: flag(&planet["destroyed"]),
        restricted: flag(&planet["restricted"]),
        revealed: flag(&planet["revealed"]),
        space_level: number(&planet["spaceLevel"]),
        station: flag(&planet["station"]).then_some(0),
        station_owner: owned(&planet["stationOwner"]),
        political_owner: owned(&planet["politicalOwner"]).filter(|owner| owner != "unset"),
        political_value: (!planet["politicalValue"].is_null()).then(|| number(&planet["politicalValue"])),
        current_corruption: (!planet["currentCorruption"].is_null())
            .then(|| number(&planet["currentCorruption"]) as i32),
        ..Planet::default()
    });
    let links = list(&held["links"])
        .iter()
        .map(|links| list(links).iter().map(|to| Link { to: whole(to), ..Link::default() }).collect::<Vec<_>>());
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        leg: flag(&fleet["leg"]).then(Default::default),
        units: list(&fleet["units"])
            .iter()
            .map(|unit| {
                let unit = list(unit);
                GalacticUnit { dead: flag(&unit[0]), stealth: unit[1].as_bool(), ..GalacticUnit::default() }
            })
            .collect(),
        ..Fleet::default()
    });
    let visibility = (!held["visibility"].is_null()).then(|| Visibility {
        planets: list(&held["visibility"])
            .iter()
            .map(|seen| seen.as_bool().map(|discovered| Intel { discovered, ..Intel::default() }))
            .collect(),
        ..Visibility::default()
    });
    Galaxy {
        planets: planets.collect(),
        links: links.collect(),
        fleets: fleets.collect(),
        humans: flag(&held["humans"]).then(|| vec!["EMPIRE".to_owned()]),
        auto_reveal: held["autoReveal"].as_bool(),
        visibility,
        ..Galaxy::default()
    }
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let galaxy = galaxy(&case["galaxy"]);
        let routes = AiRoute { database: &database };
        for step in list(&case["steps"]) {
            let answer = &step["answer"];
            let status = || number(&step["status"]) as i32;
            if let Some(mode) = step
                .get("status")
                .filter(|_| step.get("penalty").is_none() && step.get("hop").is_none() && step.get("reach").is_none())
            {
                same(tally, index, "status", &json!(status_of(name(mode))), answer);
            } else if let Some(planet) = step.get("hostile") {
                let port = hostile_place(&galaxy, &database, whole(planet), name(&step["mover"]));
                same(tally, index, "hostile", &json!(port), answer);
            } else if let Some(fleet) = step.get("penalty") {
                let entering = (whole(&step["planet"]), flag(&step["target"]), whole(&step["from"]));
                let port = routes.penalty(&galaxy, whole(fleet), status(), entering);
                same(tally, index, "penalty", &port.map_or(Value::Null, encoded), answer);
            } else if let Some(hop) = step.get("hop") {
                let port = routes.hop_blocked(
                    &galaxy,
                    whole(&step["fleet"]),
                    (whole(hop), whole(&step["destination"])),
                    status(),
                );
                same(tally, index, "hop blocked", &json!(port), answer);
            } else {
                let port = reach_list(&galaxy, &database, name(&step["mover"]), whole(&step["reach"]), status());
                same(tally, index, "reach", &json!(port), answer);
            }
        }
    }
}
