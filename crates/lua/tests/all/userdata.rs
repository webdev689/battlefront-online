//! Userdata the host makes, as Lua 5.0 treats them: by identity, through their metatables, collected and saved.

use lua::{FunctionId, LuaError, Machine, Outcome, Value, compile};

fn machine() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_table();
    machine.open_string();
    machine
}

fn run(machine: &mut Machine, source: &str) -> Result<Vec<Value>, LuaError> {
    let function = machine.load(compile(source.as_bytes(), b"=story").unwrap(), b"=story", None);
    machine.call(function, &[])
}

fn text(machine: &Machine, value: Value) -> String {
    let Value::String(string) = value else { panic!("not a string: {value:?}") };
    String::from_utf8_lossy(machine.heap.bytes(string)).into_owned()
}

/// `__index`: the key, after the userdata's number.
fn index(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let Value::Userdata(userdata) = arguments[0] else { panic!("not a userdata") };
    let host = machine.userdata(userdata).host;
    let key = text(machine, arguments[1]);
    Ok(Outcome::Return(vec![machine.string(format!("{host}.{key}"))]))
}

/// A machine with a metatable for userdata, `__index` the native above, `__tostring` naming it, and two userdata
/// as the globals `a` and `b`.
fn with_userdata() -> Machine {
    let mut machine = machine();
    let native = machine.register_native("index", index);
    let index = machine.native_function(native, Vec::new());
    let metatable = machine.heap.new_table();
    let key = machine.string("__index");
    machine.heap.set(metatable, key, index).unwrap();
    let (a, b) = (machine.new_userdata(7, Some(metatable)), machine.new_userdata(9, Some(metatable)));
    machine.set_global("a", a);
    machine.set_global("b", b);
    machine.set_global("meta", Value::Table(metatable));
    machine
}

#[test]
fn a_userdata_is_read_through_its_metatable_and_compared_by_identity() {
    let mut machine = with_userdata();
    let source =
        "local t = {[a] = 1, [b] = 2} return type(a), a.Name, a == b, a == a, t[a] + t[b], getmetatable(a) == meta";
    let results = run(&mut machine, source).unwrap();
    assert_eq!(text(&machine, results[0]), "userdata");
    assert_eq!(text(&machine, results[1]), "7.Name");
    assert_eq!(results[2..], [Value::Boolean(false), Value::Boolean(true), Value::Number(3.0), Value::Boolean(true)]);
}

#[test]
fn a_userdata_s_metatable_gives_tostring_equality_and_calls() {
    let mut machine = with_userdata();
    let source = "meta.__tostring = function(u) return 'unit' end meta.__eq = function() return true end
        meta.__call = function(u, x) return x * 2 end
        return tostring(a), a == b, a(21)";
    let results = run(&mut machine, source).unwrap();
    assert_eq!(text(&machine, results[0]), "unit");
    assert_eq!(results[1..], [Value::Boolean(true), Value::Number(42.0)]);
}

#[test]
fn lua_cannot_set_a_userdata_s_metatable_nor_index_one_without() {
    let mut machine = with_userdata();
    let error = run(&mut machine, "setmetatable(a, {})").unwrap_err();
    assert_eq!(
        error.message(&machine.heap),
        "story:1: bad argument #1 to `setmetatable' (table expected, got userdata)"
    );
    let bare = machine.new_userdata(1, None);
    machine.set_global("bare", bare);
    let error = run(&mut machine, "return bare.x").unwrap_err();
    assert_eq!(error.message(&machine.heap), "story:1: attempt to index global `bare' (a userdata value)");
    let results = run(&mut machine, "return tostring(bare)").unwrap();
    assert_eq!(text(&machine, results[0]), "userdata: 00000002");
}

#[test]
fn a_userdata_nothing_reaches_is_collected_and_leaves_weak_tables() {
    let mut machine = with_userdata();
    run(&mut machine, "weak = setmetatable({}, {__mode = 'k'}) weak[a] = 1 a = nil").unwrap();
    machine.collect_garbage();
    let results = run(&mut machine, "local n = 0 for _ in pairs(weak) do n = n + 1 end return n").unwrap();
    assert_eq!(results, [Value::Number(0.0)]);
}

#[test]
fn userdata_are_saved_with_their_numbers_and_metatables() {
    let mut saving = with_userdata();
    run(&mut saving, "kept = {a, b}").unwrap();
    let saved = saving.save().unwrap();
    let mut restored = machine();
    restored.register_native("index", index);
    restored.restore(&saved).unwrap();
    assert_eq!(restored.save().unwrap(), saved);
    let results = run(&mut restored, "return kept[2].Name, kept[1] == a").unwrap();
    assert_eq!(text(&restored, results[0]), "9.Name");
    assert_eq!(results[1], Value::Boolean(true));
}

#[test]
fn a_kept_userdata_keeps_its_metatable_and_a_freed_one_s_place_is_made_again() {
    let mut machine = machine();
    let native = machine.register_native("index", index);
    let index = machine.native_function(native, Vec::new());
    let metatable = machine.heap.new_table();
    let key = machine.string("__index");
    machine.heap.set(metatable, key, index).unwrap();
    let kept = machine.new_userdata(5, Some(metatable));
    let kept = machine.keep(kept);
    let dropped = machine.new_userdata(6, None);
    machine.collect_garbage();
    let unit = machine.kept(kept);
    machine.set_global("unit", unit);
    let results = run(&mut machine, "return unit.Name").unwrap();
    assert_eq!(text(&machine, results[0]), "5.Name");
    assert_eq!(machine.new_userdata(8, None), dropped);
}
