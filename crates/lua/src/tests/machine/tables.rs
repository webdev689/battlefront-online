//! The table library, called from the host, each expectation as 5.0.2 gives it unless a test says otherwise.

use super::shown;
use crate::{FunctionId, LuaError, Machine, Outcome, Value};

fn tables() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_table();
    machine
}

/// What `table.<name>` gives for its arguments, called from the host: its results as `shown` writes them, or "error"
/// and the message.
fn called(machine: &mut Machine, name: &str, arguments: &[Value]) -> Vec<String> {
    let Value::Table(library) = machine.global("table") else { panic!("`table` is a table") };
    let key = machine.string(name);
    let function = machine.heap.table(library).get(key);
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

fn numbers(machine: &mut Machine, numbers: &[f64]) -> Value {
    let list: Vec<_> = numbers.iter().map(|&number| Value::Number(number)).collect();
    table(machine, &list, &[])
}

/// A table's values from one place to another, read raw, as `shown` writes them.
fn places(machine: &Machine, table: Value, from: i32, to: i32) -> Vec<String> {
    let Value::Table(table) = table else { panic!("a table") };
    let values: Vec<_> =
        (from..=to).map(|index| machine.heap.table(table).get(Value::Number(f64::from(index)))).collect();
    shown(machine, &values)
}

#[test]
fn getn_takes_the_field_n_then_the_length_setn_gave_then_counts_to_the_first_nil() {
    let mut machine = tables();
    let (one, five) = (Value::Number(1.0), Value::Number(5.0));
    let (text_five, text_x) = (machine.string("5"), machine.string("x"));
    // Held across the calls below, which the collector may run in.
    machine.keep(text_five);
    machine.keep(text_x);
    let cases = [
        (vec![], vec![], "0"),
        (vec![one, one, one], vec![], "3"),
        (vec![one, Value::Nil, one], vec![], "1"),
        (vec![], vec![("n", five)], "5"),
        (vec![], vec![("n", text_five)], "5"),
        (vec![one, one], vec![("n", Value::Number(-1.0))], "2"),
        (vec![], vec![("n", Value::Number(2.7))], "2"),
        (vec![one], vec![("n", Value::Number(1e10))], "1"),
        (vec![one], vec![("n", text_x)], "1"),
    ];
    for (list, fields, expected) in cases {
        let list = table(&mut machine, &list, &fields);
        assert_eq!(called(&mut machine, "getn", &[list]), [expected], "{fields:?}");
    }
    let plain = table(&mut machine, &[], &[]);
    called(&mut machine, "setn", &[plain, five]);
    assert_eq!(called(&mut machine, "getn", &[plain]), ["5"]);
    assert_eq!(places(&machine, plain, 1, 1), ["nil"]);
    called(&mut machine, "setn", &[plain, Value::Number(-1.0)]);
    assert_eq!(called(&mut machine, "getn", &[plain]), ["0"]);
    // A field `n` that is a number, or a string read as one, is where the length goes.
    let two = machine.string("2");
    let counted = table(&mut machine, &[], &[("n", two)]);
    called(&mut machine, "setn", &[counted, Value::Number(4.0)]);
    let Value::Table(counted) = counted else { panic!("a table") };
    let n = machine.string("n");
    assert_eq!(shown(&machine, &[machine.heap.table(counted).get(n)]), ["4"]);
    let error = called(&mut machine, "getn", &[Value::Nil]);
    assert_eq!(error, ["error", "bad argument #1 to `?' (table expected, got nil)"]);
}

#[test]
fn insert_moves_those_after_up_and_a_place_past_the_end_makes_it_the_end() {
    let mut machine = tables();
    let list = numbers(&mut machine, &[1.0, 2.0, 3.0]);
    called(&mut machine, "insert", &[list, Value::Number(4.0)]);
    called(&mut machine, "insert", &[list, Value::Number(1.0), Value::Number(0.0)]);
    assert_eq!(places(&machine, list, 0, 6), ["nil", "0", "1", "2", "3", "4", "nil"]);
    let x = machine.string("x");
    called(&mut machine, "insert", &[list, Value::Number(10.0), x]);
    assert_eq!(called(&mut machine, "getn", &[list]), ["10"]);
    let z = machine.string("z");
    called(&mut machine, "insert", &[list, Value::Number(0.0), z]);
    assert_eq!(called(&mut machine, "getn", &[list]), ["11"]);
    let expected = ["\"z\"", "nil", "0", "1", "2", "3", "4", "nil", "nil", "nil", "nil", "\"x\"", "nil"];
    assert_eq!(places(&machine, list, 0, 12), expected);
    let error = called(&mut machine, "insert", &[list]);
    assert_eq!(error, ["error", "bad argument #2 to `?' (number expected, got no value)"]);
}

#[test]
fn remove_moves_those_after_down_and_gives_nothing_from_an_empty_list() {
    let mut machine = tables();
    let list = numbers(&mut machine, &[1.0, 2.0, 3.0, 4.0]);
    assert_eq!(called(&mut machine, "remove", &[list, Value::Number(1.0)]), ["1"]);
    assert_eq!(places(&machine, list, 1, 4), ["2", "3", "4", "nil"]);
    assert_eq!(called(&mut machine, "remove", &[list, Value::Number(5.0)]), ["nil"]);
    assert_eq!(called(&mut machine, "getn", &[list]), ["2"]);
    assert_eq!(called(&mut machine, "remove", &[list]), ["3"]);
    let empty = table(&mut machine, &[], &[]);
    assert!(called(&mut machine, "remove", &[empty]).is_empty());
    let counted = table(&mut machine, &[], &[("n", Value::Number(3.0))]);
    assert_eq!(called(&mut machine, "remove", &[counted]), ["nil"]);
    assert_eq!(called(&mut machine, "getn", &[counted]), ["2"]);
}

#[test]
fn concat_joins_strings_and_numbers_from_i_to_j_the_list_s_length_where_j_is_0() {
    let mut machine = tables();
    let list = numbers(&mut machine, &[1.0, 2.0, 3.0]);
    let comma = machine.string(", ");
    // Held across the calls below, which the collector may run in.
    machine.keep(list);
    machine.keep(comma);
    assert_eq!(called(&mut machine, "concat", &[list]), ["\"123\""]);
    assert_eq!(called(&mut machine, "concat", &[list, comma, Value::Number(2.0)]), ["\"2, 3\""]);
    let backwards = [list, comma, Value::Number(3.0), Value::Number(2.0)];
    assert_eq!(called(&mut machine, "concat", &backwards), ["\"\""]);
    let written = numbers(&mut machine, &[1.5, 1e100, -0.0, 1.0 / 3.0]);
    let space = machine.string(" ");
    assert_eq!(called(&mut machine, "concat", &[written, space]), ["\"1.5 1e+100 -0 0.33333333333333\""]);
    let mixed = table(&mut machine, &[Value::Number(1.0), Value::Boolean(true)], &[]);
    let error = called(&mut machine, "concat", &[mixed]);
    assert_eq!(error, ["error", "bad argument #1 to `?' (table contains non-strings)"]);
    // The separator is checked before the table.
    let error = called(&mut machine, "concat", &[Value::Nil, list]);
    assert_eq!(error, ["error", "bad argument #2 to `?' (string expected, got table)"]);
}

/// An order that prints what it compares, then answers `<`.
fn printed_order(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let print = machine.global("print");
    machine.call(print, &arguments)?;
    let [Value::Number(left), Value::Number(right)] = arguments[..] else { panic!("two numbers") };
    Ok(Outcome::Return(vec![Value::Boolean(left < right)]))
}

#[expect(clippy::unnecessary_wraps, reason = "a native's signature")]
fn always(_: &mut Machine, _: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    Ok(Outcome::Return(vec![Value::Boolean(true)]))
}

#[test]
fn sort_compares_in_5_0_s_order_and_refuses_an_order_that_is_not_one() {
    let mut machine = tables();
    let native = machine.register_native("printed order", printed_order);
    let order = machine.native_function(native, Vec::new());
    let list = numbers(&mut machine, &[5.0, 3.0, 8.0, 1.0, 9.0, 2.0, 7.0]);
    assert!(called(&mut machine, "sort", &[list, order]).is_empty());
    assert_eq!(places(&machine, list, 1, 7), ["1", "2", "3", "5", "7", "8", "9"]);
    let compared = String::from_utf8(machine.take_output()).unwrap();
    let compared: Vec<_> = compared.lines().map(|line| line.replace('\t', "<")).collect();
    let expected = "7<5 1<5 3<5 8<5 5<9 5<2 8<5 5<2 7<9 8<7 9<8 2<1 3<1 2<3";
    assert_eq!(compared.join(" "), expected);
    let native = machine.register_native("always", always);
    let always = machine.native_function(native, Vec::new());
    let list = numbers(&mut machine, &[5.0, 4.0, 3.0, 2.0, 1.0, 6.0, 7.0, 8.0]);
    assert_eq!(called(&mut machine, "sort", &[list, always]), ["error", "invalid order function for sorting"]);
    let x = machine.string("x");
    let mixed = table(&mut machine, &[Value::Number(1.0), x], &[]);
    assert_eq!(called(&mut machine, "sort", &[mixed]), ["error", "attempt to compare string with number"]);
    let error = called(&mut machine, "sort", &[list, Value::Number(5.0)]);
    assert_eq!(error, ["error", "bad argument #2 to `?' (function expected, got number)"]);
}

/// Gives its first argument back where the second is 20 or 6, else nothing.
#[expect(clippy::unnecessary_wraps, reason = "a native's signature")]
fn found(_: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let wanted = matches!(arguments[1], Value::Number(value) if value == 20.0 || value == 6.0);
    Ok(Outcome::Return(if wanted { vec![arguments[0], Value::Boolean(true)] } else { Vec::new() }))
}

#[test]
fn foreach_and_foreachi_stop_at_the_first_answer_but_nil() {
    let mut machine = tables();
    let native = machine.register_native("found", found);
    let found = machine.native_function(native, Vec::new());
    let list = numbers(&mut machine, &[10.0, 20.0, 30.0]);
    assert_eq!(called(&mut machine, "foreach", &[list, found]), ["2"]);
    let list = numbers(&mut machine, &[5.0, 6.0, 7.0]);
    assert_eq!(called(&mut machine, "foreachi", &[list, found]), ["2"]);
    let list = numbers(&mut machine, &[5.0]);
    assert!(called(&mut machine, "foreachi", &[list, found]).is_empty());
    let error = called(&mut machine, "foreach", &[list, Value::Nil]);
    assert_eq!(error, ["error", "bad argument #2 to `?' (function expected, got nil)"]);
}

/// Claude's call: each element a native loops over is a step of the run, so a length set far past a list's end runs
/// into the limit where 5.0 would hold the machine for minutes.
#[test]
fn a_length_set_far_past_a_list_s_end_runs_into_the_run_limit() {
    let mut machine = tables();
    machine.set_run_limit(10_000);
    let list = table(&mut machine, &[], &[]);
    called(&mut machine, "setn", &[list, Value::Number(1e9)]);
    let too_long = "script ran too long without yielding (a loop that never ends?)";
    assert_eq!(called(&mut machine, "insert", &[list, Value::Number(1.0), Value::Boolean(true)]), ["error", too_long]);
}
