//! The instructions, each as 5.0.0 runs it.

use super::super::chunks::{abc, abx, asbx};
use super::{Build, returned, text};
use crate::Constant;
use crate::Opcode::*;

/// Arithmetic reads strings as numbers; concatenation writes numbers as `%.14g` does. Compiled from:
/// local a, b = 1, "2"
/// return a + b * "3", 10 / 4, -b, a - -a, " 5 " + 1, 1 .. "", 0.1 .. "", 1e15 .. "", 123456789012345678 .. ""
#[test]
fn arithmetic_reads_strings_as_numbers_and_concatenation_writes_numbers_in_14_digits() {
    let program = Build::new(12)
        .constants(&[
            Constant::Number(1.0),
            text("2"),
            text("3"),
            Constant::Number(10.0),
            Constant::Number(4.0),
            text(" 5 "),
            text(""),
            Constant::Number(0.1),
            Constant::Number(1000000000000000.0),
            Constant::Number(1.2345678901234568e17),
        ])
        .locals(&[("a", 2, 22), ("b", 2, 22)])
        .code(&[
            (1, abx(LoadConstant, 0, 0)),
            (1, abx(LoadConstant, 1, 1)),
            (2, abc(Multiply, 2, 1, 252)),
            (2, abc(Add, 2, 0, 2)),
            (2, abc(Divide, 3, 253, 254)),
            (2, abc(Negate, 4, 1, 0)),
            (2, abc(Negate, 5, 0, 0)),
            (2, abc(Subtract, 5, 0, 5)),
            (2, abc(Add, 6, 255, 250)),
            (2, abx(LoadConstant, 7, 0)),
            (2, abx(LoadConstant, 8, 6)),
            (2, abc(Concatenate, 7, 7, 8)),
            (2, abx(LoadConstant, 8, 7)),
            (2, abx(LoadConstant, 9, 6)),
            (2, abc(Concatenate, 8, 8, 9)),
            (2, abx(LoadConstant, 9, 8)),
            (2, abx(LoadConstant, 10, 6)),
            (2, abc(Concatenate, 9, 9, 10)),
            (2, abx(LoadConstant, 10, 9)),
            (2, abx(LoadConstant, 11, 6)),
            (2, abc(Concatenate, 10, 10, 11)),
            (2, abc(Return, 2, 10, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(
        returned(program),
        ["7", "2.5", "-2", "2", "6", r#""1""#, r#""0.1""#, r#""1e+15""#, r#""1.2345678901235e+17""#]
    );
}

/// Compiled from:
/// local a, b = 1, 2
/// return a < b, a <= b, a == b, b > a, "a" < "b", "b" <= "a", not a, a and b, nil or b, false and a
#[test]
fn comparisons_and_logic_give_5_0s_answers() {
    let program = Build::new(12)
        .constants(&[Constant::Number(1.0), Constant::Number(2.0), text("a"), text("b")])
        .locals(&[("a", 2, 37), ("b", 2, 37)])
        .code(&[
            (1, abx(LoadConstant, 0, 0)),
            (1, abx(LoadConstant, 1, 1)),
            (2, abc(LessThan, 1, 0, 1)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 2, 0, 1)),
            (2, abc(LoadBoolean, 2, 1, 0)),
            (2, abc(LessEqual, 1, 0, 1)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 3, 0, 1)),
            (2, abc(LoadBoolean, 3, 1, 0)),
            (2, abc(Equal, 1, 0, 1)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 4, 0, 1)),
            (2, abc(LoadBoolean, 4, 1, 0)),
            (2, abc(LessThan, 1, 0, 1)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 5, 0, 1)),
            (2, abc(LoadBoolean, 5, 1, 0)),
            (2, abc(LessThan, 1, 252, 253)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 6, 0, 1)),
            (2, abc(LoadBoolean, 6, 1, 0)),
            (2, abc(LessEqual, 1, 253, 252)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(LoadBoolean, 7, 0, 1)),
            (2, abc(LoadBoolean, 7, 1, 0)),
            (2, abc(Not, 8, 0, 0)),
            (2, abc(Test, 9, 0, 0)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(Move, 9, 1, 0)),
            (2, abc(Move, 10, 1, 0)),
            (2, asbx(Jump, 0, 2)),
            (2, abc(Move, 11, 0, 0)),
            (2, asbx(Jump, 0, 2)),
            (2, abc(LoadBoolean, 11, 0, 1)),
            (2, abc(LoadBoolean, 11, 1, 0)),
            (2, abc(Return, 2, 11, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["true", "true", "false", "true", "true", "false", "false", "2", "2", "false"]);
}

/// Compiled from:
/// local s, n, f, d = 0, 0, 0, ""
/// for i = "1", 3 do s = s + i end
/// for i = 1, 0 do n = n + 1 end
/// for i = 1, 2, 0.5 do f = f + i end
/// for i = 3, 1, -1 do d = d .. i end
/// return s, n, f, d
#[test]
fn a_numeric_for_reads_strings_as_numbers_and_counts_either_way() {
    let program = Build::new(9)
        .constants(&[
            Constant::Number(0.0),
            text(""),
            text("1"),
            Constant::Number(3.0),
            Constant::Number(1.0),
            Constant::Number(2.0),
            Constant::Number(0.5),
            Constant::Number(-1.0),
        ])
        .locals(&[
            ("s", 4, 39),
            ("n", 4, 39),
            ("f", 4, 39),
            ("d", 4, 39),
            ("i", 9, 11),
            ("(for limit)", 9, 11),
            ("(for step)", 9, 11),
            ("i", 16, 18),
            ("(for limit)", 16, 18),
            ("(for step)", 16, 18),
            ("i", 23, 25),
            ("(for limit)", 23, 25),
            ("(for step)", 23, 25),
            ("i", 30, 34),
            ("(for limit)", 30, 34),
            ("(for step)", 30, 34),
        ])
        .code(&[
            (1, abx(LoadConstant, 0, 0)),
            (1, abx(LoadConstant, 1, 0)),
            (1, abx(LoadConstant, 2, 0)),
            (1, abx(LoadConstant, 3, 1)),
            (2, abx(LoadConstant, 4, 2)),
            (2, abx(LoadConstant, 5, 3)),
            (2, abx(LoadConstant, 6, 4)),
            (2, abc(Subtract, 4, 4, 6)),
            (2, asbx(Jump, 0, 1)),
            (2, abc(Add, 0, 0, 4)),
            (2, asbx(ForLoop, 4, -2)),
            (3, abx(LoadConstant, 4, 4)),
            (3, abx(LoadConstant, 5, 0)),
            (3, abx(LoadConstant, 6, 4)),
            (3, abc(Subtract, 4, 4, 6)),
            (3, asbx(Jump, 0, 1)),
            (3, abc(Add, 1, 1, 254)),
            (3, asbx(ForLoop, 4, -2)),
            (4, abx(LoadConstant, 4, 4)),
            (4, abx(LoadConstant, 5, 5)),
            (4, abx(LoadConstant, 6, 6)),
            (4, abc(Subtract, 4, 4, 6)),
            (4, asbx(Jump, 0, 1)),
            (4, abc(Add, 2, 2, 4)),
            (4, asbx(ForLoop, 4, -2)),
            (5, abx(LoadConstant, 4, 3)),
            (5, abx(LoadConstant, 5, 4)),
            (5, abx(LoadConstant, 6, 7)),
            (5, abc(Subtract, 4, 4, 6)),
            (5, asbx(Jump, 0, 3)),
            (5, abc(Move, 7, 3, 0)),
            (5, abc(Move, 8, 4, 0)),
            (5, abc(Concatenate, 3, 7, 8)),
            (5, asbx(ForLoop, 4, -4)),
            (6, abc(Move, 4, 0, 0)),
            (6, abc(Move, 5, 1, 0)),
            (6, abc(Move, 6, 2, 0)),
            (6, abc(Move, 7, 3, 0)),
            (6, abc(Return, 4, 5, 0)),
            (6, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["6", "0", "4.5", r#""321""#]);
}

/// `for k, v in t` walks `t` with the global `pairs`, as the reference does. Compiled from:
/// local t = { 10, 20, 30, x = 5 }
/// local s, n = 0, 0
/// for k, v in t do s = s + v n = n + 1 end
/// local m = 0
/// for k, v in pairs(t) do m = m + v end
/// for k, v in next, t do m = m + v end
/// return s, n, m
#[test]
fn a_generic_for_walks_a_table_given_alone_with_pairs() {
    let program = Build::new(11)
        .constants(&[
            Constant::Number(10.0),
            Constant::Number(20.0),
            Constant::Number(30.0),
            text("x"),
            Constant::Number(5.0),
            Constant::Number(0.0),
            Constant::Number(1.0),
            text("pairs"),
            text("next"),
        ])
        .locals(&[
            ("t", 6, 34),
            ("s", 8, 34),
            ("n", 8, 34),
            ("(for generator)", 11, 15),
            ("(for state)", 11, 15),
            ("k", 11, 15),
            ("v", 11, 15),
            ("m", 16, 34),
            ("(for generator)", 20, 23),
            ("(for state)", 20, 23),
            ("k", 20, 23),
            ("v", 20, 23),
            ("(for generator)", 27, 30),
            ("(for state)", 27, 30),
            ("k", 27, 30),
            ("v", 27, 30),
        ])
        .code(&[
            (1, abc(NewTable, 0, 3, 1)),
            (1, abx(LoadConstant, 1, 0)),
            (1, abx(LoadConstant, 2, 1)),
            (1, abx(LoadConstant, 3, 2)),
            (1, abc(SetTable, 0, 253, 254)),
            (1, abx(SetList, 0, 2)),
            (2, abx(LoadConstant, 1, 5)),
            (2, abx(LoadConstant, 2, 5)),
            (3, abc(Move, 3, 0, 0)),
            (3, abc(LoadNil, 4, 6, 0)),
            (3, asbx(GenericForPrepare, 3, 2)),
            (3, abc(Add, 1, 1, 6)),
            (3, abc(Add, 2, 2, 256)),
            (3, abc(GenericForLoop, 3, 0, 1)),
            (3, asbx(Jump, 0, -4)),
            (4, abx(LoadConstant, 3, 5)),
            (5, abx(GetGlobal, 4, 7)),
            (5, abc(Move, 5, 0, 0)),
            (5, abc(Call, 4, 2, 5)),
            (5, asbx(GenericForPrepare, 4, 1)),
            (5, abc(Add, 3, 3, 7)),
            (5, abc(GenericForLoop, 4, 0, 1)),
            (5, asbx(Jump, 0, -3)),
            (6, abx(GetGlobal, 4, 8)),
            (6, abc(Move, 5, 0, 0)),
            (6, abc(LoadNil, 6, 7, 0)),
            (6, asbx(GenericForPrepare, 4, 1)),
            (6, abc(Add, 3, 3, 7)),
            (6, abc(GenericForLoop, 4, 0, 1)),
            (6, asbx(Jump, 0, -3)),
            (7, abc(Move, 4, 1, 0)),
            (7, abc(Move, 5, 2, 0)),
            (7, abc(Move, 6, 3, 0)),
            (7, abc(Return, 4, 4, 0)),
            (7, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["65", "4", "130"]);
}

/// 5.0's numeric `for` has one variable for the whole loop, so its closures all see its last value. Compiled from:
/// local t = {}
/// for i = 1, 3 do t[i] = function() return i end end
/// local function counter() local n = 0 return function() n = n + 1 return n end, function() return n end end
/// local up, get = counter()
/// up() up()
/// return t[1](), t[2](), t[3](), get()
#[test]
fn closures_made_in_a_loop_share_its_variable_as_in_5_0() {
    let program = Build::new(8)
        .constants(&[Constant::Number(1.0), Constant::Number(3.0), Constant::Number(2.0)])
        .locals(&[
            ("t", 1, 27),
            ("i", 6, 10),
            ("(for limit)", 6, 10),
            ("(for step)", 6, 10),
            ("counter", 11, 27),
            ("up", 14, 27),
            ("get", 14, 27),
        ])
        .function(Build::new(2).upvalues(1).code(&[
            (2, abc(GetUpvalue, 0, 0, 0)),
            (2, abc(Return, 0, 2, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]))
        .function(
            Build::new(3)
                .constants(&[Constant::Number(0.0)])
                .locals(&[("n", 1, 6)])
                .function(Build::new(2).upvalues(1).constants(&[Constant::Number(1.0)]).code(&[
                    (3, abc(GetUpvalue, 0, 0, 0)),
                    (3, abc(Add, 0, 0, 250)),
                    (3, abc(SetUpvalue, 0, 0, 0)),
                    (3, abc(GetUpvalue, 0, 0, 0)),
                    (3, abc(Return, 0, 2, 0)),
                    (3, abc(Return, 0, 1, 0)),
                ]))
                .function(Build::new(2).upvalues(1).code(&[
                    (3, abc(GetUpvalue, 0, 0, 0)),
                    (3, abc(Return, 0, 2, 0)),
                    (3, abc(Return, 0, 1, 0)),
                ]))
                .code(&[
                    (3, abx(LoadConstant, 0, 0)),
                    (3, abx(Closure, 1, 0)),
                    (3, abc(Move, 0, 0, 0)),
                    (3, abx(Closure, 2, 1)),
                    (3, abc(Move, 0, 0, 0)),
                    (3, abc(Return, 1, 3, 0)),
                    (3, abc(Return, 0, 1, 0)),
                ]),
        )
        .code(&[
            (1, abc(NewTable, 0, 0, 0)),
            (2, abx(LoadConstant, 1, 0)),
            (2, abx(LoadConstant, 2, 1)),
            (2, abx(LoadConstant, 3, 0)),
            (2, abc(Subtract, 1, 1, 3)),
            (2, asbx(Jump, 0, 3)),
            (2, abx(Closure, 4, 0)),
            (2, abc(Move, 0, 1, 0)),
            (2, abc(SetTable, 0, 1, 4)),
            (2, asbx(ForLoop, 1, -4)),
            (2, abc(Close, 1, 0, 0)),
            (3, abx(Closure, 1, 1)),
            (4, abc(Move, 2, 1, 0)),
            (4, abc(Call, 2, 1, 3)),
            (5, abc(Move, 4, 2, 0)),
            (5, abc(Call, 4, 1, 1)),
            (5, abc(Move, 4, 2, 0)),
            (5, abc(Call, 4, 1, 1)),
            (6, abc(GetTable, 4, 0, 250)),
            (6, abc(Call, 4, 1, 2)),
            (6, abc(GetTable, 5, 0, 252)),
            (6, abc(Call, 5, 1, 2)),
            (6, abc(GetTable, 6, 0, 251)),
            (6, abc(Call, 6, 1, 2)),
            (6, abc(Move, 7, 3, 0)),
            (6, abc(Call, 7, 1, 0)),
            (6, abc(Return, 4, 0, 0)),
            (6, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["3", "3", "3", "2"]);
}

/// A local of the loop's body is closed at the end of each turn, so each turn's closure keeps its own. Compiled from:
/// local t = {} for i = 1, 3 do local j = i * 10 t[i] = function() j = j + 1 return j end end
/// return t[1](), t[1](), t[2](), t[3]()
#[test]
fn closures_made_in_a_loop_each_keep_their_own_local_of_its_body() {
    let constants = [1.0, 3.0, 10.0, 2.0].map(Constant::Number);
    let program = Build::new(6)
        .constants(&constants)
        .function(Build::new(2).upvalues(1).constants(&constants[..1]).code(&[
            (1, abc(GetUpvalue, 0, 0, 0)),
            (1, abc(Add, 0, 0, 250)),
            (1, abc(SetUpvalue, 0, 0, 0)),
            (1, abc(GetUpvalue, 0, 0, 0)),
            (1, abc(Return, 0, 2, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abc(NewTable, 0, 0, 0)),
            (1, abx(LoadConstant, 1, 0)),
            (1, abx(LoadConstant, 2, 1)),
            (1, abx(LoadConstant, 3, 0)),
            (1, abc(Subtract, 1, 1, 3)),
            (1, asbx(Jump, 0, 5)),
            (1, abc(Multiply, 4, 1, 252)),
            (1, abx(Closure, 5, 0)),
            (1, abc(Move, 0, 4, 0)),
            (1, abc(SetTable, 0, 1, 5)),
            (1, abc(Close, 4, 0, 0)),
            (1, asbx(ForLoop, 1, -6)),
            (2, abc(GetTable, 1, 0, 250)),
            (2, abc(Call, 1, 1, 2)),
            (2, abc(GetTable, 2, 0, 250)),
            (2, abc(Call, 2, 1, 2)),
            (2, abc(GetTable, 3, 0, 253)),
            (2, abc(Call, 3, 1, 2)),
            (2, abc(GetTable, 4, 0, 251)),
            (2, abc(Call, 4, 1, 0)),
            (2, abc(Return, 1, 0, 0)),
            (2, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["11", "12", "21", "31"]);
}

/// Compiled from:
/// local function f(a, ...) return a, arg.n, arg[2] end
/// local function three() return 1, 2, 3 end
/// local a, n, second = f(three())
/// local t = { three(), three() }
/// return a, n, second, t[2], t[4], t[5], (three())
#[test]
fn extra_arguments_go_in_arg_and_only_a_last_call_gives_all_its_results() {
    let program = Build::new(13)
        .constants(&[Constant::Number(2.0), Constant::Number(4.0), Constant::Number(5.0)])
        .locals(&[("f", 0, 21), ("three", 1, 21), ("a", 6, 21), ("n", 6, 21), ("second", 6, 21), ("t", 12, 21)])
        .function(
            Build::new(5)
                .parameters(1)
                .vararg()
                .constants(&[text("n"), Constant::Number(2.0)])
                .locals(&[("a", 0, 4), ("arg", 0, 4)])
                .code(&[
                    (1, abc(Move, 2, 0, 0)),
                    (1, abc(GetTable, 3, 1, 250)),
                    (1, abc(GetTable, 4, 1, 251)),
                    (1, abc(Return, 2, 4, 0)),
                    (1, abc(Return, 0, 1, 0)),
                ]),
        )
        .function(Build::new(3).constants(&[Constant::Number(1.0), Constant::Number(2.0), Constant::Number(3.0)]).code(
            &[
                (2, abx(LoadConstant, 0, 0)),
                (2, abx(LoadConstant, 1, 1)),
                (2, abx(LoadConstant, 2, 2)),
                (2, abc(Return, 0, 4, 0)),
                (2, abc(Return, 0, 1, 0)),
            ],
        ))
        .code(&[
            (1, abx(Closure, 0, 0)),
            (2, abx(Closure, 1, 1)),
            (3, abc(Move, 2, 0, 0)),
            (3, abc(Move, 3, 1, 0)),
            (3, abc(Call, 3, 1, 0)),
            (3, abc(Call, 2, 0, 4)),
            (4, abc(NewTable, 5, 2, 0)),
            (4, abc(Move, 6, 1, 0)),
            (4, abc(Call, 6, 1, 2)),
            (4, abc(Move, 7, 1, 0)),
            (4, abc(Call, 7, 1, 0)),
            (4, abx(SetListOpen, 5, 1)),
            (5, abc(Move, 6, 2, 0)),
            (5, abc(Move, 7, 3, 0)),
            (5, abc(Move, 8, 4, 0)),
            (5, abc(GetTable, 9, 5, 250)),
            (5, abc(GetTable, 10, 5, 251)),
            (5, abc(GetTable, 11, 5, 252)),
            (5, abc(Move, 12, 1, 0)),
            (5, abc(Call, 12, 1, 2)),
            (5, abc(Return, 6, 8, 0)),
            (5, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["1", "2", "3", "1", "3", "nil", "1"]);
}

/// Compiled from:
/// local function two() return "y", "z" end
/// local t = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
///   21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, two() }
/// return t[1], t[32], t[33], t[40], t[41], t[42], t[43]
#[test]
fn a_list_is_set_in_batches_and_ends_with_all_of_a_calls_results() {
    let program = Build::new(34)
        .constants(&[
            Constant::Number(1.0),
            Constant::Number(2.0),
            Constant::Number(3.0),
            Constant::Number(4.0),
            Constant::Number(5.0),
            Constant::Number(6.0),
            Constant::Number(7.0),
            Constant::Number(8.0),
            Constant::Number(9.0),
            Constant::Number(10.0),
            Constant::Number(11.0),
            Constant::Number(12.0),
            Constant::Number(13.0),
            Constant::Number(14.0),
            Constant::Number(15.0),
            Constant::Number(16.0),
            Constant::Number(17.0),
            Constant::Number(18.0),
            Constant::Number(19.0),
            Constant::Number(20.0),
            Constant::Number(21.0),
            Constant::Number(22.0),
            Constant::Number(23.0),
            Constant::Number(24.0),
            Constant::Number(25.0),
            Constant::Number(26.0),
            Constant::Number(27.0),
            Constant::Number(28.0),
            Constant::Number(29.0),
            Constant::Number(30.0),
            Constant::Number(31.0),
            Constant::Number(32.0),
            Constant::Number(33.0),
            Constant::Number(34.0),
            Constant::Number(35.0),
            Constant::Number(36.0),
            Constant::Number(37.0),
            Constant::Number(38.0),
            Constant::Number(39.0),
            Constant::Number(40.0),
            Constant::Number(41.0),
            Constant::Number(42.0),
            Constant::Number(43.0),
        ])
        .locals(&[("two", 0, 54), ("t", 46, 54)])
        .function(Build::new(2).constants(&[text("y"), text("z")]).code(&[
            (1, abx(LoadConstant, 0, 0)),
            (1, abx(LoadConstant, 1, 1)),
            (1, abc(Return, 0, 3, 0)),
            (1, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(Closure, 0, 0)),
            (2, abc(NewTable, 1, 30, 0)),
            (2, abx(LoadConstant, 2, 0)),
            (2, abx(LoadConstant, 3, 1)),
            (2, abx(LoadConstant, 4, 2)),
            (2, abx(LoadConstant, 5, 3)),
            (2, abx(LoadConstant, 6, 4)),
            (2, abx(LoadConstant, 7, 5)),
            (2, abx(LoadConstant, 8, 6)),
            (2, abx(LoadConstant, 9, 7)),
            (2, abx(LoadConstant, 10, 8)),
            (2, abx(LoadConstant, 11, 9)),
            (2, abx(LoadConstant, 12, 10)),
            (2, abx(LoadConstant, 13, 11)),
            (2, abx(LoadConstant, 14, 12)),
            (2, abx(LoadConstant, 15, 13)),
            (2, abx(LoadConstant, 16, 14)),
            (2, abx(LoadConstant, 17, 15)),
            (2, abx(LoadConstant, 18, 16)),
            (2, abx(LoadConstant, 19, 17)),
            (2, abx(LoadConstant, 20, 18)),
            (2, abx(LoadConstant, 21, 19)),
            (3, abx(LoadConstant, 22, 20)),
            (3, abx(LoadConstant, 23, 21)),
            (3, abx(LoadConstant, 24, 22)),
            (3, abx(LoadConstant, 25, 23)),
            (3, abx(LoadConstant, 26, 24)),
            (3, abx(LoadConstant, 27, 25)),
            (3, abx(LoadConstant, 28, 26)),
            (3, abx(LoadConstant, 29, 27)),
            (3, abx(LoadConstant, 30, 28)),
            (3, abx(LoadConstant, 31, 29)),
            (3, abx(LoadConstant, 32, 30)),
            (3, abx(LoadConstant, 33, 31)),
            (3, abx(SetList, 1, 31)),
            (3, abx(LoadConstant, 2, 32)),
            (3, abx(LoadConstant, 3, 33)),
            (3, abx(LoadConstant, 4, 34)),
            (3, abx(LoadConstant, 5, 35)),
            (3, abx(LoadConstant, 6, 36)),
            (3, abx(LoadConstant, 7, 37)),
            (3, abx(LoadConstant, 8, 38)),
            (3, abx(LoadConstant, 9, 39)),
            (3, abc(Move, 10, 0, 0)),
            (3, abc(Call, 10, 1, 0)),
            (3, abx(SetListOpen, 1, 40)),
            (4, abc(GetTable, 2, 1, 250)),
            (4, abc(GetTable, 3, 1, 281)),
            (4, abc(GetTable, 4, 1, 282)),
            (4, abc(GetTable, 5, 1, 289)),
            (4, abc(GetTable, 6, 1, 290)),
            (4, abc(GetTable, 7, 1, 291)),
            (4, abc(GetTable, 8, 1, 292)),
            (4, abc(Return, 2, 8, 0)),
            (4, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), ["1", "32", "33", "40", r#""y""#, r#""z""#, "nil"]);
}

/// Ten thousand tail calls run in one frame. Compiled from:
/// local function down(n) if n == 0 then return "done" end return down(n - 1) end
/// local o = { n = 1 }
/// function o:add(x) self.n = self.n + x return self end
/// x = 5
/// y = x + 1
/// return down(10000), o:add(2):add(3).n, y
#[test]
fn tail_calls_take_their_callers_place_and_methods_get_their_object() {
    let program = Build::new(6)
        .constants(&[
            text("n"),
            Constant::Number(1.0),
            text("add"),
            text("x"),
            Constant::Number(5.0),
            text("y"),
            Constant::Number(10000.0),
            Constant::Number(2.0),
            Constant::Number(3.0),
        ])
        .locals(&[("down", 0, 23), ("o", 4, 23)])
        .function(
            Build::new(3)
                .parameters(1)
                .upvalues(1)
                .constants(&[Constant::Number(0.0), text("done"), Constant::Number(1.0)])
                .locals(&[("n", 0, 8)])
                .code(&[
                    (1, abc(Equal, 0, 0, 250)),
                    (1, asbx(Jump, 0, 2)),
                    (1, abx(LoadConstant, 1, 1)),
                    (1, abc(Return, 1, 2, 0)),
                    (1, abc(GetUpvalue, 1, 0, 0)),
                    (1, abc(Subtract, 2, 0, 252)),
                    (1, abc(TailCall, 1, 2, 0)),
                    (1, abc(Return, 1, 0, 0)),
                    (1, abc(Return, 0, 1, 0)),
                ]),
        )
        .function(Build::new(3).parameters(2).constants(&[text("n")]).locals(&[("self", 0, 4), ("x", 0, 4)]).code(&[
            (3, abc(GetTable, 2, 0, 250)),
            (3, abc(Add, 2, 2, 1)),
            (3, abc(SetTable, 0, 250, 2)),
            (3, abc(Return, 0, 2, 0)),
            (3, abc(Return, 0, 1, 0)),
        ]))
        .code(&[
            (1, abx(Closure, 0, 0)),
            (1, abc(Move, 0, 0, 0)),
            (2, abc(NewTable, 1, 0, 1)),
            (2, abc(SetTable, 1, 250, 251)),
            (3, abx(Closure, 2, 1)),
            (3, abc(SetTable, 1, 252, 2)),
            (4, abx(LoadConstant, 2, 4)),
            (4, abx(SetGlobal, 2, 3)),
            (5, abx(GetGlobal, 2, 3)),
            (5, abc(Add, 2, 2, 251)),
            (5, abx(SetGlobal, 2, 5)),
            (6, abc(Move, 2, 0, 0)),
            (6, abx(LoadConstant, 3, 6)),
            (6, abc(Call, 2, 2, 2)),
            (6, abc(Method, 3, 1, 252)),
            (6, abx(LoadConstant, 5, 7)),
            (6, abc(Call, 3, 3, 2)),
            (6, abc(Method, 3, 3, 252)),
            (6, abx(LoadConstant, 5, 8)),
            (6, abc(Call, 3, 3, 2)),
            (6, abc(GetTable, 3, 3, 250)),
            (6, abx(GetGlobal, 4, 5)),
            (6, abc(Return, 2, 4, 0)),
            (6, abc(Return, 0, 1, 0)),
        ]);
    assert_eq!(returned(program), [r#""done""#, "6", "6"]);
}
