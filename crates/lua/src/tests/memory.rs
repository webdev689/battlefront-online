//! A limit on the bytes in use, met as Lua 5.0.2 meets an allocator that fails past one, each expectation as 5.0.2
//! gives it unless a test says otherwise.

use crate::{Machine, Value, compile};

/// A machine with the libraries and a limit of `room` bytes past those in use.
fn machine(room: u64) -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_table();
    machine.open_string();
    let kilobytes = run(&mut machine, "return gcinfo()").unwrap()[0];
    let Value::Number(kilobytes) = kilobytes else { unreachable!() };
    machine.set_memory_limit(kilobytes as u64 * 1024 + room);
    machine
}

fn run(machine: &mut Machine, source: &str) -> Result<Vec<Value>, crate::LuaError> {
    let function = machine.load(compile(source.as_bytes(), b"=test").unwrap(), b"=test", None);
    machine.call(function, &[])
}

/// What a chunk prints, run from the host.
fn printed(machine: &mut Machine, source: &str) -> String {
    if let Err(error) = run(machine, source) {
        let output = String::from_utf8_lossy(&machine.take_output()).into_owned();
        panic!("{} after {output:?}", error.message(&machine.heap));
    }
    String::from_utf8(machine.take_output()).unwrap()
}

/// A script that would hold more meets "not enough memory", which `pcall` catches, and `xpcall` gives without
/// calling its handler; a thread that meets it ends with it; a string too long, or a long copy, is refused before
/// it is made, though a capture that is a string held already is given.
#[test]
fn a_script_past_the_limit_meets_not_enough_memory() {
    let mut machine = machine(200_000);
    let source = "
        local function handler(m) return 'handled: ' .. tostring(m) end
        local keep = {}
        print(pcall(function() for i = 1, 1e9 do keep[i] = {i} end end))
        print(xpcall(function() local t = {} for i = 1, 1e9 do t[i] = i end end, handler))
        keep = nil collectgarbage()
        print(pcall(string.rep, 'x', 1e7))
        local co = coroutine.create(function() local t = {} for i = 1, 1e9 do t[i] = {} end end)
        print(coroutine.resume(co))
        co = nil collectgarbage()
        local s = 'abc' print(pcall(function() for i = 1, 30 do s = s .. s end end))
        s = nil collectgarbage()
        print(pcall(string.gsub, string.rep('x', 1000), 'x', string.rep('y', 1000)))
        collectgarbage()
        local long = string.rep('x', 60000)
        print(pcall(table.concat, {long, long, long, long}))
        print(pcall(string.format, string.rep('%s', 4), long, long, long, long))
        local longer = long .. long
        print(pcall(string.upper, longer))
        print(pcall(string.find, longer, '(.*)x'))
        local _, _, all = string.find(longer, '(.*)') print(all == longer)
    ";
    assert_eq!(printed(&mut machine, source), "false\tnot enough memory\n".repeat(10) + "true\n");
}

/// What is no longer reached is collected before a script meets the limit.
#[test]
fn garbage_is_collected_before_the_limit_is_met() {
    let mut machine = machine(50_000);
    let source = "local made = 0 for i = 1, 100000 do local t = {i, i .. ''} made = made + 1 end print(made)";
    assert_eq!(printed(&mut machine, source), "100000\n");
}

/// Claude's call: a run that meets the limit, still holding what it made, has a sixteenth more to handle the error;
/// past that it meets the error again, and what that let go is collected before it goes on.
#[test]
fn a_run_that_meets_the_limit_has_a_reserve_to_handle_it() {
    let mut machine = machine(160_000);
    let source = "
        local keep = {}
        local ok, message = pcall(function() for i = 1, 1e9 do keep[i] = {} end end)
        local said = {} for i = 1, 100 do said[i] = message .. ' ' .. i end
        print(said[100])
        print(pcall(function() local more = {} for i = 1, 1e9 do more[i] = {} end end))
        print(xpcall(function() local t = {} for i = 1, 1e9 do t[i] = {} end end, function() return {} end))
    ";
    let expected = "not enough memory 100\nfalse\tnot enough memory\nfalse\tnot enough memory\n";
    assert_eq!(printed(&mut machine, source), expected);
}

/// A call from the host that meets the limit fails with the error; once what it held is let go, the next runs.
#[test]
fn the_host_meets_the_error_and_the_next_call_runs_once_memory_is_freed() {
    let mut machine = machine(100_000);
    let error = run(&mut machine, "held = {} for i = 1, 1e9 do held[i] = {} end").unwrap_err();
    assert!(error.is_out_of_memory());
    assert_eq!(error.message(&machine.heap), "not enough memory");
    assert!(run(&mut machine, "local t = {} for i = 1, 1e9 do t[i] = {} end").unwrap_err().is_out_of_memory());
    run(&mut machine, "held = nil collectgarbage()").unwrap();
    assert_eq!(printed(&mut machine, "local t = {} for i = 1, 1000 do t[i] = {} end print(table.getn(t))"), "1000\n");
    let raised = run(&mut machine, "error('not enough memory')").unwrap_err();
    assert!(!raised.is_out_of_memory());
}
