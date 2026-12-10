//! The slicer (`reference/galaxy/slicer.mjs`): pools, options, respawn rolls, checks, vigilance, slices executed and
//! slicers activated, on a random galaxy.

use galaxy::{
    GalacticUnit, Galaxy, PanelSide, Planet, Player, SliceActivation, SliceRow, activate_slicer, can_slice,
    engine_roll, execute_slice, pool, respawn_roll, slice_options, type_abilities, vigilant,
};
use game::Random;
use serde_json::{Value, json};
use xml::{Database, Node};

use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place();
    let planets = list(&held["planets"]).iter().map(|planet| {
        let index = whole(&planet["index"]);
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        let pos = [index as f64, 0.0, 0.0];
        Planet {
            index,
            kind: kind(text(&planet["type"])),
            pos,
            owner: owned(&planet["owner"]),
            political_owner: owned(&planet["politicalOwner"]),
            destroyed: flag(&planet["destroyed"]),
            background: flag(&planet["background"]),
            station: flag(&planet["station"]).then(|| kind("U0")),
            space_level: number(&planet["spaceLevel"]),
            ground_structures: list(&planet["ground"])
                .iter()
                .map(|owner| GalacticUnit { kind: kind("U1"), owner: owned(owner), ..GalacticUnit::default() })
                .collect(),
            ..Planet::default()
        }
    });
    let names = |value: &Value| list(value).iter().map(|name| text(name).to_owned()).collect::<Vec<_>>();
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        tech: number(&player["tech"]),
        max_tech: number(&player["maxTech"]),
        unlocked_types: names(&player["unlocked"]),
        locked_types: names(&player["locked"]),
        ..Player::default()
    });
    let seed = u32::try_from(whole(&held["seed"])).expect("a seed");
    Galaxy {
        planets: planets.collect(),
        players: players.collect(),
        time: 2.0,
        random: Random::seeded(seed),
        ..Galaxy::default()
    }
}

fn name(database: &Database, kind: usize) -> String {
    database.types.at(kind).map(|object| object.name().to_owned()).unwrap_or_default()
}

fn rows(database: &Database, rows: &[SliceRow]) -> Value {
    json!(
        rows.iter()
            .map(|row| json!([name(database, row.kind), encoded(row.cost), encoded(row.chance)]))
            .collect::<Vec<_>>()
    )
}

fn dump(galaxy: &Galaxy) -> Value {
    let players: Vec<Value> = galaxy
        .players
        .iter()
        .map(|player| json!([encoded(player.credits), player.tech, player.unlocked_types]))
        .collect();
    let killed: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            json!(
                planet
                    .killed_heroes
                    .iter()
                    .map(|entry| json!([entry.kind, entry.owner, encoded(entry.due)]))
                    .collect::<Vec<_>>()
            )
        })
        .collect();
    json!({ "players": players, "killed": killed, "random": galaxy.random.state() })
}

fn ability(database: &Database) -> &Node {
    let slicer = database.object_type("Slicer").expect("a slicer").place();
    type_abilities(database, slicer)[0]
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let mut galaxy = galaxy(&database, &case["galaxy"]);
        let ability = ability(&database);
        for step in list(&case["steps"]) {
            let op = text(&step["op"]);
            let planet = || whole(&step["p"]);
            let player = || whole(&step["pl"]);
            match op {
                "pool" => {
                    let names: Vec<String> = pool(&database, &galaxy.players[player()], flag(&step["locks"]))
                        .into_iter()
                        .map(|kind| name(&database, kind))
                        .collect();
                    same(tally, index, op, &json!(names), &step["answer"]);
                }
                "options" => {
                    let types = pool(&database, &galaxy.players[player()], true);
                    let port = rows(&database, &slice_options(&database, &galaxy.planets[planet()], ability, &types));
                    same(tally, index, op, &port, &step["answer"]);
                }
                "respawn" => {
                    let mut random = galaxy.random.clone();
                    let roll = respawn_roll(&galaxy.players[player()], ability, &mut || random.draw());
                    galaxy.random = random;
                    same(tally, index, op, &json!([encoded(roll), galaxy.random.state()]), &step["answer"]);
                }
                "engine" => {
                    let roll = engine_roll(0.0, number(&step["n"]), number(&step["draw"]));
                    same(tally, index, op, &encoded(roll), &step["answer"]);
                }
                "can" => {
                    let owner = owned(&step["owner"]);
                    let actor = database.object_type(text(&step["actor"])).expect("an actor").place();
                    let port = json!([
                        can_slice(&galaxy, &database, owner.as_deref(), planet()),
                        vigilant(&database, &galaxy.planets[planet()], actor)
                    ]);
                    same(tally, index, op, &port, &step["answer"]);
                }
                _ => slice(&mut galaxy, &database, ability, step, (tally, index)),
            }
        }
    }
}

fn slice(galaxy: &mut Galaxy, database: &Database, ability: &Node, step: &Value, (tally, index): (&mut Tally, usize)) {
    let op = text(&step["op"]);
    let kind = database.object_type(text(&step["actor"])).expect("an actor").place();
    let owner = owned(&step["owner"]);
    let actor = GalacticUnit { kind, owner: owner.clone(), dead: flag(&step["dead"]), ..GalacticUnit::default() };
    let planet = whole(&step["p"]);
    if op == "execute" {
        let held = &step["rows"][whole(&step["row"])];
        let row = SliceRow {
            kind: database.object_type(text(&held[0])).expect("a type").place(),
            cost: number(&held[1]),
            chance: number(&held[2]),
        };
        let done = execute_slice(
            galaxy,
            database,
            (&actor, owner.as_deref(), planet),
            &row,
            (flag(&step["only"]), number(&step["respawn"])),
        );
        same(tally, index, op, &json!(done.is_some_and(|outcome| outcome.success)), &step["answer"]);
    } else {
        let side = match text(&step["side"]) {
            "ai" => PanelSide::Ai,
            "local" => PanelSide::Local,
            _ => PanelSide::Remote,
        };
        let done = activate_slicer(galaxy, database, (&actor, owner.as_deref(), planet), ability, side);
        let (answer, offered) = match done {
            SliceActivation::Sliced(outcome) => (outcome.is_some_and(|outcome| outcome.success), Value::Null),
            SliceActivation::Offered { rows: offered, respawn, only } => {
                (false, json!([rows(database, &offered), encoded(respawn), only]))
            }
            SliceActivation::Refused { .. } => (false, Value::Null),
        };
        same(tally, index, op, &json!(answer), &step["answer"]);
        same(tally, index, "offered", &offered, &step["offered"]);
    }
    same(tally, index, &format!("{op} after"), &dump(galaxy), &step["after"]);
}
