//! The battle's script host (`reference/scripts/host.mjs`): each case's scripts run by the port's host over a world of
//! time alone, step by step, and its scoring script's state, the numbers drawn, what the calls told gave, and at the
//! end every message, error and global value compared.

use std::cell::RefCell;
use std::rc::Rc;

use game::Random;
use scripts::{Battle, HostSetup, HostValue, Record, ScriptFile, ScriptHost};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

struct TimeWorld {
    time: f64,
    random: Random,
}

impl Battle for TimeWorld {
    fn time(&self) -> f64 {
        self.time
    }

    fn draw(&mut self) -> f64 {
        self.random.draw()
    }
}

fn decode(value: &Value) -> HostValue {
    let parts = list(value);
    match text(&parts[0]) {
        "n" => HostValue::Number(number(&parts[1])),
        "s" => HostValue::text(text(&parts[1])),
        "b" => HostValue::Boolean(flag(&parts[1])),
        "l" => HostValue::List(list(&parts[1]).iter().map(decode).collect()),
        other => panic!("no kind {other}"),
    }
}

/// A value as the case writes it: engine objects and Lua's functions by kind alone.
fn encode(value: &HostValue) -> String {
    match value {
        HostValue::Nil => "u".to_owned(),
        HostValue::Boolean(boolean) => format!("b {boolean}"),
        HostValue::Number(number) => format!("n {}", js::number_text(*number)),
        HostValue::Text(text) => format!("s {}", String::from_utf8_lossy(text)),
        HostValue::List(items) => format!("l [{}]", items.iter().map(encode).collect::<Vec<_>>().join(", ")),
        HostValue::Record(record) => {
            let entries: Vec<String> = record
                .entries()
                .into_iter()
                .map(|(key, value)| format!("{}: {}", String::from_utf8_lossy(key), encode(value)))
                .collect();
            format!("r {{{}}}", entries.join(", "))
        }
        HostValue::Object(_) | HostValue::Engine(_) => "o".to_owned(),
        HostValue::Function(_) => "f".to_owned(),
    }
}

fn expected(value: &Value) -> String {
    let parts = list(value);
    match text(&parts[0]) {
        "u" => "u".to_owned(),
        "b" => format!("b {}", flag(&parts[1])),
        "n" => format!("n {}", js::number_text(number(&parts[1]))),
        "s" => format!("s {}", text(&parts[1])),
        "l" => format!("l [{}]", list(&parts[1]).iter().map(expected).collect::<Vec<_>>().join(", ")),
        "r" => {
            let entries: Vec<String> =
                list(&parts[1]).iter().map(|pair| format!("{}: {}", text(&pair[0]), expected(&pair[1]))).collect();
            format!("r {{{}}}", entries.join(", "))
        }
        "o" => "o".to_owned(),
        "f" => "f".to_owned(),
        other => panic!("no kind {other}"),
    }
}

/// An error's first line, with 5.0's opening quote written as Fengari's and a yield outside a coroutine named alike.
fn lines(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let first = text.split('\n').next().unwrap_or_default();
    first.replace("attempt to yield across metamethod/C-call boundary", "a yield outside").replace('`', "'")
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let seed = u32::try_from(whole(&case["seed"])).unwrap_or_default();
        let world = Rc::new(RefCell::new(TimeWorld { time: 0.0, random: Random::seeded(seed) }));
        let files = list(&case["files"])
            .iter()
            .map(|file| ScriptFile { path: text(&file[0]).to_owned(), text: text(&file[1]).as_bytes().to_vec() })
            .collect();
        let global_values: Record =
            list(&case["values"]).iter().map(|pair| (text(&pair[0]), decode(&pair[1]))).collect();
        let setup = HostSetup { map_file: text(&case["mapFile"]).to_owned(), global_values, ..HostSetup::default() };
        let mut host = ScriptHost::new(Rc::clone(&world), files, setup);
        if flag(&case["prime"]) {
            host.prime();
        }
        for (place, step) in list(&case["steps"]).iter().enumerate() {
            world.borrow_mut().time += number(&step["dt"]);
            for (told, result) in list(&step["tells"]).iter().zip(list(&step["results"])) {
                let arguments = list(&told[1])
                    .iter()
                    .map(|argument| match argument {
                        Value::String(text) => HostValue::text(text),
                        Value::Bool(boolean) => HostValue::Boolean(*boolean),
                        other => HostValue::Number(number(other)),
                    })
                    .collect();
                let got = host.tell(text(&told[0]).as_bytes(), arguments);
                tally.text(index, &format!("step {place}: told"), &encode(&got), &expected(result));
            }
            host.update();
            tally.text(index, &format!("step {place}: state"), host.scoring_state(), text(&step["state"]));
            let draws = world.borrow().random.draws() as f64;
            tally.number(index, &format!("step {place}: draws"), draws, number(&step["draws"]));
        }
        let messages = host.messages();
        let expected_messages = list(&case["messages"]);
        tally.number(index, "message files", messages.len() as f64, expected_messages.len() as f64);
        for ((file, written), wanted) in messages.iter().zip(expected_messages) {
            tally.text(index, "message file", &String::from_utf8_lossy(file), text(&wanted[0]));
            let wanted = list(&wanted[1]);
            tally.number(index, "messages", written.len() as f64, wanted.len() as f64);
            for (line, (got, want)) in written.iter().zip(wanted).enumerate() {
                tally.text(index, &format!("message {line}"), &String::from_utf8_lossy(got), text(want));
            }
        }
        let errors = host.errors();
        let expected_errors = list(&case["errors"]);
        tally.number(index, "errors", errors.len() as f64, expected_errors.len() as f64);
        for ((name, error), wanted) in errors.iter().zip(expected_errors) {
            tally.text(index, "error of", &String::from_utf8_lossy(name), text(&wanted[0]));
            tally.text(index, "error", &lines(error), &lines(text(&wanted[1]).as_bytes()));
        }
        let globals = host.global_values();
        let expected_globals = list(&case["globals"]);
        tally.number(index, "globals", globals.len() as f64, expected_globals.len() as f64);
        for ((name, value), wanted) in globals.iter().zip(expected_globals) {
            tally.text(index, "global", &String::from_utf8_lossy(name), text(&wanted[0]));
            tally.text(index, "global value", &encode(value), &expected(&wanted[1]));
        }
    }
}
