//! The coroutine library, in functions compiled by 5.0.0, each expectation as 5.0.2 gives it.

use super::super::chunks::{abc, abx};
use super::{Build, returned, text};
use crate::Constant;
use crate::Opcode::*;

/// A thread yields, is resumed, then fails, its error placed where it stood; dead, it is not resumed. Compiled from:
/// local co = coroutine.create(function(a, b)
///   error("failed with " .. coroutine.yield(a + b))
/// end)
/// local r1, s1 = coroutine.resume(co, 1, 2)
/// local status1 = coroutine.status(co)
/// local r2, s2 = coroutine.resume(co, "x")
/// return r1, s1, status1, r2, s2, coroutine.status(co), coroutine.resume(co)
#[test]
fn a_thread_is_resumed_until_it_fails_and_is_dead_after() {
    let body = Build::new(6)
        .parameters(2)
        .constants(&[text("error"), text("failed with "), text("coroutine"), text("yield")])
        .locals(&[("a", 0, 8), ("b", 0, 8)])
        .code(&[
            (2, abx(GetGlobal, 2, 0)),
            (2, abx(LoadConstant, 3, 1)),
            (2, abx(GetGlobal, 4, 2)),
            (2, abc(GetTable, 4, 4, 253)),
            (2, abc(Add, 5, 0, 1)),
            (2, abc(Call, 4, 2, 2)),
            (2, abc(Concatenate, 3, 3, 4)),
            (2, abc(Call, 2, 2, 1)),
            (3, abc(Return, 0, 1, 0)),
        ]);
    let program = Build::new(14)
        .constants(&[
            text("coroutine"),
            text("create"),
            text("resume"),
            Constant::Number(1.0),
            Constant::Number(2.0),
            text("status"),
            text("x"),
        ])
        .locals(&[("co", 4, 33), ("r1", 10, 33), ("s1", 10, 33), ("status1", 14, 33), ("r2", 19, 33), ("s2", 19, 33)])
        .function(body)
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(GetTable, 0, 0, 251)),
            (3, abx(Closure, 1, 0)),
            (1, abc(Call, 0, 2, 2)),
            (4, abx(GetGlobal, 1, 0)),
            (4, abc(GetTable, 1, 1, 252)),
            (4, abc(Move, 2, 0, 0)),
            (4, abx(LoadConstant, 3, 3)),
            (4, abx(LoadConstant, 4, 4)),
            (4, abc(Call, 1, 4, 3)),
            (5, abx(GetGlobal, 3, 0)),
            (5, abc(GetTable, 3, 3, 255)),
            (5, abc(Move, 4, 0, 0)),
            (5, abc(Call, 3, 2, 2)),
            (6, abx(GetGlobal, 4, 0)),
            (6, abc(GetTable, 4, 4, 252)),
            (6, abc(Move, 5, 0, 0)),
            (6, abx(LoadConstant, 6, 6)),
            (6, abc(Call, 4, 3, 3)),
            (7, abc(Move, 6, 1, 0)),
            (7, abc(Move, 7, 2, 0)),
            (7, abc(Move, 8, 3, 0)),
            (7, abc(Move, 9, 4, 0)),
            (7, abc(Move, 10, 5, 0)),
            (7, abx(GetGlobal, 11, 0)),
            (7, abc(GetTable, 11, 11, 255)),
            (7, abc(Move, 12, 0, 0)),
            (7, abc(Call, 11, 2, 2)),
            (7, abx(GetGlobal, 12, 0)),
            (7, abc(GetTable, 12, 12, 252)),
            (7, abc(Move, 13, 0, 0)),
            (7, abc(Call, 12, 2, 0)),
            (7, abc(Return, 6, 0, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [
            "true",
            "3",
            "\"suspended\"",
            "false",
            "\"story:2: failed with x\"",
            "\"dead\"",
            "false",
            "\"cannot resume dead coroutine\""
        ]
    );
}

/// A wrapped thread, once dead, says so where its caller stands. Compiled from:
/// local gen = coroutine.wrap(function() coroutine.yield(1) coroutine.yield(2) end)
/// local _, wrapped = pcall(function() return gen(), gen(), gen(), gen() end)
/// return wrapped
#[test]
fn a_dead_wrapped_thread_fails_where_its_caller_stands() {
    let yield_twice = Build::new(2)
        .constants(&[text("coroutine"), text("yield"), Constant::Number(1.0), Constant::Number(2.0)])
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(GetTable, 0, 0, 251)),
            (1, abx(LoadConstant, 1, 2)),
            (1, abc(Call, 0, 2, 1)),
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(GetTable, 0, 0, 251)),
            (1, abx(LoadConstant, 1, 3)),
            (1, abc(Call, 0, 2, 1)),
            (1, abc(Return, 0, 1, 0)),
        ]);
    let generate = Build::new(4).upvalues(1).code(&[
        (2, abc(GetUpvalue, 0, 0, 0)),
        (2, abc(Call, 0, 1, 2)),
        (2, abc(GetUpvalue, 1, 0, 0)),
        (2, abc(Call, 1, 1, 2)),
        (2, abc(GetUpvalue, 2, 0, 0)),
        (2, abc(Call, 2, 1, 2)),
        (2, abc(GetUpvalue, 3, 0, 0)),
        (2, abc(Call, 3, 1, 0)),
        (2, abc(Return, 0, 0, 0)),
        (2, abc(Return, 0, 1, 0)),
    ]);
    let program = Build::new(3)
        .constants(&[text("coroutine"), text("wrap"), text("pcall")])
        .locals(&[("gen", 4, 9), ("_", 8, 9), ("wrapped", 8, 9)])
        .function(yield_twice)
        .function(generate)
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(GetTable, 0, 0, 251)),
            (1, abx(Closure, 1, 0)),
            (1, abc(Call, 0, 2, 2)),
            (2, abx(GetGlobal, 1, 2)),
            (2, abx(Closure, 2, 1)),
            (2, abc(Move, 0, 0, 0)),
            (2, abc(Call, 1, 2, 3)),
            (3, abc(Return, 2, 2, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["\"story:2: cannot resume dead coroutine\""]);
}

/// A thread waiting on one it resumed is "suspended", as 5.0 has no "normal"; none yields across pcall. Compiled from:
/// local outer
/// local inner = coroutine.create(function() return coroutine.status(outer) end)
/// outer = coroutine.create(function()
///   local _, seen = coroutine.resume(inner)
///   return seen, coroutine.status(outer), pcall(coroutine.yield)
/// end)
/// return coroutine.resume(outer)
#[test]
fn a_thread_waiting_on_another_is_suspended_and_none_yields_across_pcall() {
    let inner = Build::new(2).upvalues(1).constants(&[text("coroutine"), text("status")]).code(&[
        (2, abx(GetGlobal, 0, 0)),
        (2, abc(GetTable, 0, 0, 251)),
        (2, abc(GetUpvalue, 1, 0, 0)),
        (2, abc(TailCall, 0, 2, 0)),
        (2, abc(Return, 0, 0, 0)),
        (2, abc(Return, 0, 1, 0)),
    ]);
    let outer = Build::new(6)
        .upvalues(2)
        .constants(&[text("coroutine"), text("resume"), text("status"), text("pcall"), text("yield")])
        .locals(&[("_", 4, 14), ("seen", 4, 14)])
        .code(&[
            (4, abx(GetGlobal, 0, 0)),
            (4, abc(GetTable, 0, 0, 251)),
            (4, abc(GetUpvalue, 1, 0, 0)),
            (4, abc(Call, 0, 2, 3)),
            (5, abc(Move, 2, 1, 0)),
            (5, abx(GetGlobal, 3, 0)),
            (5, abc(GetTable, 3, 3, 252)),
            (5, abc(GetUpvalue, 4, 1, 0)),
            (5, abc(Call, 3, 2, 2)),
            (5, abx(GetGlobal, 4, 3)),
            (5, abx(GetGlobal, 5, 0)),
            (5, abc(GetTable, 5, 5, 254)),
            (5, abc(Call, 4, 2, 0)),
            (5, abc(Return, 2, 0, 0)),
            (6, abc(Return, 0, 1, 0)),
        ]);
    let program = Build::new(4)
        .constants(&[text("coroutine"), text("create"), text("resume")])
        .locals(&[("outer", 1, 18), ("inner", 6, 18)])
        .function(inner)
        .function(outer)
        .code(&[
            (1, abc(LoadNil, 0, 0, 0)),
            (2, abx(GetGlobal, 1, 0)),
            (2, abc(GetTable, 1, 1, 251)),
            (2, abx(Closure, 2, 0)),
            (2, abc(Move, 0, 0, 0)),
            (2, abc(Call, 1, 2, 2)),
            (3, abx(GetGlobal, 2, 0)),
            (3, abc(GetTable, 2, 2, 251)),
            (6, abx(Closure, 3, 1)),
            (6, abc(Move, 0, 1, 0)),
            (6, abc(Move, 0, 0, 0)),
            (3, abc(Call, 2, 2, 2)),
            (6, abc(Move, 0, 2, 0)),
            (7, abx(GetGlobal, 2, 0)),
            (7, abc(GetTable, 2, 2, 252)),
            (7, abc(Move, 3, 0, 0)),
            (7, abc(TailCall, 2, 2, 0)),
            (7, abc(Return, 2, 0, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    let refused = "\"attempt to yield across metamethod/C-call boundary\"";
    assert_eq!(returned(program), ["true", "\"suspended\"", "\"running\"", "false", refused]);
}
