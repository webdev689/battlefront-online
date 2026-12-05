//! Garbage collected as Lua 5.0.2 collects it, each expectation as 5.0.2 gives it unless a test says otherwise.

use crate::{Kept, Machine, Value, compile};

fn machine() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_table();
    machine.open_string();
    machine.open_math(|| 0.5);
    machine
}

/// What a chunk prints, run from the host.
fn printed(machine: &mut Machine, source: &str) -> String {
    let function = machine.load(compile(source.as_bytes(), b"=test").unwrap(), b"=test", None);
    if let Err(error) = machine.call(function, &[]) {
        panic!("{}", error.message(&machine.heap));
    }
    String::from_utf8(machine.take_output()).unwrap()
}

#[test]
fn garbage_made_during_a_run_is_collected_as_it_runs() {
    let mut machine = machine();
    let source = "
        for i = 1, 200000 do local t, s, f = {i}, 'x' .. i, function() return i end end
        print(gcinfo() < 1000)
    ";
    assert_eq!(printed(&mut machine, source), "true\n");
}

/// A table whose metatable's `__mode` holds `k` or `v`, before any NUL, loses the entries whose keys or values only
/// it reaches; a string is never weak; and a value its weak key no longer reaches outlives one collection.
#[test]
fn weak_tables_lose_what_only_they_reach() {
    let mut machine = machine();
    let source = "
        local function count(t) local n = 0 for _ in pairs(t) do n = n + 1 end return n end
        local k = setmetatable({}, {__mode = 'k'})
        local v = setmetatable({}, {__mode = 'v'})
        local kv = setmetatable({}, {__mode = 'kv'})
        local nul = setmetatable({}, {__mode = '\\0k'})
        local held = {}
        k[held] = 1 k[{}] = 2 k.s = {} k[function() end] = 3
        v[1] = held v[2] = {} v[3] = 'str' v.x = {} v.y = print
        kv[held] = held kv[{}] = 1 kv[1] = {} kv.a = 'b'
        nul[{}] = 1
        collectgarbage()
        print(count(k), k[held], k.s ~= nil)
        print(count(v), v[1] == held, v[2], v[3], v.x, v.y == print)
        print(count(kv), kv[held] == held, kv[1], kv.a)
        print(count(nul))
        local inner = setmetatable({}, {__mode = 'v'})
        local outer = setmetatable({}, {__mode = 'k'})
        do local key, value = {}, {} outer[key] = value inner[1] = value end
        collectgarbage()
        print(count(outer), inner[1] ~= nil)
        collectgarbage()
        print(count(outer), inner[1] ~= nil)
    ";
    let expected = "2\t1\ttrue\n3\ttrue\tnil\tstr\tnil\ttrue\n2\ttrue\tnil\tb\n1\n0\ttrue\n0\tfalse\n";
    assert_eq!(printed(&mut machine, source), expected);
}

/// A walk goes on over a weak table that loses entries part-way, from a key whose value went as from one set to nil.
#[test]
fn a_walk_goes_on_over_a_weak_table_losing_entries() {
    let mut machine = machine();
    let source = "
        local w = setmetatable({}, {__mode = 'v'})
        for i = 1, 5 do w[i] = {} end
        w.keep = w
        local seen = 0
        for key, value in pairs(w) do seen = seen + 1 collectgarbage() end
        print(seen, w[1], w.keep == w)
    ";
    assert_eq!(printed(&mut machine, source), "2\tnil\ttrue\n");
}

/// Claude's call: what is made next takes the lowest place freed, so a run makes the same places each time and
/// `tostring` names them alike.
#[test]
fn what_is_made_next_takes_the_lowest_place_freed() {
    let mut machine = machine();
    let source = "
        local before = tostring({})
        local function body() end
        local thread = tostring(coroutine.create(body))
        collectgarbage()
        print(tostring({}) == before, tostring(coroutine.create(body)) == thread)
    ";
    assert_eq!(printed(&mut machine, source), "true\ttrue\n");
}

/// A thread no longer reached is freed, its open upvalues closed on their values, so its closures go on.
#[test]
fn a_thread_freed_leaves_its_closures_their_values() {
    let mut machine = machine();
    let source = "
        local get, set
        local thread = coroutine.create(function()
            local x = {name = 'kept'}
            get, set = function() return x end, function(value) x = value end
            coroutine.yield()
        end)
        coroutine.resume(thread)
        thread = nil
        collectgarbage()
        print(get().name)
        set({name = 'set'})
        collectgarbage()
        print(get().name)
    ";
    assert_eq!(printed(&mut machine, source), "kept\nset\n");
}

/// Claude's call: a collection runs where no native holds values the collector does not see: inside a coroutine
/// resumed from Lua, as in 5.0, but not inside a function `table.sort` calls, where it waits until `sort` returns.
#[test]
fn a_collection_waits_while_a_native_holds_values() {
    let mut machine = machine();
    let source = "
        local w = setmetatable({}, {__mode = 'k'})
        local inside = coroutine.wrap(function() w[{}] = 1 collectgarbage() return next(w) == nil end)
        print(inside())
        local during
        w[{}] = 1
        table.sort({2, 1}, function(a, b) collectgarbage() during = next(w) == nil return a < b end)
        print(during, next(w) == nil)
    ";
    assert_eq!(printed(&mut machine, source), "true\nfalse\ttrue\n");
}

/// `gcinfo` gives the kilobytes in use and those that set off the next collection: twice what was live after one,
/// what `collectgarbage` asked, or -1 for never, as C's `int` holds it.
#[test]
fn gcinfo_gives_the_kilobytes_in_use_and_those_that_set_off_a_collection() {
    let mut machine = machine();
    let source = "
        collectgarbage()
        local used, limit = gcinfo()
        print(limit == 2 * used or limit == 2 * used + 1)
        collectgarbage(10000) print(({gcinfo()})[2])
        collectgarbage(-1) print(({gcinfo()})[2])
        print(pcall(collectgarbage, 'x'))
    ";
    let expected = "true\n10000\n-1\nfalse\tbad argument #1 to `collectgarbage' (number expected, got string)\n";
    assert_eq!(printed(&mut machine, source), expected);
}

/// The host keeps a value across runs by its number; a number released goes to the next value kept, and the value,
/// once collected, gives its place to the next made.
#[test]
fn the_host_keeps_values_across_runs_by_number() {
    let mut machine = machine();
    let table = Value::Table(machine.heap.new_table());
    let name = machine.string("name");
    let kept = machine.keep(table);
    let Value::Table(place) = table else { unreachable!() };
    machine.heap.set(place, name, name).unwrap();
    printed(&mut machine, "for i = 1, 1000 do local t = {} end collectgarbage()");
    assert_eq!(machine.kept(kept), table);
    assert_eq!(machine.heap.table(place).get(name), name);
    let other = machine.string("other");
    let other_kept = machine.keep(other);
    assert_eq!((kept, other_kept, machine.keep(Value::Nil)), (Kept(1), Kept(2), Kept(0)));
    machine.release(kept);
    machine.collect_garbage();
    assert_eq!(machine.kept(other_kept), other);
    assert_eq!(machine.keep(other), Kept(1));
    assert_eq!(Value::Table(machine.heap.new_table()), table);
}

/// A call holds the function and arguments it was given until it returns, so the host may read them after.
#[test]
fn a_call_holds_what_it_is_given_until_it_returns() {
    let mut machine = machine();
    let source = b"return function(t) t = nil collectgarbage() end";
    let chunk = machine.load(compile(source, b"=test").unwrap(), b"=test", None);
    let function = machine.call(chunk, &[]).unwrap()[0];
    let table = machine.heap.new_table();
    let name = machine.string("name");
    machine.heap.set(table, name, name).unwrap();
    machine.call(function, &[Value::Table(table)]).unwrap();
    assert_eq!(machine.heap.table(table).get(name), name);
}
