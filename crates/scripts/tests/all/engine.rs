//! The engine's objects and functions as scripts see them, against what the reference's `lua.js` gives.

use std::rc::Rc;

use scripts::{
    Called, EngineFunction, EngineObject, EngineRef, HostValue, Member, Record, ScriptMachine, engine_lacks_method,
};

fn number(number: f64) -> HostValue {
    HostValue::Number(number)
}

/// A unit with a field, methods giving what they were given, two results, nothing, nil, an error, and a call back
/// into Lua; it answers for capitalised methods it lacks, and calling it counts its arguments.
struct Unit;

impl EngineObject for Unit {
    fn name(&self) -> Option<Vec<u8>> {
        Some(b"Unit".to_vec())
    }

    fn member(&self, key: &[u8]) -> Member {
        let method = |function: fn(Vec<HostValue>) -> scripts::Returned| {
            Member::Method(EngineFunction::new(move |_, arguments| function(arguments)))
        };
        match key {
            b"health" => Member::Value(number(75.0)),
            b"Echo" => method(Ok),
            b"Pair" => method(|_| Ok(vec![number(1.0), HostValue::text("two")])),
            b"Nothing" => method(|_| Ok(Vec::new())),
            b"Null" => method(|_| Ok(vec![HostValue::Nil])),
            b"Throws" => method(|_| Err(b"engine says no".to_vec())),
            b"Twice" => Member::Method(EngineFunction::new(|scripts, arguments| {
                let Some(HostValue::Function(callback)) = arguments.into_iter().last() else {
                    return Ok(Vec::new());
                };
                match scripts.call_ref(&callback, &[number(21.0)]) {
                    Called::Returned(value) => Ok(vec![value]),
                    _ => Err(b"the callback failed".to_vec()),
                }
            })),
            _ if key.first().is_some_and(u8::is_ascii_uppercase) => method(|_| Ok(Vec::new())),
            _ => Member::Nothing,
        }
    }

    fn call(&self) -> Option<EngineFunction> {
        Some(EngineFunction::new(|_, arguments| Ok(vec![number(arguments.len() as f64)])))
    }
}

/// A machine with the unit as `unit`, and `kinds` and `make`, functions of the engine's.
fn machine() -> (ScriptMachine, scripts::Environment, EngineRef) {
    let mut machine = ScriptMachine::new(Box::new(|_| None), || 0.5);
    let unit = EngineRef(Rc::new(Unit));
    let made = unit.clone();
    let make = EngineFunction::new(move |_, _| Ok(vec![HostValue::Object(made.clone())]));
    let count = EngineFunction::new(|_, arguments| Ok(vec![number(arguments.len() as f64)]));
    let values: Record = [
        ("unit", HostValue::Object(unit.clone())),
        ("make", HostValue::Engine(make)),
        ("count", HostValue::Engine(count)),
    ]
    .into_iter()
    .collect();
    let environment = machine.scripts().environment(&values);
    let counter = b"function results(...) return arg.n end";
    assert_eq!(machine.scripts().run(counter, b"count", environment), None);
    (machine, environment, unit)
}

fn ran(source: &str) -> (ScriptMachine, scripts::Environment, EngineRef) {
    let (mut machine, environment, unit) = machine();
    assert_eq!(machine.scripts().run(source.as_bytes(), b"story", environment), None);
    (machine, environment, unit)
}

#[test]
fn an_object_s_fields_and_methods_are_read_through_it_a_method_new_each_time() {
    let source =
        "h = unit.health n = unit.nothing kind = type(unit) name = tostring(unit) same = unit.Echo == unit.Echo";
    let (mut machine, environment, _) = ran(source);
    let mut read = |name: &str| machine.scripts().read(environment, name.as_bytes());
    assert_eq!(
        [read("h"), read("n"), read("kind"), read("name")],
        [number(75.0), HostValue::Nil, HostValue::text("userdata"), HostValue::text("Unit")]
    );
    assert_eq!(read("same"), HostValue::Boolean(false));
}

#[test]
fn a_method_takes_what_it_is_called_with_the_object_too_when_called_with_a_colon() {
    let source = "a = results(unit.Echo(1, nil, 'x')) b = results(unit:Echo(1)) c = unit:Echo(1) == unit";
    let (mut machine, environment, _) = ran(source);
    let mut read = |name: &str| machine.scripts().read(environment, name.as_bytes());
    assert_eq!([read("a"), read("b"), read("c")], [number(3.0), number(2.0), HostValue::Boolean(true)]);
}

#[test]
fn a_method_gives_any_number_of_results_nothing_apart_from_nil() {
    let source = "p = {unit.Pair()} n = results(unit.Nothing()) z = results(unit.Null()) m = results(unit.Missing())";
    let (mut machine, environment, _) = ran(source);
    let mut read = |name: &str| machine.scripts().read(environment, name.as_bytes());
    assert_eq!(read("p"), HostValue::List(vec![number(1.0), HostValue::text("two")]));
    assert_eq!([read("n"), read("z"), read("m")], [number(0.0), number(1.0), number(0.0)]);
}

#[test]
fn an_engine_error_is_raised_where_the_script_called() {
    let source = "ok, why = pcall(function() return unit.Throws() end) direct, plain = pcall(unit.Throws)
        called = unit(1, 2) fine, held = pcall(function() return unit.health() end)";
    let (mut machine, environment, _) = ran(source);
    let mut read = |name: &str| machine.scripts().read(environment, name.as_bytes());
    assert_eq!([read("ok"), read("why")], [HostValue::Boolean(false), HostValue::text("story:1: engine says no")]);
    assert_eq!(read("plain"), HostValue::text("engine says no"));
    assert_eq!(read("called"), number(2.0));
    assert_eq!(read("held"), HostValue::text("story:2: attempt to call field `health' (a number value)"));
}

#[test]
fn an_object_is_one_userdata_while_lua_holds_it_and_comes_back_as_itself() {
    let source = "same = make() == unit keyed = ({[unit] = 'found'})[make()] given = count(unit, {unit}, nil)";
    let (mut machine, environment, unit) = ran(source);
    let mut read = |name: &str| machine.scripts().read(environment, name.as_bytes());
    assert_eq!(
        [read("same"), read("keyed"), read("given")],
        [HostValue::Boolean(true), HostValue::text("found"), number(3.0)]
    );
    assert_eq!(read("unit"), HostValue::Object(unit));
}

#[test]
fn an_engine_function_may_call_back_into_lua() {
    let (mut machine, environment, _) = ran("doubled = unit.Twice(function(x) return x * 2 end)");
    assert_eq!(machine.scripts().read(environment, b"doubled"), number(42.0));
}

#[test]
fn only_forces_have_force_methods_and_only_objects_get_type() {
    assert!(engine_lacks_method("Object", "Produce_Force") && engine_lacks_method("Type", "Get_Type"));
    assert!(!engine_lacks_method("Object", "Get_Type") && !engine_lacks_method("Force", "Get_Owner"));
}
