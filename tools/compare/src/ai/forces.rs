//! The strategic weights (`reference/ai/forces.mjs`): types' categories, power and spawns, factions' own lists and
//! orbits held, each case's steps in the reference's order on one galaxy's caches.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Leg, Planet, faction_related, orbit_blockaded, starting_spawns, strategic_categories,
    strategic_power, tactical_power,
};
use serde_json::{Value, json};

use crate::cases::{Tally, flag, list, number, whole};
use crate::galaxy::{database, encoded, name, owned, same, text};

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let planets = list(&case["planets"]).iter().enumerate();
        let fleets = list(&case["fleets"]).iter().map(|fleet| Fleet {
            planet: number(&fleet["planet"]) as i64,
            leg: flag(&fleet["leg"]).then(Leg::default),
            owner: owned(&fleet["owner"]),
            units: list(&fleet["dead"])
                .iter()
                .map(|dead| GalacticUnit { dead: flag(dead), ..GalacticUnit::default() })
                .collect(),
            ..Fleet::default()
        });
        let galaxy = Galaxy {
            planets: planets
                .map(|(at, owner)| Planet { index: at, owner: owned(owner), ..Planet::default() })
                .collect(),
            fleets: fleets.collect(),
            ..Galaxy::default()
        };
        let cache = &galaxy.strategic;
        let kind = |name: &Value| database.object_type(text(name)).map(|kind| kind.place()).expect("a type");
        for step in list(&case["steps"]) {
            let expected = &step["answer"];
            if !step["categories"].is_null() {
                let port = strategic_categories(&database, cache, kind(&step["categories"]));
                same(tally, index, "categories", &json!(port.into_iter().collect::<Vec<_>>()), expected);
            } else if !step["power"].is_null() {
                let at = kind(&step["power"]);
                let tactical = flag(&step["tactical"]);
                let port =
                    if tactical { tactical_power(&database, cache, at) } else { strategic_power(&database, cache, at) };
                tally.number(index, if tactical { "tactical power" } else { "power" }, port, number(expected));
            } else if !step["spawns"].is_null() {
                let spawns =
                    starting_spawns(&database, kind(&step["spawns"]), number(&step["tech"]), flag(&step["exact"]));
                let named = |at: usize| database.types.at(at).map(|object| object.name().to_owned());
                let port: Vec<Value> =
                    spawns.iter().map(|spawn| json!([named(spawn.kind), encoded(spawn.count)])).collect();
                same(tally, index, "spawns", &json!(port), expected);
            } else if !step["related"].is_null() {
                let owners = list(&step["related"]);
                let port =
                    faction_related(&database, cache, name(&owners[0]), name(&owners[1]), flag(&step["friendly"]));
                tally.text(index, "related", &port.to_string(), &flag(expected).to_string());
            } else {
                let port = orbit_blockaded(&database, &galaxy, whole(&step["blockaded"]));
                tally.text(index, "blockaded", &port.to_string(), &flag(expected).to_string());
            }
        }
    }
}
