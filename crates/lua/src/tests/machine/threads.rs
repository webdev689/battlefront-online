//! Threads: a native yields, the host resumes, as 5.0.0's coroutines do.

use super::super::chunks::{abc, abx, asbx};
use super::{Build, loaded, shown, text};
use crate::Opcode::*;
use crate::{Constant, FunctionId, LuaError, Machine, Outcome, Resumed, Status, ThreadId, Value};

#[expect(clippy::unnecessary_wraps, reason = "a native's signature")]
fn yield_values(_: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    Ok(Outcome::Yield(arguments))
}

/// The function in a thread of its own, with the global `yield` a native yielding what it is given.
fn threaded(program: Build) -> (Machine, ThreadId) {
    let (mut machine, function) = loaded(program);
    let native = machine.register_native("yield", yield_values);
    let value = machine.native_function(native, Vec::new());
    machine.set_global("yield", value);
    let thread = machine.new_thread(function);
    (machine, thread)
}

/// What a resume gives: whether the thread yielded or returned, and its values, or the error's message.
fn resumed(machine: &mut Machine, thread: ThreadId, arguments: &[Value]) -> Vec<String> {
    match machine.resume(thread, arguments) {
        Ok(Resumed::Yielded(values)) => [vec!["yielded".into()], shown(machine, &values)].concat(),
        Ok(Resumed::Returned(values)) => [vec!["returned".into()], shown(machine, &values)].concat(),
        Err(error) => vec!["error".into(), error.message(&machine.heap)],
    }
}

/// Compiled from:
/// local a, b = yield(1, 2)
/// return a + b
#[test]
fn a_thread_yields_and_is_resumed_with_values_until_it_returns() {
    let program = Build::new(3)
        .constants(&[text("yield"), Constant::Number(1.0), Constant::Number(2.0)])
        .locals(&[("a", 4, 6), ("b", 4, 6)])
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(LoadConstant, 1, 1)),
            (1, abx(LoadConstant, 2, 2)),
            (1, abc(Call, 0, 3, 3)),
            (2, abc(Add, 2, 0, 1)),
            (2, abc(Return, 2, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, thread) = threaded(program);
    assert_eq!(machine.status(thread), Status::Suspended);
    assert_eq!(resumed(&mut machine, thread, &[]), ["yielded", "1", "2"]);
    assert_eq!(machine.status(thread), Status::Suspended);
    assert_eq!(resumed(&mut machine, thread, &[Value::Number(3.0), Value::Number(4.0)]), ["returned", "7"]);
    assert_eq!(machine.status(thread), Status::Dead);
    assert_eq!(resumed(&mut machine, thread, &[]), ["error", "cannot resume dead coroutine"]);
}

/// A yield from calls within calls, the last by `return yield(...)`. Compiled from:
/// local function inner(x) return yield(x * 2) end
/// local function outer(x) local y = inner(x) return y + 1 end
/// return outer(5)
#[test]
fn a_thread_yields_from_within_its_calls() {
    let program = Build::new(4)
        .constants(&[Constant::Number(5.0)])
        .locals(&[("inner", 0, 7), ("outer", 1, 7)])
        .function(
            Build::new(3).parameters(1).constants(&[text("yield"), Constant::Number(2.0)]).locals(&[("x", 0, 4)]).code(
                &[
                    (1, abx(GetGlobal, 1, 0)),
                    (1, abc(Multiply, 2, 0, 251)),
                    (1, abc(TailCall, 1, 2, 0)),
                    (1, abc(Return, 1, 0, 0)),
                    (1, abc(Return, 0, 1, 0)),
                ],
            ),
        )
        .function(
            Build::new(3)
                .parameters(1)
                .upvalues(1)
                .constants(&[Constant::Number(1.0)])
                .locals(&[("x", 0, 5), ("y", 3, 5)])
                .code(&[
                    (2, abc(GetUpvalue, 1, 0, 0)),
                    (2, abc(Move, 2, 0, 0)),
                    (2, abc(Call, 1, 2, 2)),
                    (2, abc(Add, 2, 1, 250)),
                    (2, abc(Return, 2, 2, 0)),
                    (2, abc(Return, 0, 1, 0)),
                ]),
        )
        .code(&[
            (1, abx(Closure, 0, 0)),
            (2, abx(Closure, 1, 1)),
            (2, abc(Move, 0, 0, 0)),
            (3, abc(Move, 2, 1, 0)),
            (3, abx(LoadConstant, 3, 0)),
            (3, abc(TailCall, 2, 2, 0)),
            (3, abc(Return, 2, 0, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, thread) = threaded(program);
    assert_eq!(resumed(&mut machine, thread, &[]), ["yielded", "10"]);
    assert_eq!(resumed(&mut machine, thread, &[Value::Number(3.0), Value::Number(4.0)]), ["returned", "4"]);
}

/// In 5.0 a protected call is a call of C, which no yield crosses. Compiled from:
/// local _, a = pcall(yield, 1)
/// local _, b = pcall(function() yield(1) end)
/// return a, b
#[test]
fn no_yield_crosses_a_protected_call() {
    let program = Build::new(6)
        .constants(&[text("pcall"), text("yield"), Constant::Number(1.0)])
        .locals(&[("_", 4, 10), ("a", 4, 10), ("_", 7, 10), ("b", 7, 10)])
        .function(Build::new(2).constants(&[text("yield"), Constant::Number(1.0)]).code(&[
            (2, abx(GetGlobal, 0, 0)),
            (2, abx(LoadConstant, 1, 1)),
            (2, abc(Call, 0, 2, 1)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(GetGlobal, 1, 1)),
            (1, abx(LoadConstant, 2, 2)),
            (1, abc(Call, 0, 3, 3)),
            (2, abx(GetGlobal, 2, 0)),
            (2, abx(Closure, 3, 0)),
            (2, abc(Call, 2, 2, 3)),
            (3, abc(Move, 4, 1, 0)),
            (3, abc(Move, 5, 3, 0)),
            (3, abc(Return, 4, 3, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, thread) = threaded(program);
    let refused = "attempt to yield across metamethod/C-call boundary";
    assert_eq!(
        resumed(&mut machine, thread, &[]),
        ["returned".into(), format!("\"{refused}\""), format!("\"{refused}\"")]
    );
}

/// Nor a metamethod. Compiled from:
/// local t = setmetatable({}, { __index = yield })
/// return t.x
#[test]
fn no_yield_crosses_a_metamethod() {
    let program = Build::new(4)
        .constants(&[text("setmetatable"), text("__index"), text("yield"), text("x")])
        .locals(&[("t", 6, 8)])
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(NewTable, 1, 0, 0)),
            (1, abc(NewTable, 2, 0, 1)),
            (1, abx(GetGlobal, 3, 2)),
            (1, abc(SetTable, 2, 251, 3)),
            (1, abc(Call, 0, 3, 2)),
            (2, abc(GetTable, 1, 0, 253)),
            (2, abc(Return, 1, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, thread) = threaded(program);
    let refused = "attempt to yield across metamethod/C-call boundary";
    assert_eq!(resumed(&mut machine, thread, &[]), ["error", refused]);
    assert_eq!(machine.status(thread), Status::Dead);
}

/// Nor a step of `for ... in`. Compiled from:
/// for k in yield do end
#[test]
fn no_yield_crosses_a_generic_for_step() {
    let program = Build::new(6)
        .constants(&[text("yield")])
        .locals(&[("(for generator)", 3, 5), ("(for state)", 3, 5), ("k", 3, 5)])
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(LoadNil, 1, 2, 0)),
            (1, asbx(GenericForPrepare, 0, 0)),
            (1, abc(GenericForLoop, 0, 0, 0)),
            (1, asbx(Jump, 0, -2)),
            (1, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, thread) = threaded(program);
    assert_eq!(resumed(&mut machine, thread, &[]), ["error", "attempt to yield across metamethod/C-call boundary"]);
}

/// A function the host calls, not resumes, cannot yield; a running thread cannot be resumed.
#[test]
fn only_a_resumed_suspended_thread_yields() {
    let program = Build::new(3)
        .constants(&[text("yield"), Constant::Number(1.0), Constant::Number(2.0)])
        .locals(&[("a", 4, 6), ("b", 4, 6)])
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(LoadConstant, 1, 1)),
            (1, abx(LoadConstant, 2, 2)),
            (1, abc(Call, 0, 3, 3)),
            (2, abc(Add, 2, 0, 1)),
            (2, abc(Return, 2, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, thread) = threaded(program);
    let function = machine.global("yield");
    let error = machine.call(function, &[]).unwrap_err();
    assert_eq!(error.message(&machine.heap), "attempt to yield across metamethod/C-call boundary");
    let main = machine.running();
    assert_eq!(resumed(&mut machine, main, &[]), ["error", "cannot resume non-suspended coroutine"]);
    assert_eq!(resumed(&mut machine, thread, &[]), ["yielded", "1", "2"]);
}
