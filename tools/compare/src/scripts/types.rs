//! Types and positions as scripts hold them (`reference/scripts/types.mjs`): each case's game scoring script run by
//! the port's host over the space world, on the case's database and rules, and every message and error it left and
//! the numbers drawn compared.

use std::cell::RefCell;
use std::rc::Rc;

use game::RuleMode;
use scripts::{HostSetup, Record, ScriptFile, ScriptHost, SpaceBattle};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let database = Rc::new(crate::galaxy::database(&case["texts"]));
        let seed = u32::try_from(whole(&case["seed"])).unwrap_or_default();
        let mut world = space::World::new(&database, [-1000.0, -1000.0], [1000.0, 1000.0], seed)
            .unwrap_or_else(|refused| panic!("no world: {refused:?}"));
        let rules = &case["rules"];
        world.rules =
            RuleMode { campaign: flag(&rules["campaign"]), skirmish: flag(&rules["skirmish"]), corrupted: false };
        let battle = Rc::new(RefCell::new(SpaceBattle { world, database }));
        let path = "DATA\\SCRIPTS\\MISCELLANEOUS\\GAMESCORING.LUA".to_owned();
        let files = vec![ScriptFile { path, text: text(&case["script"]).as_bytes().to_vec() }];
        let setup = HostSetup { map_file: "Space".to_owned(), global_values: Record::new(), ..HostSetup::default() };
        let mut host = ScriptHost::new(Rc::clone(&battle), files, setup);
        host.prime();
        for _ in 0..3 {
            battle.borrow_mut().world.time += 1.0;
            host.update();
        }
        let draws = battle.borrow().world.random.draws() as f64;
        tally.number(index, "draws", draws, number(&case["draws"]));
        let messages = host.messages();
        let expected = list(&case["messages"]);
        tally.number(index, "message files", messages.len() as f64, expected.len() as f64);
        for ((file, written), wanted) in messages.iter().zip(expected) {
            tally.text(index, "message file", &String::from_utf8_lossy(file), text(&wanted[0]));
            let wanted = list(&wanted[1]);
            tally.number(index, "messages", written.len() as f64, wanted.len() as f64);
            for (line, (got, want)) in written.iter().zip(wanted).enumerate() {
                tally.text(index, &format!("message {line}"), &String::from_utf8_lossy(got), text(want));
            }
        }
        let errors = host.errors();
        let expected = list(&case["errors"]);
        tally.number(index, "errors", errors.len() as f64, expected.len() as f64);
        for ((name, error), wanted) in errors.iter().zip(expected) {
            tally.text(index, "error of", &String::from_utf8_lossy(name), text(&wanted[0]));
            tally.text(index, "error", &String::from_utf8_lossy(error), text(&wanted[1]));
        }
    }
}
