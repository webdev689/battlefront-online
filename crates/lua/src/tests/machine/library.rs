//! The base library, called from the host or from functions compiled by 5.0.0, each expectation as 5.0.2 gives it
//! unless a test says otherwise.

use super::super::chunks::{abc, abx, asbx};
use super::{Build, returned, shown, text};
use crate::Opcode::*;
use crate::{Constant, FunctionId, LuaError, Machine, Outcome, Value};

fn base() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine
}

/// What a global function gives for its arguments, called from the host: its results as `shown` writes them, or
/// "error" and the message.
fn called(machine: &mut Machine, name: &str, arguments: &[Value]) -> Vec<String> {
    let function = machine.global(name);
    match machine.call(function, arguments) {
        Ok(values) => shown(machine, &values),
        Err(error) => vec!["error".into(), error.message(&machine.heap)],
    }
}

/// A table of a list's values, then of these fields.
fn table(machine: &mut Machine, list: &[Value], fields: &[(&str, Value)]) -> Value {
    let table = machine.heap.new_table();
    for (index, &value) in list.iter().enumerate() {
        machine.heap.table_mut(table).set(Value::Number(index as f64 + 1.0), value).unwrap();
    }
    for &(name, value) in fields {
        let key = machine.string(name);
        machine.heap.table_mut(table).set(key, value).unwrap();
    }
    Value::Table(table)
}

/// Claude's call: a base but 10 is read as 32-bit Windows' `strtoul` reads it, the game's own machine, from
/// Microsoft's published source (unchecked on Windows itself); 64-bit `strtoul` reads past 4294967295.
#[test]
fn tonumber_reads_a_base_but_10_as_32_bit_windows_strtoul_does() {
    let mut machine = base();
    let cases: [(&str, f64, &str); 10] = [
        ("ff", 16.0, "255"),
        (" -0x10 ", 16.0, "4294967280"),
        ("100000000", 16.0, "4294967295"),
        ("-100000000", 16.0, "1"),
        ("z", 36.0, "35"),
        ("12\0zz", 16.0, "18"),
        (" 10\t", 2.0, "2"),
        ("0x", 16.0, "nil"),
        ("1 2", 8.0, "nil"),
        ("9", 8.5, "nil"),
    ];
    for (text, base, expected) in cases {
        let text = machine.string(text);
        assert_eq!(called(&mut machine, "tonumber", &[text, Value::Number(base)]), [expected], "{base}");
    }
    let (ten, spaced) = (Value::Number(10.0), machine.string(" 0x10 "));
    // Held across the calls below, which the collector may run in.
    machine.keep(spaced);
    assert_eq!(called(&mut machine, "tonumber", &[ten, Value::Number(16.0)]), ["16"]);
    assert_eq!(called(&mut machine, "tonumber", &[spaced]), ["nil"]);
    let error = called(&mut machine, "tonumber", &[ten, Value::Number(37.0)]);
    assert_eq!(error, ["error", "bad argument #2 to `tonumber' (base out of range)"]);
}

#[expect(clippy::unnecessary_wraps, reason = "a native's signature")]
fn shout(machine: &mut Machine, _: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    Ok(Outcome::Return(vec![machine.string("T!")]))
}

#[test]
fn tostring_writes_a_value_as_5_0_does_or_calls_its_metatable_s_tostring() {
    let mut machine = base();
    let values = [Value::Nil, Value::Boolean(true), Value::Number(1.0 / 3.0), Value::Number(-0.0)];
    let written: Vec<_> = values.iter().map(|&value| called(&mut machine, "tostring", &[value])).collect();
    assert_eq!(written.concat(), ["\"nil\"", "\"true\"", "\"0.33333333333333\"", "\"-0\""]);
    // A table is written by its place in the heap, as 32-bit Windows writes a pointer: eight hexadecimal digits.
    let plain = table(&mut machine, &[], &[]);
    let [shown] = &called(&mut machine, "tostring", &[plain])[..] else { panic!("one result") };
    let digits = shown.trim_matches('"').strip_prefix("table: ").unwrap();
    assert!(digits.len() == 8 && digits.bytes().all(|digit| digit.is_ascii_digit() || b"ABCDEF".contains(&digit)));
    let native = machine.register_native("shout", shout);
    let shout = machine.native_function(native, Vec::new());
    let metatable = table(&mut machine, &[], &[("__tostring", shout)]);
    let Value::Table(metatable) = metatable else { unreachable!() };
    let Value::Table(object) = table(&mut machine, &[], &[]) else { unreachable!() };
    machine.heap.table_mut(object).set_metatable(Some(metatable));
    assert_eq!(called(&mut machine, "tostring", &[Value::Table(object)]), ["\"T!\""]);
}

#[expect(clippy::unnecessary_wraps, reason = "a native's signature")]
fn numbers_only(_: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    Ok(Outcome::Return(arguments.into_iter().filter(|value| matches!(value, Value::Number(_))).collect()))
}

/// Each value is written as it goes, as `fputs` writes it, as far as its first NUL, the tab before it once it is
/// written out; so a failure leaves a line part written.
#[test]
fn print_writes_through_the_global_tostring_as_it_goes() {
    let mut machine = base();
    let text = machine.string("a\0b");
    let values = [Value::Number(1.0), text, Value::Nil, Value::Boolean(true)];
    assert!(called(&mut machine, "print", &values).is_empty());
    assert_eq!(machine.take_output(), b"1\ta\tnil\ttrue\n");
    let native = machine.register_native("numbers only", numbers_only);
    let numbers_only = machine.native_function(native, Vec::new());
    machine.set_global("tostring", numbers_only);
    let error = called(&mut machine, "print", &[Value::Number(2.0), Value::Boolean(false)]);
    assert_eq!(error, ["error", "`tostring' must return a string to `print'"]);
    assert_eq!(machine.take_output(), b"2");
}

/// The length is the field `n` if a number not below 0, cut as C casts it to `int`, else the values counted from 1.
#[test]
fn unpack_takes_a_list_length_as_5_0_takes_it() {
    let mut machine = base();
    let list = [1.0, 2.0, 3.0].map(Value::Number);
    let lengths = [Value::Number(2.0), machine.string("1"), Value::Number(-1.0), Value::Number(1e10)];
    // Held across the calls below, which the collector may run in.
    machine.keep(lengths[1]);
    let mut unpacked = Vec::new();
    for length in lengths {
        let list = table(&mut machine, &list, &[("n", length)]);
        unpacked.push(called(&mut machine, "unpack", &[list]).join(" "));
    }
    assert_eq!(unpacked, ["1 2", "1", "1 2 3", "1 2 3"]);
    let too_long = table(&mut machine, &[], &[("n", Value::Number(2048.0))]);
    let error = called(&mut machine, "unpack", &[too_long]);
    assert_eq!(error, ["error", "stack overflow (table too big to unpack)"]);
}

/// The first call gives the global `ipairs` read raw, to step a `for` with; a step is any call given an index, nil
/// too.
#[test]
fn ipairs_steps_with_the_global_ipairs_to_the_first_nil() {
    let mut machine = base();
    let list = table(&mut machine, &[Value::Number(5.0), Value::Number(6.0)], &[]);
    let ipairs = machine.global("ipairs");
    let started = machine.call(ipairs, &[list]).unwrap();
    assert_eq!(started, [ipairs, list, Value::Number(0.0)]);
    assert_eq!(called(&mut machine, "ipairs", &[list, Value::Nil]), ["1", "5"]);
    assert_eq!(called(&mut machine, "ipairs", &[list, Value::Number(1.0)]), ["2", "6"]);
    assert!(called(&mut machine, "ipairs", &[list, Value::Number(2.0)]).is_empty());
}

#[test]
fn assert_gives_its_first_value_or_raises_its_message() {
    let mut machine = base();
    assert_eq!(called(&mut machine, "assert", &[Value::Number(1.0), Value::Number(2.0)]), ["1"]);
    assert_eq!(called(&mut machine, "assert", &[Value::Boolean(false)]), ["error", "assertion failed!"]);
    let message = machine.string("cut\0off");
    assert_eq!(called(&mut machine, "assert", &[Value::Nil, message]), ["error", "cut"]);
    assert_eq!(called(&mut machine, "assert", &[]), ["error", "bad argument #1 to `assert' (value expected)"]);
}

/// `pcall(pcall, f)` is two protected calls: each puts `true` before what the one inside gives.
#[test]
fn protected_calls_one_inside_another_each_give_their_own_true() {
    let mut machine = base();
    let (pcall, error, z) = (machine.global("pcall"), machine.global("error"), machine.string("z"));
    assert_eq!(called(&mut machine, "pcall", &[error, z]), ["false", "\"z\""]);
    assert_eq!(called(&mut machine, "pcall", &[pcall, error, z]), ["true", "false", "\"z\""]);
    assert_eq!(called(&mut machine, "pcall", &[pcall, pcall, error, z]), ["true", "true", "false", "\"z\""]);
    let failed = called(&mut machine, "pcall", &[pcall]);
    assert_eq!(failed, ["false", "\"bad argument #1 to `pcall' (value expected)\""]);
}

/// A handler that fails is called again on its own error, as 5.0 does; one that is no function fails at once.
/// Compiled from:
/// local n = 0
/// local function handler(e) n = n + 1 if n < 3 then error("again") end return "handled " .. e end
/// local a, b = xpcall(function() error("x") end, handler)
/// local c, d = xpcall(function() error("x") end, 42)
/// local e, f, g = xpcall(function() return 1, 2 end, handler)
/// return a, b, n, c, d, e, f, g
#[test]
fn xpcall_gives_what_its_handler_makes_of_an_error() {
    let raise = |line| {
        Build::new(2).constants(&[text("error"), text("x")]).code(&[
            (line, abx(GetGlobal, 0, 0)),
            (line, abx(LoadConstant, 1, 1)),
            (line, abc(Call, 0, 2, 1)),
            (line, abc(Return, 0, 1, 0)),
        ])
    };
    let program = Build::new(17)
        .constants(&[Constant::Number(0.0), text("xpcall"), Constant::Number(42.0)])
        .locals(&[
            ("n", 1, 24),
            ("handler", 1, 24),
            ("a", 7, 24),
            ("b", 7, 24),
            ("c", 11, 24),
            ("d", 11, 24),
            ("e", 15, 24),
            ("f", 15, 24),
            ("g", 15, 24),
        ])
        .function(
            Build::new(3)
                .parameters(1)
                .upvalues(1)
                .constants(&[
                    Constant::Number(1.0),
                    Constant::Number(3.0),
                    text("error"),
                    text("again"),
                    text("handled "),
                ])
                .locals(&[("e", 0, 13)])
                .code(&[
                    (2, abc(GetUpvalue, 1, 0, 0)),
                    (2, abc(Add, 1, 1, 250)),
                    (2, abc(SetUpvalue, 1, 0, 0)),
                    (2, abc(GetUpvalue, 1, 0, 0)),
                    (2, abc(LessThan, 0, 1, 251)),
                    (2, asbx(Jump, 0, 3)),
                    (2, abx(GetGlobal, 1, 2)),
                    (2, abx(LoadConstant, 2, 3)),
                    (2, abc(Call, 1, 2, 1)),
                    (2, abx(LoadConstant, 1, 4)),
                    (2, abc(Move, 2, 0, 0)),
                    (2, abc(Concatenate, 1, 1, 2)),
                    (2, abc(Return, 1, 2, 0)),
                    (2, abc(Return, 0, 1, 0)),
                ]),
        )
        .function(raise(3))
        .function(raise(4))
        .function(Build::new(2).constants(&[Constant::Number(1.0), Constant::Number(2.0)]).code(&[
            (5, abx(LoadConstant, 0, 0)),
            (5, abx(LoadConstant, 1, 1)),
            (5, abc(Return, 0, 3, 0)),
            (5, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(LoadConstant, 0, 0)),
            (2, abx(Closure, 1, 0)),
            (2, abc(Move, 0, 0, 0)),
            (3, abx(GetGlobal, 2, 1)),
            (3, abx(Closure, 3, 1)),
            (3, abc(Move, 4, 1, 0)),
            (3, abc(Call, 2, 3, 3)),
            (4, abx(GetGlobal, 4, 1)),
            (4, abx(Closure, 5, 2)),
            (4, abx(LoadConstant, 6, 2)),
            (4, abc(Call, 4, 3, 3)),
            (5, abx(GetGlobal, 6, 1)),
            (5, abx(Closure, 7, 3)),
            (5, abc(Move, 8, 1, 0)),
            (5, abc(Call, 6, 3, 4)),
            (6, abc(Move, 9, 2, 0)),
            (6, abc(Move, 10, 3, 0)),
            (6, abc(Move, 11, 0, 0)),
            (6, abc(Move, 12, 4, 0)),
            (6, abc(Move, 13, 5, 0)),
            (6, abc(Move, 14, 6, 0)),
            (6, abc(Move, 15, 7, 0)),
            (6, abc(Move, 16, 8, 0)),
            (6, abc(Return, 9, 9, 0)),
            (6, abc(Return, 0, 1, 0)),
        ]);
    let handled = ["false", "\"handled story:2: again\"", "3"];
    let unhandled = ["false", "\"error in error handling\""];
    assert_eq!(returned(program), [&handled[..], &unhandled[..], &["true", "1", "2"]].concat());
}

/// Levels are counted as 5.0 counts them, a call lost to `return f()` among them. Compiled from:
/// local getfenv, pcall = getfenv, pcall
/// local function inner() return getfenv(2) end
/// local function outer() return inner() end
/// local _, lost = pcall(outer)
/// return lost
#[test]
fn a_level_lost_to_a_tail_call_is_counted() {
    let inner = Build::new(2).upvalues(1).constants(&[Constant::Number(2.0)]).code(&[
        (2, abc(GetUpvalue, 0, 0, 0)),
        (2, abx(LoadConstant, 1, 0)),
        (2, abc(TailCall, 0, 2, 0)),
        (2, abc(Return, 0, 0, 0)),
        (2, abc(Return, 0, 1, 0)),
    ]);
    let outer = Build::new(2).upvalues(1).code(&[
        (3, abc(GetUpvalue, 0, 0, 0)),
        (3, abc(TailCall, 0, 1, 0)),
        (3, abc(Return, 0, 0, 0)),
        (3, abc(Return, 0, 1, 0)),
    ]);
    let program = Build::new(6)
        .constants(&[text("getfenv"), text("pcall")])
        .locals(&[
            ("getfenv", 2, 10),
            ("pcall", 2, 10),
            ("inner", 2, 10),
            ("outer", 4, 10),
            ("_", 9, 10),
            ("lost", 9, 10),
        ])
        .function(inner)
        .function(outer)
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(GetGlobal, 1, 1)),
            (2, abx(Closure, 2, 0)),
            (2, abc(Move, 0, 0, 0)),
            (3, abx(Closure, 3, 1)),
            (3, abc(Move, 0, 2, 0)),
            (4, abc(Move, 4, 1, 0)),
            (4, abc(Move, 5, 3, 0)),
            (4, abc(Call, 4, 2, 3)),
            (5, abc(Return, 5, 2, 0)),
            (5, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["\"story:2: no function environment for tail call at level 2\""]);
}

/// `setfenv` sets a function's globals and a level's, but not a native's. Compiled from:
/// local getfenv, setfenv, pcall = getfenv, setfenv, pcall
/// local _, native = pcall(setfenv, print, {})
/// local function f() return x end
/// setfenv(f, { x = "f's own" })
/// local env = { x = "the chunk's" }
/// setfenv(1, env)
/// return native, f(), x, getfenv(1) == env, getfenv(0) == env
#[test]
fn getfenv_and_setfenv_reach_functions_and_levels_but_not_natives() {
    let own = Build::new(2).constants(&[text("x")]).code(&[
        (3, abx(GetGlobal, 0, 0)),
        (3, abc(Return, 0, 2, 0)),
        (3, abc(Return, 0, 1, 0)),
    ]);
    let program = Build::new(13)
        .constants(&[
            text("getfenv"),
            text("setfenv"),
            text("pcall"),
            text("print"),
            text("x"),
            text("f's own"),
            text("the chunk's"),
            Constant::Number(1.0),
            Constant::Number(0.0),
        ])
        .locals(&[
            ("getfenv", 3, 39),
            ("setfenv", 3, 39),
            ("pcall", 3, 39),
            ("_", 8, 39),
            ("native", 8, 39),
            ("f", 8, 39),
            ("env", 16, 39),
        ])
        .function(own)
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(GetGlobal, 1, 1)),
            (1, abx(GetGlobal, 2, 2)),
            (2, abc(Move, 3, 2, 0)),
            (2, abc(Move, 4, 1, 0)),
            (2, abx(GetGlobal, 5, 3)),
            (2, abc(NewTable, 6, 0, 0)),
            (2, abc(Call, 3, 4, 3)),
            (3, abx(Closure, 5, 0)),
            (4, abc(Move, 6, 1, 0)),
            (4, abc(Move, 7, 5, 0)),
            (4, abc(NewTable, 8, 0, 1)),
            (4, abc(SetTable, 8, 254, 255)),
            (4, abc(Call, 6, 3, 1)),
            (5, abc(NewTable, 6, 0, 1)),
            (5, abc(SetTable, 6, 254, 256)),
            (6, abc(Move, 7, 1, 0)),
            (6, abx(LoadConstant, 8, 7)),
            (6, abc(Move, 9, 6, 0)),
            (6, abc(Call, 7, 3, 1)),
            (7, abc(Move, 7, 4, 0)),
            (7, abc(Move, 8, 5, 0)),
            (7, abc(Call, 8, 1, 2)),
            (7, abx(GetGlobal, 9, 4)),
            (7, abc(Move, 10, 0, 0)),
            (7, abx(LoadConstant, 11, 7)),
            (7, abc(Call, 10, 2, 2)),
            (7, abc(Equal, 1, 10, 6)),
            (7, asbx(Jump, 0, 1)),
            (7, abc(LoadBoolean, 10, 0, 1)),
            (7, abc(LoadBoolean, 10, 1, 0)),
            (7, abc(Move, 11, 0, 0)),
            (7, abx(LoadConstant, 12, 8)),
            (7, abc(Call, 11, 2, 2)),
            (7, abc(Equal, 1, 11, 6)),
            (7, asbx(Jump, 0, 1)),
            (7, abc(LoadBoolean, 11, 0, 1)),
            (7, abc(LoadBoolean, 11, 1, 0)),
            (7, abc(Return, 7, 6, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [
            "\"`setfenv\' cannot change environment of given function\"",
            "\"f\'s own\"",
            "\"the chunk\'s\"",
            "true",
            "false"
        ]
    );
}

/// Level 0 is the running thread, whose globals the natives use: `print` finds no `tostring` in a new table.
#[test]
fn setfenv_at_level_0_gives_the_running_thread_its_globals() {
    let mut machine = base();
    let (fresh, print) = (table(&mut machine, &[], &[]), machine.global("print"));
    // Held across the calls below, which the collector may run in.
    machine.keep(print);
    assert!(called(&mut machine, "setfenv", &[Value::Number(0.0), fresh]).is_empty());
    assert_eq!(Value::Table(machine.globals()), fresh);
    let error = machine.call(print, &[Value::Number(1.0)]).unwrap_err();
    assert_eq!(error.message(&machine.heap), "attempt to call a nil value");
}

#[test]
fn the_globals_name_the_version_and_themselves() {
    let mut machine = base();
    let version = machine.global("_VERSION");
    assert_eq!(shown(&machine, &[version]), ["\"Lua 5.0.2\""]);
    assert_eq!(machine.global("_G"), Value::Table(machine.globals()));
    let wrong = machine.string("x");
    let error = called(&mut machine, "collectgarbage", &[wrong]);
    assert_eq!(error, ["error", "bad argument #1 to `collectgarbage' (number expected, got string)"]);
}
