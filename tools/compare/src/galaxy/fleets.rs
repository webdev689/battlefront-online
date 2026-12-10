//! Fleets (`reference/galaxy/fleets.mjs`): bribes, routes, retreats, speeds, paths, orders, jumps and arrivals on a
//! random galaxy, and the galaxy after.

use galaxy::{
    Fleet, GalacticUnit, Galaxy, Intel, Link, MoveHooks, MoveOrder, Moved, PathRules, Planet, Player, Route,
    Visibility, arrival_slot, base_speed, bribe_quote, bribe_run, controller_of, find_path, hostile_presence,
    hud_quote, human_penalty, human_reach, hyperspace_speed, leg_factor, order_cost, order_move, pass_by_bribe,
    pull_in, retreat_destination, retreat_fleet, step_fleets,
};
use serde_json::{Value, json};
use xml::{CampaignData, Database};

use super::{database, name, text};
use crate::cases::{Tally, flag, list, number, whole};

fn owned(value: &Value) -> Option<String> {
    name(value).map(str::to_owned)
}

fn optional(value: &Value) -> Option<f64> {
    (!value.is_null()).then(|| number(value))
}

fn encoded(value: f64) -> Value {
    if value.is_nan() {
        json!("NaN")
    } else if value.is_infinite() {
        json!(if value > 0.0 { "Infinity" } else { "-Infinity" })
    } else if value == 0.0 && value.is_sign_negative() {
        json!("-0")
    } else {
        json!(value)
    }
}

fn normalised(value: &Value) -> Value {
    match value {
        Value::Number(number) => number
            .as_f64()
            .filter(|value| value.fract() == 0.0 && value.abs() < 1e15)
            .map_or_else(|| value.clone(), |value| json!(value as i64)),
        Value::Array(items) => Value::Array(items.iter().map(normalised).collect()),
        other => other.clone(),
    }
}

fn same(tally: &mut Tally, index: usize, what: &str, port: &Value, expected: &Value) {
    let normal = |value: &Value| serde_json::to_string(&normalised(value)).expect("written");
    tally.text(index, what, &normal(port), &normal(expected));
}

fn galaxy(held: &Value, database: &Database, campaign: &CampaignData) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let filler = || GalacticUnit { kind: kind("Cruiser"), ..GalacticUnit::default() };
    let planets = list(&held["planets"]).iter().map(|planet| {
        let pos = list(&planet["pos"]).iter().map(number).collect::<Vec<_>>();
        Planet {
            index: whole(&planet["index"]),
            pos: [pos[0], pos[1], pos[2]],
            radius: number(&planet["radius"]),
            owner: owned(&planet["owner"]),
            current_corruption: optional(&planet["corruption"]).map(|value| value as i32),
            station: flag(&planet["station"]).then(|| kind("Cruiser")),
            station_owner: owned(&planet["stationOwner"]),
            space_level: number(&planet["spaceLevel"]),
            political_owner: owned(&planet["politicalOwner"]),
            political_value: optional(&planet["politicalValue"]),
            restricted: flag(&planet["restricted"]),
            destroyed: flag(&planet["destroyed"]),
            background: flag(&planet["background"]),
            garrison: (0..whole(&planet["garrison"])).map(|_| filler()).collect(),
            ground_structures: (0..whole(&planet["ground"])).map(|_| filler()).collect(),
            ground_base_owner: owned(&planet["groundBaseOwner"]),
            piracy: optional(&planet["piracy"]).unwrap_or(0.0),
            ..Planet::default()
        }
    });
    let routes: Vec<Route> = list(&held["routes"])
        .iter()
        .map(|route| Route {
            kind: campaign.routes.place(text(&route["name"])).expect("a route"),
            a: whole(&route["a"]),
            b: whole(&route["b"]),
        })
        .collect();
    let links = list(&held["links"]).iter().map(|links| {
        list(links)
            .iter()
            .map(|link| Link {
                to: whole(&link["to"]),
                route: (!link["route"].is_null()).then(|| whole(&link["route"])),
                cost: number(&link["cost"]),
            })
            .collect()
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: number(&fleet["planet"]) as i64,
        slot: optional(&fleet["slot"]).map(|slot| slot as u32),
        dest: -1,
        units: list(&fleet["units"])
            .iter()
            .map(|unit| GalacticUnit {
                kind: kind(text(&unit["type"])),
                dead: flag(&unit["dead"]),
                speed_scale: optional(&unit["speedScale"]),
                carries: name(&unit["carries"]).map(kind),
                ..GalacticUnit::default()
            })
            .collect(),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        ai: owned(&player["ai"]),
        bribe_multiplier: optional(&player["bribeMultiplier"]),
        ..Player::default()
    });
    let visibility = (!held["visibility"].is_null()).then(|| Visibility {
        planets: list(&held["visibility"])
            .iter()
            .map(|intel| {
                (!intel.is_null())
                    .then(|| Intel { discovered: flag(&intel["discovered"]), mask: whole(&intel["mask"]) as u32 })
            })
            .collect(),
    });
    Galaxy {
        planets: planets.collect(),
        links: links.collect(),
        routes,
        fleets: fleets.collect(),
        players: players.collect(),
        visibility,
        humans: (!held["humans"].is_null())
            .then(|| list(&held["humans"]).iter().map(|name| text(name).to_owned()).collect()),
        active: text(&held["active"]).to_owned(),
        ..Galaxy::default()
    }
}

fn run_value(run: &galaxy::BribeRun) -> Value {
    let nodes: Vec<Value> =
        run.nodes.iter().map(|(planet, owner, cost)| json!([planet, owner, encoded(*cost)])).collect();
    json!([nodes, encoded(run.total)])
}

fn step(galaxy: &mut Galaxy, data: (&Database, &CampaignData), step: &Value, tally: &mut Tally, index: usize) {
    let (database, campaign) = data;
    let answer = &step["answer"];
    let (fleet, planet) = (step.get("f").map(whole), step.get("p").map(whole));
    let me = step.get("me").and_then(|me| name(me));
    let story = |_: usize, planet: usize| planet.is_multiple_of(2);
    let hooks = MoveHooks { story_entry: &story, ai: None };
    match text(&step["op"]) {
        "controller" => {
            same(tally, index, "controller", &json!(controller_of(galaxy, database, planet.expect("a planet"))), answer)
        }
        "bribes" => {
            let mover = &galaxy.fleets[fleet.expect("a fleet")];
            let path: Vec<usize> = list(&step["path"]).iter().map(whole).collect();
            let human = flag(&step["human"]);
            let run = bribe_run(galaxy, database, mover, &path, human);
            let port = json!([
                run_value(&run)[0],
                encoded(run.total),
                encoded(hud_quote(galaxy, database, mover, &path, me)),
                encoded(order_cost(galaxy, database, mover, planet.expect("a planet"), human))
            ]);
            same(tally, index, "bribes", &port, answer);
        }
        "pass" => same(
            tally,
            index,
            "pass",
            &json!(pass_by_bribe(galaxy, database, fleet.expect("a fleet"), planet.expect("a planet"))),
            answer,
        ),
        "presence" => {
            let (fleet, planet) = (fleet.expect("a fleet"), planet.expect("a planet"));
            let port = json!([
                hostile_presence(
                    galaxy,
                    database,
                    &galaxy.planets[planet],
                    me,
                    galaxy
                        .visibility
                        .as_ref()
                        .and_then(|visibility| visibility.planets.get(planet).copied().flatten())
                        .as_ref()
                ),
                human_reach(galaxy, database, &galaxy.fleets[fleet]),
                retreat_destination(galaxy, database, planet, me, flag(&step["land"]), flag(&step["forced"]))
            ]);
            same(tally, index, "presence", &port, answer);
        }
        "speed" => {
            let mover = &galaxy.fleets[fleet.expect("a fleet")];
            let pair = (planet.expect("a planet"), whole(&step["q"]));
            let port = json!([
                encoded(hyperspace_speed(database, &mover.units)),
                encoded(base_speed(database, mover)),
                encoded(leg_factor(galaxy, data, pair, mover.owner.as_deref()))
            ]);
            same(tally, index, "speed", &port, answer);
        }
        "path" => {
            let (fleet, from, to) = (fleet.expect("a fleet"), planet.expect("a planet"), whole(&step["q"]));
            let mover = &galaxy.fleets[fleet];
            let penalty = |at: &Planet, target: bool, _: &Planet| human_penalty(galaxy, database, mover, at, target);
            let rules =
                PathRules { can_enter: None, penalty: flag(&step["human"]).then_some(&penalty as galaxy::Penalty<'_>) };
            let path = find_path(galaxy, campaign, (from, to), &rules);
            let port =
                json!([path, encoded(bribe_quote(galaxy, data, fleet, to, me)), arrival_slot(galaxy, fleet, from)]);
            same(tally, index, "path", &port, answer);
        }
        "move" => {
            let order = MoveOrder {
                human: (!step["human"].is_null()).then(|| flag(&step["human"])),
                status: None,
                path: (!step["path"].is_null()).then(|| list(&step["path"]).iter().map(whole).collect()),
                free: flag(&step["free"]),
            };
            let slot = optional(&step["slot"]).map(|slot| slot as u32);
            let moved =
                order_move(galaxy, data, (fleet.expect("a fleet"), whole(&step["q"])), None, (slot, &order), &hooks);
            let port = match moved {
                Moved::Moved => json!([true, null, false]),
                Moved::Refused => json!([false, null, false]),
                Moved::Bounced => json!([false, null, true]),
                Moved::Denied(run) => json!([false, run_value(&run), false]),
            };
            same(tally, index, "move", &port, answer);
        }
        "retreat" => same(
            tally,
            index,
            "retreat",
            &json!(retreat_fleet(galaxy, data, fleet.expect("a fleet"), whole(&step["q"]))),
            answer,
        ),
        "pull" => same(
            tally,
            index,
            "pull",
            &json!(pull_in(galaxy, planet.expect("a planet"), fleet.expect("a fleet"))),
            answer,
        ),
        _ => {
            let stepped = step_fleets(galaxy, data, number(&step["frames"]), &hooks);
            same(tally, index, "stepped", &json!([stepped.arrived, stepped.bounced]), answer);
        }
    }
}

fn dump(galaxy: &Galaxy) -> Value {
    let fleets: Vec<Value> = galaxy
        .fleets
        .iter()
        .map(|fleet| {
            let leg = fleet.leg.as_ref().map(|leg| {
                json!([
                    leg.a,
                    leg.b,
                    leg.from.map(encoded),
                    leg.to.map(encoded),
                    leg.dir.map(encoded),
                    encoded(leg.speed),
                    leg.t.map_or(Value::Null, encoded)
                ])
            });
            json!([
                fleet.planet,
                leg,
                fleet.pos.map(|pos| pos.map(encoded)),
                fleet.path,
                fleet.dest,
                fleet.slot,
                fleet.depart_slot,
                fleet.destination_slot,
                fleet.human_order,
                fleet.player_order
            ])
        })
        .collect();
    json!({ "fleets": fleets, "players": galaxy.players.iter().map(|player| encoded(player.credits)).collect::<Vec<_>>(),
        "piracy": galaxy.planets.iter().map(|planet| encoded(planet.piracy)).collect::<Vec<_>>() })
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
        let port = dump(&galaxy);
        for key in ["fleets", "players", "piracy"] {
            same(tally, index, &format!("end {key}"), &port[key], &case["end"][key]);
        }
    }
}
