//! The campaign's global values (`reference/scripts/global-values.mjs`): which values cross, in what order, and a
//! battle's taken into a galaxy's story.

use std::rc::Rc;

use indexmap::IndexMap;
use scripts::{
    EngineFunction, EngineObject, EngineRef, HostValue, LuaRef, Member, Record, ScriptMachine, plain_global_values,
    take_battle_global_values,
};
use serde_json::Value;

use super::bridge::{Seen, check};
use crate::cases::{Tally, flag, list, number};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

struct Unit;

impl EngineObject for Unit {
    fn member(&self, _: &[u8]) -> Member {
        Member::Nothing
    }
}

/// What stands for each value the case names but cannot carry: a function Lua holds, an engine object, an engine
/// function.
struct Stand {
    function: LuaRef,
    object: EngineRef,
    engine: EngineFunction,
}

fn decode(value: &Value, stand: &Stand) -> HostValue {
    let parts = list(value);
    match text(&parts[0]) {
        "u" => HostValue::Nil,
        "b" => HostValue::Boolean(flag(&parts[1])),
        "n" => HostValue::Number(number(&parts[1])),
        "s" => HostValue::text(text(&parts[1])),
        "f" => HostValue::Function(stand.function.clone()),
        "o" => HostValue::Object(stand.object.clone()),
        "e" => HostValue::Engine(stand.engine.clone()),
        "l" => HostValue::List(list(&parts[1]).iter().map(|item| decode(item, stand)).collect()),
        "r" => {
            HostValue::Record(list(&parts[1]).iter().map(|pair| (text(&pair[0]), decode(&pair[1], stand))).collect())
        }
        other => panic!("no kind {other}"),
    }
}

fn named(entries: &Value, stand: &Stand) -> Vec<(Vec<u8>, HostValue)> {
    list(entries).iter().map(|pair| (text(&pair[0]).as_bytes().to_vec(), decode(&pair[1], stand))).collect()
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    let mut machine = ScriptMachine::new(Box::new(|_| None), || 0.5);
    let environment = machine.scripts().environment(&Record::new());
    let _ = machine.scripts().run(b"f = function() end", b"stand", environment);
    let HostValue::Function(function) = machine.scripts().read(environment, b"f") else { panic!("no function") };
    let engine = EngineFunction::new(|_, _| Ok(Vec::new()));
    let stand = Stand { function, object: EngineRef(Rc::new(Unit)), engine };
    for (index, case) in cases.iter().enumerate() {
        let values: IndexMap<Vec<u8>, HostValue> = named(&case["values"], &stand).into_iter().collect();
        let crossed = plain_global_values(&values);
        check(tally, index, "crossed", &case["crossed"], &HostValue::Record(crossed), &mut Seen::default());
        let mut story: IndexMap<Vec<u8>, HostValue> = named(&case["story"], &stand).into_iter().collect();
        let HostValue::Record(battle) = decode(&case["battle"], &stand) else {
            panic!("the battle's are not a record")
        };
        take_battle_global_values(&mut story, &battle);
        let after = named(&case["after"], &stand);
        tally.text(index, "taken", &story.len().to_string(), &after.len().to_string());
        for ((name, value), (expected_name, expected)) in story.iter().zip(&after) {
            tally.text(index, "taken name", &String::from_utf8_lossy(name), &String::from_utf8_lossy(expected_name));
            tally.text(index, "taken value", &format!("{value:?}"), &format!("{expected:?}"));
        }
    }
}
