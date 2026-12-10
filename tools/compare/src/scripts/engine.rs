//! Engine objects and functions (`reference/scripts/engine.mjs`): the case's toy engine built as the reference
//! built it, its scripts run, and every result read back compared.

use std::cell::RefCell;
use std::rc::Rc;

use scripts::{Called, EngineFunction, EngineObject, EngineRef, HostValue, Member, Record, ScriptMachine};
use serde_json::Value;

use super::bridge::{Seen, check, decode, message};
use crate::cases::{Tally, list, whole};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("not a text: {value}"))
}

/// The toy engine's objects, which its objects' fields and methods name by place.
type World = Rc<RefCell<Vec<EngineRef>>>;

/// A value of the toy engine's, objects found in its world.
fn held(value: &Value, world: &World) -> HostValue {
    let seen = Seen { refs: Vec::new(), objects: world.borrow().clone() };
    decode(value, &seen)
}

/// A behaviour of the toy engine's, as `engine.mjs` gives it.
fn behaviour(kind: &str, other: usize, world: &World) -> EngineFunction {
    let (kind, world) = (kind.to_owned(), Rc::clone(world));
    EngineFunction::new(move |scripts, arguments| {
        let object = || HostValue::Object(world.borrow()[other].clone());
        Ok(match kind.as_str() {
            "echo" => arguments,
            "count" => vec![HostValue::Number(arguments.len() as f64)],
            "first" => arguments.into_iter().next().filter(|first| *first != HostValue::Nil).into_iter().collect(),
            "nothing" => Vec::new(),
            "null" => vec![HostValue::Nil],
            "pair" => vec![HostValue::Number(1.0), HostValue::text("two")],
            "throw" => return Err(b"engine says no".to_vec()),
            "object" => vec![object()],
            "list" => vec![HostValue::List(vec![object(), HostValue::Number(1.0), HostValue::text("x")])],
            "record" => {
                let record: Record = [("a", HostValue::Number(1.0)), ("b", object())].into_iter().collect();
                vec![HostValue::Record(record)]
            }
            "callback" => {
                let Some(HostValue::Function(callback)) =
                    arguments.iter().find(|argument| matches!(argument, HostValue::Function(_)))
                else {
                    return Ok(vec![HostValue::text("no callback")]);
                };
                match scripts.call_ref(callback, &[HostValue::Number(5.0), object()]) {
                    Called::Returned(HostValue::Nil) => Vec::new(),
                    Called::Returned(value) => vec![value],
                    Called::Failed(error) => vec![HostValue::Text([b"failed: ".as_slice(), &error].concat())],
                    Called::Missing => Vec::new(),
                }
            }
            other => panic!("no behaviour {other}"),
        })
    })
}

/// An object of the toy engine's, as its description gives it.
struct Toy {
    name: Option<Vec<u8>>,
    fields: Vec<(String, Value)>,
    methods: Vec<(String, EngineFunction)>,
    missing: bool,
    call: Option<EngineFunction>,
    world: World,
}

impl EngineObject for Toy {
    fn name(&self) -> Option<Vec<u8>> {
        self.name.clone()
    }

    fn member(&self, key: &[u8]) -> Member {
        let named = |name: &String| name.as_bytes() == key;
        if let Some((_, method)) = self.methods.iter().rev().find(|(name, _)| named(name)) {
            return Member::Method(method.clone());
        }
        if let Some((_, value)) = self.fields.iter().rev().find(|(name, _)| named(name)) {
            let value = held(value, &self.world);
            if value != HostValue::Nil {
                return Member::Value(value);
            }
        }
        if self.missing && key.first().is_some_and(u8::is_ascii_uppercase) {
            return Member::Method(EngineFunction::new(|_, _| Ok(Vec::new())));
        }
        Member::Nothing
    }

    fn call(&self) -> Option<EngineFunction> {
        self.call.clone()
    }
}

fn build(engine: &Value) -> (World, Vec<EngineFunction>) {
    let world: World = Rc::default();
    for spec in list(&engine["specs"]) {
        let methods = list(&spec["methods"])
            .iter()
            .map(|method| (text(&method[0]).to_owned(), behaviour(text(&method[1]), whole(&method[2]), &world)))
            .collect();
        let call = spec["call"].as_array().map(|call| behaviour(text(&call[0]), whole(&call[1]), &world));
        let toy = Toy {
            name: spec["name"].as_str().map(|name| name.as_bytes().to_vec()),
            fields: list(&spec["fields"]).iter().map(|field| (text(&field[0]).to_owned(), field[1].clone())).collect(),
            methods,
            missing: spec["missing"].as_bool().unwrap_or(false),
            call,
            world: Rc::clone(&world),
        };
        world.borrow_mut().push(EngineRef(Rc::new(toy)));
    }
    let functions =
        list(&engine["functions"]).iter().map(|function| behaviour(text(&function[0]), whole(&function[1]), &world));
    let functions = functions.collect();
    (world, functions)
}

pub fn compare(cases: &[Value], tally: &mut Tally) {
    for (index, case) in cases.iter().enumerate() {
        let (world, functions) = build(&case["engine"]);
        let mut machine = ScriptMachine::new(Box::new(|_| None), || 0.5);
        let mut values = Record::new();
        for (place, object) in world.borrow().iter().enumerate() {
            values.insert(format!("obj{place}"), HostValue::Object(object.clone()));
        }
        for (place, function) in functions.iter().enumerate() {
            values.insert(format!("fn{place}"), HostValue::Engine(function.clone()));
        }
        let environment = machine.scripts().environment(&values);
        let _ = machine.scripts().run(b"function count(...) return arg.n end", b"count", environment);
        let mut seen = Seen { refs: Vec::new(), objects: world.borrow().clone() };
        for step in list(&case["steps"]) {
            if !step["set"].is_null() {
                let value = decode(&step["set"], &seen);
                machine.scripts().set(environment, b"p", &value);
            }
            let ran = machine.scripts().run(text(&step["source"]).as_bytes(), b"story", environment);
            let ran = ran.map(|ran| message(&ran));
            tally.text(index, "run", ran.as_deref().unwrap_or("ran"), step["result"].as_str().unwrap_or("ran"));
            let name = step["name"].as_str().unwrap_or("q");
            let read = machine.scripts().read(environment, name.as_bytes());
            check(tally, index, "read", &step["read"], &read, &mut seen);
            if !step["same"].is_null() {
                let same = machine.scripts().read(environment, b"r");
                check(tally, index, "same", &step["same"], &same, &mut seen);
            }
        }
    }
}
