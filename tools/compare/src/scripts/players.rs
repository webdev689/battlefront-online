//! Players as scripts hold them (`reference/scripts/players.mjs`): each case's game scoring script run by the port's
//! host over the space world with the case's teams and players, and every message and error it left, the numbers
//! drawn, and each player's team, credits and locked types and the teams compared.

use std::cell::RefCell;
use std::rc::Rc;

use scripts::{HostSetup, Record, ScriptFile, ScriptHost, SpaceBattle};
use serde_json::Value;
use space::{Adjust, PlayerSetup};

use crate::cases::{Tally, flag, list, number, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

fn given(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

#[expect(clippy::cast_possible_truncation, reason = "the case's whole numbers fit")]
fn integer(value: &Value) -> i32 {
    number(value) as i32
}

fn world_of(case: &Value, database: &xml::Database) -> space::World {
    let seed = u32::try_from(whole(&case["seed"])).unwrap_or_default();
    let mut world = space::World::new(database, [-1000.0, -1000.0], [1000.0, 1000.0], seed)
        .unwrap_or_else(|refused| panic!("no world: {refused:?}"));
    for faction in list(&case["teams"]) {
        world.add_team(text(faction));
    }
    for made in list(&case["players"]) {
        let setup = PlayerSetup {
            human: flag(&made["human"]),
            credits: number(&made["credits"]),
            pop_cap: 0.0,
            name: text(&made["name"]).to_owned(),
            difficulty: text(&made["difficulty"]).to_owned(),
        };
        let id = integer(&made["id"]);
        world.add_player(database, id, integer(&made["team"]), &setup).unwrap_or_else(|refused| panic!("{refused:?}"));
        let player = world.player_mut(id).unwrap_or_else(|| panic!("no player {id}"));
        if let Some(credit) = given(&made["credit"]) {
            player.adjust =
                Some(Adjust { health: 1.0, shield: 1.0, damage: 1.0, credit: number(credit), build_space: 1.0 });
        }
        player.campaign_tech = given(&made["campaignTech"]).map(number);
    }
    world
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = Rc::new(crate::galaxy::database(&case["texts"]));
        let world = world_of(case, &database);
        let battle = Rc::new(RefCell::new(SpaceBattle { world, database: Rc::clone(&database) }));
        let path = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA".to_owned();
        let files = vec![ScriptFile { path, text: text(&case["script"]).as_bytes().to_vec() }];
        let setup = HostSetup {
            map_file: "Space".to_owned(),
            campaign: flag(&case["campaign"]),
            net: flag(&case["net"]),
            human: given(&case["human"]).map(integer),
            global_values: Record::new(),
        };
        let mut host = ScriptHost::new(Rc::clone(&battle), files, setup);
        host.prime();
        for _ in 0..3 {
            battle.borrow_mut().world.time += 1.0;
            host.update();
        }
        let world = &battle.borrow().world;
        tally.number(index, "draws", world.random.draws() as f64, number(&case["draws"]));
        let messages = host.messages();
        let expected = list(&case["messages"]);
        tally.number(index, "message files", messages.len() as f64, expected.len() as f64);
        for ((_, written), wanted) in messages.iter().zip(expected) {
            let wanted = list(&wanted[1]);
            tally.number(index, "messages", written.len() as f64, wanted.len() as f64);
            for (line, (got, want)) in written.iter().zip(wanted).enumerate() {
                tally.text(index, &format!("message {line}"), &String::from_utf8_lossy(got), text(want));
            }
        }
        let errors = host.errors();
        let expected = list(&case["errors"]);
        tally.number(index, "errors", errors.len() as f64, expected.len() as f64);
        for ((_, error), wanted) in errors.iter().zip(expected) {
            tally.text(index, "error", &String::from_utf8_lossy(error), text(&wanted[1]));
        }
        for (player, after) in world.players.iter().zip(list(&case["after"])) {
            tally.number(index, "team", f64::from(player.team), number(&after["team"]));
            tally.number(index, "credits", player.credits, number(&after["credits"]));
            let locked: Vec<&str> =
                player.locked_tech.iter().filter_map(|&kind| database.types.at(kind)).map(|kind| kind.name()).collect();
            let wanted: Vec<&str> = list(&after["locked"]).iter().map(text).collect();
            tally.text(index, "locked", &locked.join(","), &wanted.join(","));
        }
        let teams: Vec<String> =
            world.teams.iter().map(|team| format!("{}:{:?}", team.faction_name, team.players)).collect();
        let wanted: Vec<String> = list(&case["worldTeams"])
            .iter()
            .map(|team| format!("{}:{:?}", text(&team[0]), list(&team[1]).iter().map(integer).collect::<Vec<_>>()))
            .collect();
        tally.text(index, "teams", &teams.join(" "), &wanted.join(" "));
    }
}
