//! The coroutine library, in functions compiled by 5.0.0, each expectation as 5.0.2 gives it.

use super::super::chunks::{abc, abx};
use super::{Build, returned, text};
use crate::Constant;
use crate::Opcode::*;

/// A thread yields, is resumed, then fails, its error placed where it stood; once dead it is not resumed, and a
/// wrapped one says so where its caller stands. Compiled from:
/// local co = coroutine.create(function(a, b)
///   local c = coroutine.yield(a + b)
///   error("failed with " .. c)
/// end)
/// local r1, s1 = coroutine.resume(co, 1, 2)
/// local status1 = coroutine.status(co)
/// local r2, s2 = coroutine.resume(co, "x")
/// local r3, s3 = coroutine.resume(co)
/// local gen = coroutine.wrap(function() coroutine.yield(1) coroutine.yield(2) end)
/// local _, wrapped = pcall(function() return gen(), gen(), gen(), gen() end)
/// return r1, s1, status1, r2, s2, coroutine.status(co), r3, s3, wrapped
#[test]
fn a_thread_is_resumed_until_it_fails_and_is_dead_after() {
    let body = Build::new(6)
        .parameters(2)
        .constants(&[text("coroutine"), text("yield"), text("error"), text("failed with ")])
        .locals(&[("a", 0, 9), ("b", 0, 9), ("c", 4, 9)])
        .code(&[
            (2, abx(GetGlobal, 2, 0)),
            (2, abc(GetTable, 2, 2, 251)),
            (2, abc(Add, 3, 0, 1)),
            (2, abc(Call, 2, 2, 2)),
            (3, abx(GetGlobal, 3, 2)),
            (3, abx(LoadConstant, 4, 3)),
            (3, abc(Move, 5, 2, 0)),
            (3, abc(Concatenate, 4, 4, 5)),
            (3, abc(Call, 3, 2, 1)),
            (4, abc(Return, 0, 1, 0)),
        ]);
    let yield_twice = Build::new(2)
        .constants(&[text("coroutine"), text("yield"), Constant::Number(1.0), Constant::Number(2.0)])
        .code(&[
            (9, abx(GetGlobal, 0, 0)),
            (9, abc(GetTable, 0, 0, 251)),
            (9, abx(LoadConstant, 1, 2)),
            (9, abc(Call, 0, 2, 1)),
            (9, abx(GetGlobal, 0, 0)),
            (9, abc(GetTable, 0, 0, 251)),
            (9, abx(LoadConstant, 1, 3)),
            (9, abc(Call, 0, 2, 1)),
            (9, abc(Return, 0, 1, 0)),
        ]);
    let generate = Build::new(4).upvalues(1).code(&[
        (10, abc(GetUpvalue, 0, 0, 0)),
        (10, abc(Call, 0, 1, 2)),
        (10, abc(GetUpvalue, 1, 0, 0)),
        (10, abc(Call, 1, 1, 2)),
        (10, abc(GetUpvalue, 2, 0, 0)),
        (10, abc(Call, 2, 1, 2)),
        (10, abc(GetUpvalue, 3, 0, 0)),
        (10, abc(Call, 3, 1, 0)),
        (10, abc(Return, 0, 0, 0)),
        (10, abc(Return, 0, 1, 0)),
    ]);
    let program = Build::new(20)
        .constants(&[
            text("coroutine"),
            text("create"),
            text("resume"),
            Constant::Number(1.0),
            Constant::Number(2.0),
            text("status"),
            text("x"),
            text("wrap"),
            text("pcall"),
        ])
        .locals(&[
            ("co", 4, 44),
            ("r1", 10, 44),
            ("s1", 10, 44),
            ("status1", 14, 44),
            ("r2", 19, 44),
            ("s2", 19, 44),
            ("r3", 23, 44),
            ("s3", 23, 44),
            ("gen", 27, 44),
            ("_", 31, 44),
            ("wrapped", 31, 44),
        ])
        .function(body)
        .function(yield_twice)
        .function(generate)
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abc(GetTable, 0, 0, 251)),
            (4, abx(Closure, 1, 0)),
            (1, abc(Call, 0, 2, 2)),
            (5, abx(GetGlobal, 1, 0)),
            (5, abc(GetTable, 1, 1, 252)),
            (5, abc(Move, 2, 0, 0)),
            (5, abx(LoadConstant, 3, 3)),
            (5, abx(LoadConstant, 4, 4)),
            (5, abc(Call, 1, 4, 3)),
            (6, abx(GetGlobal, 3, 0)),
            (6, abc(GetTable, 3, 3, 255)),
            (6, abc(Move, 4, 0, 0)),
            (6, abc(Call, 3, 2, 2)),
            (7, abx(GetGlobal, 4, 0)),
            (7, abc(GetTable, 4, 4, 252)),
            (7, abc(Move, 5, 0, 0)),
            (7, abx(LoadConstant, 6, 6)),
            (7, abc(Call, 4, 3, 3)),
            (8, abx(GetGlobal, 6, 0)),
            (8, abc(GetTable, 6, 6, 252)),
            (8, abc(Move, 7, 0, 0)),
            (8, abc(Call, 6, 2, 3)),
            (9, abx(GetGlobal, 8, 0)),
            (9, abc(GetTable, 8, 8, 257)),
            (9, abx(Closure, 9, 1)),
            (9, abc(Call, 8, 2, 2)),
            (10, abx(GetGlobal, 9, 8)),
            (10, abx(Closure, 10, 2)),
            (10, abc(Move, 0, 8, 0)),
            (10, abc(Call, 9, 2, 3)),
            (11, abc(Move, 11, 1, 0)),
            (11, abc(Move, 12, 2, 0)),
            (11, abc(Move, 13, 3, 0)),
            (11, abc(Move, 14, 4, 0)),
            (11, abc(Move, 15, 5, 0)),
            (11, abx(GetGlobal, 16, 0)),
            (11, abc(GetTable, 16, 16, 255)),
            (11, abc(Move, 17, 0, 0)),
            (11, abc(Call, 16, 2, 2)),
            (11, abc(Move, 17, 6, 0)),
            (11, abc(Move, 18, 7, 0)),
            (11, abc(Move, 19, 10, 0)),
            (11, abc(Return, 11, 10, 0)),
            (11, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [
            "true",
            "3",
            "\"suspended\"",
            "false",
            "\"story:3: failed with x\"",
            "\"dead\"",
            "false",
            "\"cannot resume dead coroutine\"",
            "\"story:10: cannot resume dead coroutine\"",
        ]
    );
}

/// A thread waiting on one it resumed is "suspended" to that one, as 5.0 has no "normal"; no thread yields across a
/// protected call. Compiled from:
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
