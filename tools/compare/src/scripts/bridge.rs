//! The bridge between the engine and its scripts (`reference/scripts/bridge.mjs`): each case's steps replayed on
//! the port's machine, and every value read, every call's result and every thread's step compared.

use std::collections::BTreeMap;

use scripts::{Called, EngineRef, HostValue, LuaRef, Record, ScriptMachine, ScriptThread, Step};
use serde_json::Value;

use crate::cases::{Tally, flag, list, number, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// What a case has seen: Lua's functions the engine holds, and the engine's objects, each by its place.
#[derive(Default)]
pub struct Seen {
    pub refs: Vec<LuaRef>,
    pub objects: Vec<EngineRef>,
}

/// A value as the case holds it, functions and objects by their places among those seen.
pub fn decode(value: &Value, seen: &Seen) -> HostValue {
    let parts = list(value);
    match text(&parts[0]) {
        "u" => HostValue::Nil,
        "b" => HostValue::Boolean(flag(&parts[1])),
        "n" => HostValue::Number(number(&parts[1])),
        "s" => HostValue::text(text(&parts[1])),
        // A function the port never saw, as an earlier difference left it behind: nil, which differs further on.
        "f" => seen.refs.get(whole(&parts[1])).map_or(HostValue::Nil, |function| HostValue::Function(function.clone())),
        "o" => seen.objects.get(whole(&parts[1])).map_or(HostValue::Nil, |object| HostValue::Object(object.clone())),
        "l" => HostValue::List(list(&parts[1]).iter().map(|item| decode(item, seen)).collect()),
        "r" => HostValue::Record(record(&parts[1], seen)),
        other => panic!("no kind {other}"),
    }
}

fn record(entries: &Value, seen: &Seen) -> Record {
    list(entries).iter().map(|pair| (text(&pair[0]), decode(&pair[1], seen))).collect()
}

/// Where the port's value differs from the reference's, if it does; a function new to the case takes the next
/// place among the references, as the reference's does.
pub fn differs(expected: &Value, port: &HostValue, seen: &mut Seen) -> Option<String> {
    let parts = list(expected);
    let shown = || format!("{port:?}").chars().take(200).collect::<String>();
    match (text(&parts[0]), port) {
        ("u", HostValue::Nil) => None,
        ("b", HostValue::Boolean(boolean)) if *boolean == flag(&parts[1]) => None,
        ("n", HostValue::Number(value)) => {
            let reference = number(&parts[1]);
            let same = value.to_bits() == reference.to_bits() || (value.is_nan() && reference.is_nan());
            (!same).then(|| format!("{value:?} for {reference:?}"))
        }
        // Text as it is, or an error message read with 5.0's quote as Fengari's.
        ("s", HostValue::Text(bytes)) if bytes == text(&parts[1]).as_bytes() || message(bytes) == text(&parts[1]) => {
            None
        }
        ("s", HostValue::Text(bytes)) => Some(format!("{:?} for {:?}", message(bytes), text(&parts[1]))),
        ("b", HostValue::Boolean(boolean)) => Some(format!("{boolean} for {}", !boolean)),
        ("f", HostValue::Function(reference)) => {
            let place = whole(&parts[1]);
            match seen.refs.iter().position(|known| known == reference) {
                Some(known) if known == place => None,
                None if place == seen.refs.len() => {
                    seen.refs.push(reference.clone());
                    None
                }
                other => Some(format!("function {other:?} for {place}")),
            }
        }
        ("o", HostValue::Object(object)) => {
            let place = whole(&parts[1]);
            let found = seen.objects.iter().position(|known| known == object);
            (found != Some(place)).then(|| format!("object {found:?} for {place}"))
        }
        ("l", HostValue::List(items)) => {
            let expected = list(&parts[1]);
            if expected.len() != items.len() {
                return Some(format!("{} items for {}: {}", items.len(), expected.len(), shown()));
            }
            expected.iter().zip(items).find_map(|(expected, item)| differs(expected, item, seen))
        }
        ("r", HostValue::Record(record)) => {
            let expected = list(&parts[1]);
            let entries = record.entries();
            if expected.len() != entries.len() {
                return Some(format!("{} keys for {}: {}", entries.len(), expected.len(), shown()));
            }
            expected.iter().zip(entries).find_map(|(pair, (key, item))| {
                if key == text(&pair[0]).as_bytes() {
                    differs(&pair[1], item, seen)
                } else {
                    Some(format!("key {} for {}", String::from_utf8_lossy(key), text(&pair[0])))
                }
            })
        }
        (kind, _) => Some(format!("{} for kind {kind}", shown())),
    }
}

pub fn check(tally: &mut Tally, case: usize, what: &str, expected: &Value, port: &HostValue, seen: &mut Seen) {
    let difference = differs(expected, port, seen);
    tally.text(case, what, difference.as_deref().unwrap_or("same"), "same");
}

fn check_called(tally: &mut Tally, case: usize, what: &str, expected: &Value, port: Called, seen: &mut Seen) {
    match port {
        Called::Missing => {
            tally.text(case, what, "missing", if expected["missing"].is_boolean() { "missing" } else { "not missing" })
        }
        Called::Failed(text) => {
            let expected = expected["error"].as_str().unwrap_or("no error");
            tally.text(case, what, &message(&text), expected);
        }
        Called::Returned(value) => match expected.get("value") {
            Some(expected) => check(tally, case, what, expected, &value, seen),
            None => tally.text(case, what, "returned", &expected.to_string()),
        },
    }
}

/// A message as the port writes it, with 5.0's opening quote, `` ` ``, read as Fengari's `'`.
pub fn message(text: &[u8]) -> String {
    String::from_utf8_lossy(text).replace('`', "'")
}

fn arguments(value: &Value, seen: &Seen) -> Vec<HostValue> {
    list(value).iter().map(|argument| decode(argument, seen)).collect()
}

fn run(tally: &mut Tally, case: usize, machine: &mut ScriptMachine, op: &Value, environment: scripts::Environment) {
    let source = text(&op["source"]);
    let got = machine.scripts().run(source.as_bytes(), text(&op["name"]).as_bytes(), environment);
    let mut got = got.map(|message| String::from_utf8_lossy(&message).into_owned());
    if source.starts_with("local") {
        got = got.map(|_| "error".to_owned());
    }
    let expected = op["result"].as_str();
    tally.text(case, "run", got.as_deref().unwrap_or("ran"), expected.unwrap_or("ran"));
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let sources: BTreeMap<Vec<u8>, Vec<u8>> = case["sources"]
            .as_object()
            .unwrap_or_else(|| panic!("no sources"))
            .iter()
            .map(|(key, source)| (key.as_bytes().to_vec(), text(source).as_bytes().to_vec()))
            .collect();
        let mut machine = ScriptMachine::new(Box::new(move |key| sources.get(key).cloned()), || 0.5);
        let mut seen = Seen::default();
        let HostValue::Record(values) = decode(&case["values"], &seen) else { panic!("the values are not a record") };
        let environment = machine.scripts().environment(&values);
        let mut threads: Vec<ScriptThread> = Vec::new();
        for op in list(&case["ops"]) {
            match text(&op["op"]) {
                "run" => run(tally, index, &mut machine, op, environment),
                "read" => {
                    let value = machine.scripts().read(environment, text(&op["name"]).as_bytes());
                    check(tally, index, "read", &op["result"], &value, &mut seen);
                }
                "set" => {
                    let value = decode(&op["value"], &seen);
                    machine.scripts().set(environment, text(&op["name"]).as_bytes(), &value);
                    let walked = machine.scripts().run(text(&op["walk"]).as_bytes(), b"walk", environment);
                    let walked = walked.map(|message| String::from_utf8_lossy(&message).into_owned());
                    tally.text(
                        index,
                        "walk",
                        walked.as_deref().unwrap_or("ran"),
                        op["result"].as_str().unwrap_or("ran"),
                    );
                }
                "call" => {
                    let called = machine.scripts().call(
                        environment,
                        text(&op["name"]).as_bytes(),
                        &arguments(&op["args"], &seen),
                    );
                    check_called(tally, index, "call", &op["result"], called, &mut seen);
                }
                "ref" => {
                    let found = machine.scripts().function_ref(environment, text(&op["name"]).as_bytes());
                    match (found, op["result"].is_null()) {
                        (None, true) => tally.text(index, "ref", "none", "none"),
                        (Some(found), false) => {
                            check(tally, index, "ref", &op["result"], &HostValue::Function(found), &mut seen);
                        }
                        (found, _) => tally.text(index, "ref", &format!("{found:?}"), &op["result"].to_string()),
                    }
                }
                "callRef" => {
                    let Some(function) = seen.refs.get(whole(&op["id"])).cloned() else {
                        tally.text(index, "callRef", "no function", "a function");
                        continue;
                    };
                    let called = machine.scripts().call_ref(&function, &arguments(&op["args"], &seen));
                    check_called(tally, index, "callRef", &op["result"], called, &mut seen);
                }
                "thread" => {
                    let thread = machine.scripts().thread(environment, text(&op["name"]).as_bytes());
                    tally.text(index, "thread", &thread.is_some().to_string(), &flag(&op["made"]).to_string());
                    threads.extend(thread);
                }
                "resume" => {
                    let given = arguments(&op["args"], &seen);
                    let Some(thread) = threads.get_mut(whole(&op["index"])) else { panic!("no thread") };
                    let expected = &op["result"];
                    match machine.scripts().resume(thread, &given) {
                        Step::Yielded(value) => match expected.get("value") {
                            Some(expected) => check(tally, index, "resume", expected, &value, &mut seen),
                            None => tally.text(index, "resume", "yielded", &expected.to_string()),
                        },
                        Step::Ended => tally.text(
                            index,
                            "resume",
                            "ended",
                            if expected["ended"].is_boolean() { "ended" } else { "not ended" },
                        ),
                        Step::Failed(text) => {
                            let expected = expected["error"].as_str().unwrap_or("no error");
                            tally.text(index, "resume", &message(&text), expected);
                        }
                    }
                }
                "same" => {
                    let (Some(first), Some(second)) =
                        (seen.refs.get(whole(&op["first"])), seen.refs.get(whole(&op["second"])))
                    else {
                        tally.text(index, "same", "no function", "a function");
                        continue;
                    };
                    let same = machine.scripts().same_ref(first, second);
                    tally.text(index, "same", &same.to_string(), &flag(&op["result"]).to_string());
                }
                "free" => {
                    if let Some(function) = seen.refs.get(whole(&op["index"])) {
                        machine.scripts().free(function);
                    }
                }
                other => panic!("no step {other}"),
            }
        }
    }
}
