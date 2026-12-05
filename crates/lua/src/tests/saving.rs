//! Whole states saved and restored: a restored machine runs on as the saved one would.

use crate::{FunctionId, LuaError, Machine, Outcome, StateError, Value, compile};

/// A machine with the libraries a script has, `math.random` drawing a fixed number.
fn machine() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_table();
    machine.open_string();
    machine.open_math(|| 0.5);
    machine
}

fn run(machine: &mut Machine, source: &str) {
    let function = machine.load(compile(source.as_bytes(), b"=story").unwrap(), b"=story", None);
    machine.call(function, &[]).unwrap();
}

/// What `tick` prints, called a number of times.
fn ticks(machine: &mut Machine, count: usize) -> String {
    for _ in 0..count {
        let tick = machine.global("tick");
        if let Err(error) = machine.call(tick, &[]) {
            panic!("{}", String::from_utf8_lossy(machine.heap.bytes(string_of(error.value))));
        }
    }
    String::from_utf8(machine.take_output()).unwrap()
}

/// A script whose state lives between calls: a thread suspended deep in its calls and in a numeric `for`, a walk of
/// `pairs` and one of `gfind` part-way, upvalues open on a suspended thread, a key removed mid-walk, and an
/// environment of its own.
const SCRIPT: &str = "
    local function deep(n) if n == 0 then return coroutine.yield('deep') or '' end return deep(n - 1) .. n end
    local worker = coroutine.create(function() for i = 1, 3 do print('worker', i, deep(4)) end return 'done' end)
    local t = {10, 20, 30, x = 'x', y = 'y'}
    local walk = coroutine.wrap(function() for k, v in pairs(t) do coroutine.yield(k, v) end end)
    local words = string.gfind('one two three four five', '%a+')
    local get, set
    local holder = coroutine.create(function()
        local v = 0
        get, set = function() return v end, function(x) v = x end
        while true do v = v + 1 coroutine.yield() end
    end)
    coroutine.resume(holder)
    local own = setmetatable({}, {__index = _G})
    local function counter() count = (count or 0) + 1 return count end
    setfenv(counter, own)
    function tick()
        print(coroutine.resume(worker), coroutine.status(worker))
        print('walk', pcall(walk))
        t.y = nil
        print('word', words())
        coroutine.resume(holder)
        set(get() * 2)
        print('held', get(), counter(), rawget(_G, 'count'), tostring(t) == tostring(t))
    end
";

#[test]
fn a_restored_state_runs_on_as_the_saved_one_would() {
    let mut original = machine();
    run(&mut original, SCRIPT);
    ticks(&mut original, 2);
    let saved = original.save().unwrap();
    let mut restored = machine();
    restored.restore(&saved).unwrap();
    assert_eq!(ticks(&mut restored, 4), ticks(&mut original, 4));
}

/// Everything keeps its place, so a restored state is saved as the bytes it was restored from, and `tostring`
/// writes a table the same.
#[test]
fn a_restored_state_saves_as_the_same_bytes_and_names_tables_the_same() {
    let mut original = machine();
    run(&mut original, SCRIPT);
    run(&mut original, "named = tostring({})");
    ticks(&mut original, 3);
    let saved = original.save().unwrap();
    let mut restored = machine();
    restored.restore(&saved).unwrap();
    assert_eq!(restored.save().unwrap(), saved);
    let (before, after) = (original.global("named"), restored.global("named"));
    assert_eq!(original.heap.bytes(string_of(before)), restored.heap.bytes(string_of(after)));
}

fn string_of(value: Value) -> crate::StringId {
    let Value::String(string) = value else { panic!("{value:?} is a string") };
    string
}

#[test]
fn a_restored_machine_keeps_its_own_random_source() {
    let mut original = machine();
    run(&mut original, "function tick() print(math.random(1, 10)) end");
    let saved = original.save().unwrap();
    let mut restored = Machine::new();
    restored.open_base();
    restored.open_table();
    restored.open_string();
    restored.open_math(|| 0.95);
    restored.restore(&saved).unwrap();
    assert_eq!((ticks(&mut original, 1), ticks(&mut restored, 1)), ("6\n".into(), "10\n".into()));
}

fn save_from_lua(machine: &mut Machine, _: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    let error = machine.save().unwrap_err();
    Ok(Outcome::Return(vec![machine.string(error.to_string())]))
}

#[test]
fn a_state_is_saved_and_restored_only_between_runs() {
    let mut machine = machine();
    let native = machine.register_native("save", save_from_lua);
    let save = machine.native_function(native, Vec::new());
    let said = machine.call(save, &[]).unwrap();
    let text = String::from_utf8_lossy(machine.heap.bytes(string_of(said[0]))).into_owned();
    assert_eq!(text, StateError::RunUnderway.to_string());
}

#[test]
fn a_state_calling_a_native_the_machine_lacks_is_refused() {
    let saved = machine().save().unwrap();
    let mut bare = Machine::new();
    assert!(matches!(bare.restore(&saved), Err(StateError::UnknownNative(_))));
}

fn nothing(_: &mut Machine, _: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    Ok(Outcome::Return(Vec::new()))
}

/// A save names natives by name, so two of one name cannot both be called by a saved state.
#[test]
fn natives_sharing_a_name_are_refused() {
    let mut machine = Machine::new();
    let first = machine.register_native("same", nothing);
    let second = machine.register_native("same", nothing);
    let (first, second) = (machine.native_function(first, Vec::new()), machine.native_function(second, Vec::new()));
    machine.set_global("first", first);
    machine.set_global("second", second);
    assert_eq!(machine.save(), Err(StateError::SharedName("same".into())));
}

/// A damaged state is refused whole: the machine is as it was.
#[test]
fn a_damaged_state_is_refused_and_changes_nothing() {
    let mut original = machine();
    run(&mut original, SCRIPT);
    let saved = original.save().unwrap();
    let mut other = machine();
    run(&mut other, "function tick() print('other') end");
    for damaged in [&saved[..saved.len() / 2], &saved[1..], b"not a state"] {
        assert!(matches!(other.restore(damaged), Err(StateError::Damaged(_))));
    }
    let mut longer = saved.clone();
    longer.push(0);
    assert_eq!(other.restore(&longer), Err(StateError::Damaged("bytes after its end")));
    assert_eq!(ticks(&mut other, 1), "other\n");
}

/// A state keeps the places the collector freed and its count of bytes, so a restored one makes the same places and
/// collects when the saved one would.
#[test]
fn a_collected_state_restored_makes_and_collects_as_the_saved_one_would() {
    let mut original = machine();
    let script = "
        local weak = setmetatable({}, {__mode = 'v'})
        function tick()
            local made = {}
            for i = 1, 2000 do made[math.mod(i, 5)] = {i} weak[math.mod(i, 3)] = made[math.mod(i, 5)] end
            print(tostring(made[1]), weak[0] and weak[0][1], gcinfo())
        end
    ";
    run(&mut original, script);
    ticks(&mut original, 2);
    original.collect_garbage();
    run(&mut original, "local churn = {} for i = 1, 300 do churn[i] = {} end");
    let saved = original.save().unwrap();
    let mut restored = machine();
    restored.restore(&saved).unwrap();
    assert_eq!(restored.save().unwrap(), saved);
    assert_eq!(ticks(&mut restored, 4), ticks(&mut original, 4));
}
