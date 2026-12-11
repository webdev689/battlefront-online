//! Galactic victory (`reference/galaxy/victory.mjs`): tests, planets changing hands, tests held back, conditions
//! declared, a story's victory, heroes killed and come back, battles' dead and superweapons, and frames passing.

use galaxy::{Fiscal, Fleet, GalacticUnit, Galaxy, KilledHero, Leg, Planet, Player, Victory};
use game::Random;
use indexmap::IndexSet;
use serde_json::{Value, json};
use xml::Database;

use super::{database, encoded, owned, same, text};
use crate::cases::{Tally, flag, list, number, whole};

fn kind(database: &Database, name: &str) -> usize {
    database.object_type(name).unwrap_or_else(|| panic!("no type {name}")).place()
}

pub(super) fn unit(database: &Database, held: &Value) -> GalacticUnit {
    let named = kind(database, text(&held["type"]));
    let carried = flag(&held["carried"]);
    GalacticUnit {
        kind: if carried { kind(database, "Ship") } else { named },
        carries: carried.then_some(named),
        owner: owned(&held["owner"]),
        ..GalacticUnit::default()
    }
}

fn galaxy(database: &Database, held: &Value) -> Galaxy {
    let planets = list(&held["planets"]).iter().enumerate().map(|(index, planet)| Planet {
        index,
        name: text(&planet["name"]).to_owned(),
        kind: kind(database, text(&planet["type"])),
        owner: owned(&planet["owner"]),
        political_owner: owned(&planet["politicalOwner"]),
        political_target_owner: owned(&planet["politicalTargetOwner"]),
        background: flag(&planet["background"]),
        destroyed: flag(&planet["destroyed"]),
        #[expect(clippy::cast_precision_loss, reason = "a planet's place")]
        pos: [index as f64, 0.0, 0.0],
        killed_heroes: list(&planet["killed"])
            .iter()
            .map(|entry| KilledHero {
                kind: text(&entry["type"]).to_owned(),
                owner: owned(&entry["owner"]),
                killer: owned(&entry["killer"]),
                start: 0.0,
                due: number(&entry["due"]),
            })
            .collect(),
        garrison: list(&planet["garrison"]).iter().map(|held| unit(database, held)).collect(),
        ground_structures: list(&planet["ground"]).iter().map(|held| unit(database, held)).collect(),
        ..Planet::default()
    });
    let fleets = list(&held["fleets"]).iter().map(|fleet| Fleet {
        owner: owned(&fleet["owner"]),
        planet: i64::try_from(whole(&fleet["planet"])).expect("a planet"),
        leg: flag(&fleet["leg"]).then(Leg::default),
        units: list(&fleet["units"]).iter().map(|held| unit(database, held)).collect(),
        ..Fleet::default()
    });
    let players = list(&held["players"]).iter().map(|player| Player {
        faction: text(&player["faction"]).to_owned(),
        credits: number(&player["credits"]),
        ai: owned(&player["ai"]),
        ..Player::default()
    });
    let humans =
        (!held["humans"].is_null()).then(|| list(&held["humans"]).iter().map(|name| text(name).to_owned()).collect());
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a cycle")]
    let fiscal = super::optional(&held["cycle"]).map(|cycle| Fiscal { cycle: cycle as u32, ..Fiscal::default() });
    Galaxy {
        planets: planets.collect(),
        fleets: fleets.collect(),
        players: players.collect(),
        active: text(&held["active"]).to_owned(),
        humans,
        fiscal,
        time: number(&held["time"]),
        random: Random::seeded(u32::try_from(whole(&held["seed"])).expect("a seed")),
        ..Galaxy::default()
    }
}

fn state(victory: &Victory, galaxy: &Galaxy) -> Value {
    let saved = victory.snapshot();
    let records: Vec<Value> = saved
        .records
        .iter()
        .map(|record| {
            let value = encoded(record.value);
            json!({ "type": record.kind, "player": record.player, "frames": encoded(record.frames), "names": record.names, "value": value })
        })
        .collect();
    let winner = saved.winner.as_ref().map(|winner| {
        json!({ "type": winner.kind, "player": winner.player, "frames": encoded(winner.frames), "suppressNotice": winner.suppress_notice })
    });
    let deferred: Vec<Value> = saved.deferred.iter().map(|(kind, owner)| json!([kind, owner])).collect();
    let dead_leaders: Vec<Value> = saved
        .dead_leaders
        .iter()
        .map(|dead| json!({ "type": dead.kind, "owner": dead.owner, "killer": dead.killer }))
        .collect();
    let killed: Vec<Value> = galaxy
        .planets
        .iter()
        .map(|planet| {
            let entries: Vec<Value> = planet
                .killed_heroes
                .iter()
                .map(|entry| json!([entry.kind, entry.owner, entry.killer, encoded(entry.due)]))
                .collect();
            json!(entries)
        })
        .collect();
    let dead: Vec<Value> =
        galaxy.fleets.iter().map(|fleet| json!(fleet.units.iter().map(|unit| unit.dead).collect::<Vec<_>>())).collect();
    json!({
        "records": records,
        "disableDepth": saved.disable_depth,
        "deferred": deferred,
        "winner": winner,
        "lastFrame": encoded(saved.last_frame),
        "nextLeaderFrame": encoded(saved.next_leader_frame),
        "deadLeaders": dead_leaders,
        "finished": victory.finished,
        "killed": killed,
        "dead": dead,
        "random": galaxy.random.state()
    })
}

/// A saved game, as the reference's script makes one: a leader dead, a winner declared and a test held, carried over.
fn saved(victory: &mut Victory, galaxy: &mut Galaxy, database: &Database, killer: Option<&str>) {
    let first = victory.records.first().map(|record| record.player.clone());
    let team = GalacticUnit { kind: kind(database, "LeaderCo"), ..GalacticUnit::default() };
    victory.hero_killed(galaxy, database, (&team, 0), (first.as_deref(), killer));
    victory.declare_condition(0, first.as_deref(), 45.0, false);
    victory.enable(galaxy, database, false);
    victory.test(galaxy, database, 2, first.as_deref());
}

mod steps;

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = database(&case["texts"]);
        let held = &case["galaxy"];
        let mut galaxy = galaxy(&database, held);
        let campaign = database.object_type("Main").expect("a campaign");
        let mut victory = Victory::new(&galaxy, &database, &campaign, None);
        let controllers = (!held["controllers"].is_null())
            .then(|| list(&held["controllers"]).iter().map(|name| text(name).to_owned()).collect::<IndexSet<_>>());
        victory.ai_controllers.clone_from(&controllers);
        victory.me = owned(&held["me"]);
        if flag(&held["saved"]) {
            let killer = owned(&held["killer"]);
            saved(&mut victory, &mut galaxy, &database, killer.as_deref());
            let snapshot = victory.snapshot();
            victory = Victory::new(&galaxy, &database, &campaign, Some(snapshot));
            victory.ai_controllers.clone_from(&controllers);
            victory.me = owned(&held["me"]);
        }
        same(tally, index, "first", &state(&victory, &galaxy), &case["first"]);
        for step in list(&case["steps"]) {
            let op = text(&step["op"]);
            let (answer, after) = steps::step(&mut victory, &mut galaxy, &database, step);
            if !step["answer"].is_null() || !answer.is_null() {
                same(tally, index, op, &answer, &step["answer"]);
            }
            if !step["after"].is_null() {
                same(tally, index, &format!("{op} after"), &after, &step["after"]);
            }
            if op == "update" {
                same(tally, index, "ended", &after, &step["ended"]);
            }
            let notices: Vec<Value> = victory
                .percentage_notice
                .take()
                .map(|(share, target)| json!(format!("{}|{}%", (share * 100.0).round(), (target * 100.0).round())))
                .into_iter()
                .collect();
            same(tally, index, "messages", &json!(notices), &step["messages"]);
            same(tally, index, &format!("{op} state"), &state(&victory, &galaxy), &step["state"]);
        }
    }
}
