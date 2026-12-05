//! Errors, with the messages and positions 5.0.0 gives, metamethods and the limits on calls and runs.

use super::super::chunks::{abc, abx, asbx};
use super::{Build, loaded, returned, text};
use crate::Opcode::*;
use crate::{Constant, Value};

/// Compiled from:
/// local t = {}
/// local _, a = pcall(function() return t.x.y end)
/// local _, b = pcall(function() return missing() end)
/// local _, c = pcall(function() return t:nothing() end)
/// local _, d = pcall(function() local n return n + 1 end)
/// return a, b, c, d
#[test]
fn errors_name_what_failed_as_5_0_names_it() {
    let program = Build::new(13)
        .constants(&[text("pcall")])
        .locals(&[
            ("t", 1, 20),
            ("_", 5, 20),
            ("a", 5, 20),
            ("_", 8, 20),
            ("b", 8, 20),
            ("_", 12, 20),
            ("c", 12, 20),
            ("_", 15, 20),
            ("d", 15, 20),
        ])
        .function(Build::new(2).upvalues(1).constants(&[text("x"), text("y")]).code(&[
            (2, abc(GetUpvalue, 0, 0, 0)),
            (2, abc(GetTable, 0, 0, 250)),
            (2, abc(GetTable, 0, 0, 251)),
            (2, abc(Return, 0, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).constants(&[text("missing")]).code(&[
            (3, abx(GetGlobal, 0, 0)),
            (3, abc(TailCall, 0, 1, 0)),
            (3, abc(Return, 0, 0, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).upvalues(1).constants(&[text("nothing")]).code(&[
            (4, abc(GetUpvalue, 0, 0, 0)),
            (4, abc(Method, 0, 0, 250)),
            (4, abc(TailCall, 0, 2, 0)),
            (4, abc(Return, 0, 0, 0)),
            (4, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).constants(&[Constant::Number(1.0)]).locals(&[("n", 1, 3)]).code(&[
            (5, abc(LoadNil, 0, 0, 0)),
            (5, abc(Add, 1, 0, 250)),
            (5, abc(Return, 1, 2, 0)),
            (5, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abc(NewTable, 0, 0, 0)),
            (2, abx(GetGlobal, 1, 0)),
            (2, abx(Closure, 2, 0)),
            (2, abc(Move, 0, 0, 0)),
            (2, abc(Call, 1, 2, 3)),
            (3, abx(GetGlobal, 3, 0)),
            (3, abx(Closure, 4, 1)),
            (3, abc(Call, 3, 2, 3)),
            (4, abx(GetGlobal, 5, 0)),
            (4, abx(Closure, 6, 2)),
            (4, abc(Move, 0, 0, 0)),
            (4, abc(Call, 5, 2, 3)),
            (5, abx(GetGlobal, 7, 0)),
            (5, abx(Closure, 8, 3)),
            (5, abc(Call, 7, 2, 3)),
            (6, abc(Move, 9, 2, 0)),
            (6, abc(Move, 10, 4, 0)),
            (6, abc(Move, 11, 6, 0)),
            (6, abc(Move, 12, 8, 0)),
            (6, abc(Return, 9, 5, 0)),
            (6, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [
            r#""story:2: attempt to index field `x' (a nil value)""#,
            r#""story:3: attempt to call global `missing' (a nil value)""#,
            r#""story:4: attempt to call method `nothing' (a nil value)""#,
            r#""story:5: attempt to perform arithmetic on local `n' (a nil value)""#
        ]
    );
}

/// A native called by a native has no position, as `pcall(setmetatable, 1)` shows. Compiled from:
/// local _, e = pcall(function() return {} < {} end)
/// local _, f = pcall(function() return 1 < "2" end)
/// local _, g = pcall(function() return "a" .. {} end)
/// local _, h = pcall(function() for i = 1, "x" do end end)
/// local _, i = pcall(function() setmetatable(1) end)
/// local _, j = pcall(setmetatable, 1)
/// return e, f, g, h, i, j
#[test]
fn errors_say_what_could_not_be_done_and_where_unless_a_native_called() {
    let program = Build::new(18)
        .constants(&[text("pcall"), text("setmetatable"), Constant::Number(1.0)])
        .locals(&[
            ("_", 3, 26),
            ("e", 3, 26),
            ("_", 6, 26),
            ("f", 6, 26),
            ("_", 9, 26),
            ("g", 9, 26),
            ("_", 12, 26),
            ("h", 12, 26),
            ("_", 15, 26),
            ("i", 15, 26),
            ("_", 19, 26),
            ("j", 19, 26),
        ])
        .function(Build::new(2).code(&[
            (1, abc(NewTable, 0, 0, 0)),
            (1, abc(NewTable, 1, 0, 0)),
            (1, abc(LessThan, 1, 0, 1)),
            (1, asbx(Jump, 0, 1)),
            (1, abc(LoadBoolean, 0, 0, 1)),
            (1, abc(LoadBoolean, 0, 1, 0)),
            (1, abc(Return, 0, 2, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).constants(&[Constant::Number(1.0), text("2")]).code(&[
            (2, abc(LessThan, 1, 250, 251)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 0, 0, 1)),
            (2, abc(LoadBoolean, 0, 1, 0)),
            (2, abc(Return, 0, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).constants(&[text("a")]).code(&[
            (3, abx(LoadConstant, 0, 0)),
            (3, abc(NewTable, 1, 0, 0)),
            (3, abc(Concatenate, 0, 0, 1)),
            (3, abc(Return, 0, 2, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]))
        .function(
            Build::new(3)
                .constants(&[Constant::Number(1.0), text("x")])
                .locals(&[("i", 5, 6), ("(for limit)", 5, 6), ("(for step)", 5, 6)])
                .code(&[
                    (4, abx(LoadConstant, 0, 0)),
                    (4, abx(LoadConstant, 1, 1)),
                    (4, abx(LoadConstant, 2, 0)),
                    (4, abc(Subtract, 0, 0, 2)),
                    (4, asbx(Jump, 0, 0)),
                    (4, asbx(ForLoop, 0, -1)),
                    (4, abc(Return, 0, 1, 0)),
                ]),
        )
        .function(Build::new(2).constants(&[text("setmetatable"), Constant::Number(1.0)]).code(&[
            (5, abx(GetGlobal, 0, 0)),
            (5, abx(LoadConstant, 1, 1)),
            (5, abc(Call, 0, 2, 1)),
            (5, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(Closure, 1, 0)),
            (1, abc(Call, 0, 2, 3)),
            (2, abx(GetGlobal, 2, 0)),
            (2, abx(Closure, 3, 1)),
            (2, abc(Call, 2, 2, 3)),
            (3, abx(GetGlobal, 4, 0)),
            (3, abx(Closure, 5, 2)),
            (3, abc(Call, 4, 2, 3)),
            (4, abx(GetGlobal, 6, 0)),
            (4, abx(Closure, 7, 3)),
            (4, abc(Call, 6, 2, 3)),
            (5, abx(GetGlobal, 8, 0)),
            (5, abx(Closure, 9, 4)),
            (5, abc(Call, 8, 2, 3)),
            (6, abx(GetGlobal, 10, 0)),
            (6, abx(GetGlobal, 11, 1)),
            (6, abx(LoadConstant, 12, 2)),
            (6, abc(Call, 10, 3, 3)),
            (7, abc(Move, 12, 1, 0)),
            (7, abc(Move, 13, 3, 0)),
            (7, abc(Move, 14, 5, 0)),
            (7, abc(Move, 15, 7, 0)),
            (7, abc(Move, 16, 9, 0)),
            (7, abc(Move, 17, 11, 0)),
            (7, abc(Return, 12, 7, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [
            r#""story:1: attempt to compare two table values""#,
            r#""story:2: attempt to compare number with string""#,
            r#""story:3: attempt to concatenate a table value""#,
            r#""story:4: `for' limit must be a number""#,
            r#""story:5: bad argument #1 to `setmetatable' (table expected, got number)""#,
            r#""bad argument #1 to `setmetatable' (table expected, got number)""#
        ]
    );
}

/// Compiled from:
/// local function f() error("here") end
/// local function g() error("up", 2) end local function h() g() end
/// local _, a = pcall(f)
/// local _, b = pcall(h)
/// local _, c = pcall(error, {})
/// local _, d = pcall(error)
/// return a, b, type(c), d, pcall(error, "x", 0)
#[test]
fn error_raises_its_value_with_the_position_of_the_level_asked() {
    let program = Build::new(19)
        .constants(&[text("pcall"), text("error"), text("type"), text("x"), Constant::Number(0.0)])
        .locals(&[
            ("f", 0, 29),
            ("g", 1, 29),
            ("h", 2, 29),
            ("_", 7, 29),
            ("a", 7, 29),
            ("_", 10, 29),
            ("b", 10, 29),
            ("_", 14, 29),
            ("c", 14, 29),
            ("_", 17, 29),
            ("d", 17, 29),
        ])
        .function(Build::new(2).constants(&[text("error"), text("here")]).code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(LoadConstant, 1, 1)),
            (1, abc(Call, 0, 2, 1)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(3).constants(&[text("error"), text("up"), Constant::Number(2.0)]).code(&[
            (2, abx(GetGlobal, 0, 0)),
            (2, abx(LoadConstant, 1, 1)),
            (2, abx(LoadConstant, 2, 2)),
            (2, abc(Call, 0, 3, 1)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).upvalues(1).code(&[
            (2, abc(GetUpvalue, 0, 0, 0)),
            (2, abc(Call, 0, 1, 1)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(Closure, 0, 0)),
            (2, abx(Closure, 1, 1)),
            (2, abx(Closure, 2, 2)),
            (2, abc(Move, 0, 1, 0)),
            (3, abx(GetGlobal, 3, 0)),
            (3, abc(Move, 4, 0, 0)),
            (3, abc(Call, 3, 2, 3)),
            (4, abx(GetGlobal, 5, 0)),
            (4, abc(Move, 6, 2, 0)),
            (4, abc(Call, 5, 2, 3)),
            (5, abx(GetGlobal, 7, 0)),
            (5, abx(GetGlobal, 8, 1)),
            (5, abc(NewTable, 9, 0, 0)),
            (5, abc(Call, 7, 3, 3)),
            (6, abx(GetGlobal, 9, 0)),
            (6, abx(GetGlobal, 10, 1)),
            (6, abc(Call, 9, 2, 3)),
            (7, abc(Move, 11, 4, 0)),
            (7, abc(Move, 12, 6, 0)),
            (7, abx(GetGlobal, 13, 2)),
            (7, abc(Move, 14, 8, 0)),
            (7, abc(Call, 13, 2, 2)),
            (7, abc(Move, 14, 10, 0)),
            (7, abx(GetGlobal, 15, 0)),
            (7, abx(GetGlobal, 16, 1)),
            (7, abx(LoadConstant, 17, 3)),
            (7, abx(LoadConstant, 18, 4)),
            (7, abc(Call, 15, 4, 0)),
            (7, abc(Return, 11, 0, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [
            r#""story:1: here""#,
            r#""story:2: up""#,
            r#""table""#,
            r#""bad argument #1 to `error' (value expected)""#,
            "false",
            r#""x""#
        ]
    );
}

/// Compiled from:
/// local function deep() return 1 + deep() end
/// return pcall(deep)
#[test]
fn calls_past_4096_overflow_the_stack() {
    let program = Build::new(3)
        .constants(&[text("pcall")])
        .locals(&[("deep", 0, 6)])
        .function(Build::new(2).upvalues(1).constants(&[Constant::Number(1.0)]).code(&[
            (1, abc(GetUpvalue, 0, 0, 0)),
            (1, abc(Call, 0, 1, 2)),
            (1, abc(Add, 0, 250, 0)),
            (1, abc(Return, 0, 2, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(Closure, 0, 0)),
            (1, abc(Move, 0, 0, 0)),
            (2, abx(GetGlobal, 1, 0)),
            (2, abc(Move, 2, 0, 0)),
            (2, abc(TailCall, 1, 2, 0)),
            (2, abc(Return, 1, 0, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["false", r#""story:1: stack overflow""#]);
}

/// Compiled from:
/// local base = { k = "base" }
/// local t = setmetatable({}, { __index = base, __newindex = function(t, k, v) rawset(t, k, v .. "!") end })
/// t.w = "set"
/// local r = setmetatable({}, { __index = function(t, k) return k .. "?" end })
/// local loop = setmetatable({}, {})
/// getmetatable(loop).__index = loop
/// return t.k, t.w, r.z, pcall(function() return loop.x end)
#[test]
fn index_and_newindex_follow_metatables_until_a_loop() {
    let program = Build::new(9)
        .constants(&[
            text("k"),
            text("base"),
            text("setmetatable"),
            text("__index"),
            text("__newindex"),
            text("w"),
            text("set"),
            text("getmetatable"),
            text("z"),
            text("pcall"),
        ])
        .locals(&[("base", 2, 32), ("t", 9, 32), ("r", 16, 32), ("loop", 20, 32)])
        .function(
            Build::new(8)
                .parameters(3)
                .constants(&[text("rawset"), text("!")])
                .locals(&[("t", 0, 7), ("k", 0, 7), ("v", 0, 7)])
                .code(&[
                    (2, abx(GetGlobal, 3, 0)),
                    (2, abc(Move, 4, 0, 0)),
                    (2, abc(Move, 5, 1, 0)),
                    (2, abc(Move, 6, 2, 0)),
                    (2, abx(LoadConstant, 7, 1)),
                    (2, abc(Concatenate, 6, 6, 7)),
                    (2, abc(Call, 3, 4, 1)),
                    (2, abc(Return, 0, 1, 0)),
                ]),
        )
        .function(Build::new(4).parameters(2).constants(&[text("?")]).locals(&[("t", 0, 4), ("k", 0, 4)]).code(&[
            (4, abc(Move, 2, 1, 0)),
            (4, abx(LoadConstant, 3, 0)),
            (4, abc(Concatenate, 2, 2, 3)),
            (4, abc(Return, 2, 2, 0)),
            (4, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).upvalues(1).constants(&[text("x")]).code(&[
            (7, abc(GetUpvalue, 0, 0, 0)),
            (7, abc(GetTable, 0, 0, 250)),
            (7, abc(Return, 0, 2, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abc(NewTable, 0, 0, 1)),
            (1, abc(SetTable, 0, 250, 251)),
            (2, abx(GetGlobal, 1, 2)),
            (2, abc(NewTable, 2, 0, 0)),
            (2, abc(NewTable, 3, 0, 2)),
            (2, abc(SetTable, 3, 253, 0)),
            (2, abx(Closure, 4, 0)),
            (2, abc(SetTable, 3, 254, 4)),
            (2, abc(Call, 1, 3, 2)),
            (3, abc(SetTable, 1, 255, 256)),
            (4, abx(GetGlobal, 2, 2)),
            (4, abc(NewTable, 3, 0, 0)),
            (4, abc(NewTable, 4, 0, 1)),
            (4, abx(Closure, 5, 1)),
            (4, abc(SetTable, 4, 253, 5)),
            (4, abc(Call, 2, 3, 2)),
            (5, abx(GetGlobal, 3, 2)),
            (5, abc(NewTable, 4, 0, 0)),
            (5, abc(NewTable, 5, 0, 0)),
            (5, abc(Call, 3, 3, 2)),
            (6, abx(GetGlobal, 4, 7)),
            (6, abc(Move, 5, 3, 0)),
            (6, abc(Call, 4, 2, 2)),
            (6, abc(SetTable, 4, 253, 3)),
            (7, abc(GetTable, 4, 1, 250)),
            (7, abc(GetTable, 5, 1, 255)),
            (7, abc(GetTable, 6, 2, 258)),
            (7, abx(GetGlobal, 7, 9)),
            (7, abx(Closure, 8, 2)),
            (7, abc(Move, 0, 3, 0)),
            (7, abc(Call, 7, 2, 0)),
            (7, abc(Return, 4, 0, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), [r#""base""#, r#""set!""#, r#""z?""#, "false", r#""story:7: loop in gettable""#]);
}

/// With no `__le`, `p <= q` is `not (q < p)`; `p == {}` asks no metamethod, the two not sharing one. Compiled from:
/// local mt = { __add = function() return "add" end, __unm = function() return "unm" end }
/// mt.__concat = function() return "cat" end
/// mt.__eq = function() return true end
/// mt.__lt = function() return true end
/// mt.__call = function(self, x) return "called " .. x end
/// local p, q = setmetatable({}, mt), setmetatable({}, mt)
/// return p + 1, -p, 1 .. p, p == q, p == {}, p < q, p <= q, p(5)
#[test]
fn operators_call_their_metamethods() {
    let program = Build::new(12)
        .constants(&[
            text("__add"),
            text("__unm"),
            text("__concat"),
            text("__eq"),
            text("__lt"),
            text("__call"),
            text("setmetatable"),
            Constant::Number(1.0),
            Constant::Number(5.0),
        ])
        .locals(&[("mt", 5, 47), ("p", 21, 47), ("q", 21, 47)])
        .function(Build::new(2).constants(&[text("add")]).code(&[
            (1, abx(LoadConstant, 0, 0)),
            (1, abc(Return, 0, 2, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).constants(&[text("unm")]).code(&[
            (1, abx(LoadConstant, 0, 0)),
            (1, abc(Return, 0, 2, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).constants(&[text("cat")]).code(&[
            (2, abx(LoadConstant, 0, 0)),
            (2, abc(Return, 0, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).code(&[
            (3, abc(LoadBoolean, 0, 1, 0)),
            (3, abc(Return, 0, 2, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]))
        .function(Build::new(2).code(&[
            (4, abc(LoadBoolean, 0, 1, 0)),
            (4, abc(Return, 0, 2, 0)),
            (4, abc(Return, 0, 1, 0)),
        ]))
        .function(
            Build::new(4).parameters(2).constants(&[text("called ")]).locals(&[("self", 0, 4), ("x", 0, 4)]).code(&[
                (5, abx(LoadConstant, 2, 0)),
                (5, abc(Move, 3, 1, 0)),
                (5, abc(Concatenate, 2, 2, 3)),
                (5, abc(Return, 2, 2, 0)),
                (5, abc(Return, 0, 1, 0)),
            ]),
        )
        .code(&[
            (1, abc(NewTable, 0, 0, 2)),
            (1, abx(Closure, 1, 0)),
            (1, abc(SetTable, 0, 250, 1)),
            (1, abx(Closure, 1, 1)),
            (1, abc(SetTable, 0, 251, 1)),
            (2, abx(Closure, 1, 2)),
            (2, abc(SetTable, 0, 252, 1)),
            (3, abx(Closure, 1, 3)),
            (3, abc(SetTable, 0, 253, 1)),
            (4, abx(Closure, 1, 4)),
            (4, abc(SetTable, 0, 254, 1)),
            (5, abx(Closure, 1, 5)),
            (5, abc(SetTable, 0, 255, 1)),
            (6, abx(GetGlobal, 1, 6)),
            (6, abc(NewTable, 2, 0, 0)),
            (6, abc(Move, 3, 0, 0)),
            (6, abc(Call, 1, 3, 2)),
            (6, abx(GetGlobal, 2, 6)),
            (6, abc(NewTable, 3, 0, 0)),
            (6, abc(Move, 4, 0, 0)),
            (6, abc(Call, 2, 3, 2)),
            (7, abc(Add, 3, 1, 257)),
            (7, abc(Negate, 4, 1, 0)),
            (7, abx(LoadConstant, 5, 7)),
            (7, abc(Move, 6, 1, 0)),
            (7, abc(Concatenate, 5, 5, 6)),
            (7, abc(Equal, 1, 1, 2)),
            (7, asbx(Jump, 0, 1)),
            (7, abc(LoadBoolean, 6, 0, 1)),
            (7, abc(LoadBoolean, 6, 1, 0)),
            (7, abc(NewTable, 7, 0, 0)),
            (7, abc(Equal, 1, 1, 7)),
            (7, asbx(Jump, 0, 1)),
            (7, abc(LoadBoolean, 7, 0, 1)),
            (7, abc(LoadBoolean, 7, 1, 0)),
            (7, abc(LessThan, 1, 1, 2)),
            (7, asbx(Jump, 0, 1)),
            (7, abc(LoadBoolean, 8, 0, 1)),
            (7, abc(LoadBoolean, 8, 1, 0)),
            (7, abc(LessEqual, 1, 1, 2)),
            (7, asbx(Jump, 0, 1)),
            (7, abc(LoadBoolean, 9, 0, 1)),
            (7, abc(LoadBoolean, 9, 1, 0)),
            (7, abc(Move, 10, 1, 0)),
            (7, abx(LoadConstant, 11, 8)),
            (7, abc(Call, 10, 2, 0)),
            (7, abc(Return, 3, 0, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        [r#""add""#, r#""unm""#, r#""cat""#, "true", "false", "true", "false", r#""called 5""#]
    );
}

/// Compiled from:
/// local _, a = pcall(function() return 2 ^ 3 end)
/// __pow = function(x, y) return x * 10 + y end
/// return a, 2 ^ 3, "2" ^ 3
#[test]
fn power_calls_the_global_pow_function() {
    let program = Build::new(5)
        .constants(&[text("pcall"), text("__pow"), Constant::Number(2.0), Constant::Number(3.0), text("2")])
        .locals(&[("_", 3, 9), ("a", 3, 9)])
        .function(Build::new(2).constants(&[Constant::Number(2.0), Constant::Number(3.0)]).code(&[
            (1, abc(Power, 0, 250, 251)),
            (1, abc(Return, 0, 2, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .function(
            Build::new(3).parameters(2).constants(&[Constant::Number(10.0)]).locals(&[("x", 0, 3), ("y", 0, 3)]).code(
                &[
                    (2, abc(Multiply, 2, 0, 250)),
                    (2, abc(Add, 2, 2, 1)),
                    (2, abc(Return, 2, 2, 0)),
                    (2, abc(Return, 0, 1, 0)),
                ],
            ),
        )
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(Closure, 1, 0)),
            (1, abc(Call, 0, 2, 3)),
            (2, abx(Closure, 2, 1)),
            (2, abx(SetGlobal, 2, 1)),
            (3, abc(Move, 2, 1, 0)),
            (3, abc(Power, 3, 252, 253)),
            (3, abc(Power, 4, 254, 253)),
            (3, abc(Return, 2, 4, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), [r#""story:1: `__pow' (`^' operator) is not a function""#, "23", "23"]);
}

/// A run stops after its limit of 5.0's instructions, with the reference's words. Compiled from:
/// while true do end
#[test]
fn a_run_past_its_limit_stops() {
    let program = Build::new(2).code(&[(1, asbx(Jump, 0, 0)), (1, asbx(Jump, 0, -1)), (1, abc(Return, 0, 1, 0))]);
    let (mut machine, function) = loaded(program);
    machine.set_run_limit(1_000);
    let error = machine.call(function, &[]).unwrap_err();
    let message = "story:1: script ran too long without yielding (a loop that never ends?)";
    assert_eq!(error.message(&machine.heap), message);
}

/// A protected call does not let a run go on past its limit: each step after fails. Compiled from:
/// pcall(function() while true do end end)
/// return "escaped"
#[test]
fn a_protected_call_cannot_catch_a_run_past_its_limit() {
    let program = Build::new(2)
        .constants(&[text("pcall"), text("escaped")])
        .function(Build::new(2).code(&[(1, asbx(Jump, 0, 0)), (1, asbx(Jump, 0, -1)), (1, abc(Return, 0, 1, 0))]))
        .code(&[
            (1, abx(GetGlobal, 0, 0)),
            (1, abx(Closure, 1, 0)),
            (1, abc(Call, 0, 2, 1)),
            (2, abx(LoadConstant, 0, 1)),
            (2, abc(Return, 0, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    let (mut machine, function) = loaded(program);
    machine.set_run_limit(1_000);
    let error = machine.call(function, &[]).unwrap_err();
    let message = "story:2: script ran too long without yielding (a loop that never ends?)";
    assert_eq!(error.message(&machine.heap), message);
}

/// Three instructions, run in a limit of three but not of two; each run from the host counts afresh. Compiled from:
/// local a, b = 1, 2
#[test]
fn a_run_counts_each_instruction_from_the_host() {
    let program = Build::new(2)
        .constants(&[Constant::Number(1.0), Constant::Number(2.0)])
        .locals(&[("a", 2, 2), ("b", 2, 2)])
        .code(&[(1, abx(LoadConstant, 0, 0)), (1, abx(LoadConstant, 1, 1)), (1, abc(Return, 0, 1, 0))]);
    let (mut machine, function) = loaded(program);
    machine.set_run_limit(3);
    assert_eq!(machine.call(function, &[]), Ok(Vec::new()));
    assert_eq!(machine.call(function, &[]), Ok(Vec::new()));
    machine.set_run_limit(2);
    assert!(machine.call(function, &[]).is_err());
    machine.set_run_limit(3);
    assert_eq!(machine.call(function, &[]), Ok(Vec::<Value>::new()));
}
