//! The bridge between the engine and its scripts, against what the reference's `lua.js` gives on its Fengari, or 5.0
//! where a test says so.

use scripts::{Called, Environment, HostValue, Record, ScriptMachine, Step, script_key};

fn machine(modules: &'static [(&'static str, &'static str)]) -> ScriptMachine {
    let source = move |key: &[u8]| {
        modules.iter().find(|(name, _)| name.as_bytes() == key).map(|(_, source)| source.as_bytes().to_vec())
    };
    ScriptMachine::new(Box::new(source), || 0.5)
}

fn ran(machine: &mut ScriptMachine, source: &str) -> Environment {
    let environment = machine.scripts().environment(&Record::new());
    assert_eq!(machine.scripts().run(source.as_bytes(), b"story", environment), None);
    environment
}

fn number(number: f64) -> HostValue {
    HostValue::Number(number)
}

fn keys(value: &HostValue) -> Vec<String> {
    let HostValue::Record(record) = value else { panic!("not a record: {value:?}") };
    record.entries().iter().map(|(key, _)| String::from_utf8_lossy(key).into_owned()).collect()
}

#[test]
fn a_table_of_the_numbers_one_to_its_count_is_a_list() {
    let mut machine = machine(&[]);
    let environment = ran(&mut machine, "t = {1, 2, 3} e = {} h = {1, nil, 3}");
    assert_eq!(machine.scripts().read(environment, b"t"), HostValue::List(vec![number(1.0), number(2.0), number(3.0)]));
    assert_eq!(machine.scripts().read(environment, b"e"), HostValue::List(Vec::new()));
    assert_eq!(keys(&machine.scripts().read(environment, b"h")), ["1", "3"]);
}

#[test]
fn a_record_keeps_its_keys_as_javascript_does_array_indices_first() {
    let mut machine = machine(&[]);
    let environment =
        ran(&mut machine, r#"q = {b = 1, [1] = "x", a = 2, ["2"] = 3, [-1] = 4} u = {[1] = 1, [2.5] = 2}"#);
    assert_eq!(keys(&machine.scripts().read(environment, b"q")), ["1", "2", "b", "a", "-1"]);
    assert_eq!(keys(&machine.scripts().read(environment, b"u")), ["1", "2.5"]);
}

#[test]
fn values_under_other_keys_follow_a_list_and_leave_a_record() {
    let mut machine = machine(&[]);
    let environment = ran(&mut machine, "w = {[{}] = 1, [true] = 2, 5} r = {[{}] = 1, a = 2}");
    assert_eq!(machine.scripts().read(environment, b"w"), HostValue::List(vec![number(5.0), number(1.0), number(2.0)]));
    assert_eq!(keys(&machine.scripts().read(environment, b"r")), ["a"]);
}

#[test]
fn tables_deeper_than_six_read_as_nil() {
    let mut machine = machine(&[]);
    let environment = ran(&mut machine, "t = {} t.t = t");
    let mut value = machine.scripts().read(environment, b"t");
    let mut depth = 0;
    while let HostValue::Record(record) = value {
        value = record.get("t").cloned().unwrap();
        depth += 1;
    }
    assert_eq!((depth, value), (7, HostValue::Nil));
}

#[test]
fn the_engine_s_values_are_pushed_records_by_text_and_lists_from_one() {
    let mut machine = machine(&[]);
    let environment = machine.scripts().environment(&Record::new());
    let record: Record = [("b", number(1.0)), ("2", HostValue::text("x")), ("a", HostValue::Nil)].into_iter().collect();
    machine.scripts().set(environment, b"r", &HostValue::Record(record));
    machine.scripts().set(environment, b"l", &HostValue::List(vec![number(1.0), HostValue::Nil, number(3.0)]));
    let walk = r#"kt = {} for k, v in pairs(r) do kt[type(k) .. ":" .. k] = v end n = l[3] gap = l[2] == nil"#;
    assert_eq!(machine.scripts().run(walk.as_bytes(), b"walk", environment), None);
    assert_eq!(keys(&machine.scripts().read(environment, b"kt")), ["string:2", "string:b"]);
    assert_eq!(machine.scripts().read(environment, b"n"), number(3.0));
    assert_eq!(machine.scripts().read(environment, b"gap"), HostValue::Boolean(true));
}

#[test]
fn numbers_cross_as_doubles_where_fengari_wraps_or_refuses_them() {
    // Lua 5.0: Fengari's whole numbers are 32 bits, so the reference refuses to push 2^40 and makes 2^30 * 2 negative.
    let mut machine = machine(&[]);
    let environment = machine.scripts().environment(&Record::new());
    machine.scripts().set(environment, b"big", &number(1_099_511_627_776.0));
    assert_eq!(machine.scripts().run(b"twice = big * 2 wide = 1073741824 * 2", b"story", environment), None);
    assert_eq!(machine.scripts().read(environment, b"twice"), number(2_199_023_255_552.0));
    assert_eq!(machine.scripts().read(environment, b"wide"), number(2_147_483_648.0));
}

#[test]
fn a_script_s_globals_fall_back_to_the_machine_s_and_hold_the_values_given() {
    let mut machine = machine(&[]);
    let values: Record = [("x", number(5.0))].into_iter().collect();
    let environment = machine.scripts().environment(&values);
    assert_eq!(machine.scripts().run(b"y = x + 1 kind = type(_G)", b"story", environment), None);
    assert_eq!(machine.scripts().read(environment, b"y"), number(6.0));
    assert_eq!(machine.scripts().read(environment, b"kind"), HostValue::text("table"));
    assert!(matches!(machine.scripts().read(environment, b"type"), HostValue::Function(_)));
}

#[test]
fn require_loads_a_script_once_by_its_key_and_gives_true_for_nothing() {
    let mut machine = machine(&[("LIB/UTIL", "count = (count or 0) + 1 return { n = count }"), ("NONE", "x = 1")]);
    let source = r#"a = require("lib.util") b = require("Lib\\Util.LUA") c = require("none")
        ok, missing = pcall(require, "nope")"#;
    let environment = ran(&mut machine, source);
    assert_eq!(machine.scripts().read(environment, b"count"), number(1.0));
    assert_eq!(machine.scripts().read(environment, b"c"), HostValue::Boolean(true));
    assert_eq!(machine.scripts().read(environment, b"missing"), HostValue::text("module 'nope' not found"));
    assert_eq!(script_key(b"Story\\Plots.Act_I.lua"), b"STORY/PLOTS/ACT_I");
}

#[test]
fn a_script_is_loaded_before_it_runs_so_one_failed_or_requiring_itself_gives_true() {
    let mut machine = machine(&[("BAD", "error('broken', 0)"), ("SELF", "return require('self')")]);
    let source = "first, why = pcall(require, 'bad') again = require('bad') itself = require('self')";
    let environment = ran(&mut machine, source);
    assert_eq!(machine.scripts().read(environment, b"why"), HostValue::text("broken"));
    assert_eq!(machine.scripts().read(environment, b"again"), HostValue::Boolean(true));
    assert_eq!(machine.scripts().read(environment, b"itself"), HostValue::Boolean(true));
}

#[test]
fn calls_give_the_first_result_or_say_what_went_wrong() {
    let mut machine = machine(&[]);
    let environment = ran(&mut machine, "function f(a) return a, 2 end function h() error('boom') end n = 1");
    assert_eq!(machine.scripts().call(environment, b"f", &[number(7.0)]), Called::Returned(number(7.0)));
    assert_eq!(machine.scripts().call(environment, b"n", &[]), Called::Missing);
    assert_eq!(machine.scripts().call(environment, b"h", &[]), Called::Failed(b"story:1: boom".to_vec()));
    let reference = machine.scripts().function_ref(environment, b"f").unwrap();
    assert_eq!(machine.scripts().call_ref(&reference, &[HostValue::text("x")]), Called::Returned(HostValue::text("x")));
    let again = machine.scripts().function_ref(environment, b"f").unwrap();
    assert!(reference != again && machine.scripts().same_ref(&reference, &again));
    machine.scripts().free(&again);
    assert!(!machine.scripts().same_ref(&reference, &again));
    assert_eq!(machine.scripts().call_ref(&again, &[]), Called::Failed(b"attempt to call a nil value".to_vec()));
}

#[test]
fn a_run_s_error_is_its_message_where_text_or_a_number() {
    let mut machine = machine(&[]);
    let environment = machine.scripts().environment(&Record::new());
    assert_eq!(machine.scripts().run(b"error({})", b"story", environment), None);
    assert_eq!(machine.scripts().run(b"error(12, 0)", b"story", environment), Some(b"12".to_vec()));
    assert_eq!(machine.scripts().run(b"error('at')", b"story", environment), Some(b"story:1: at".to_vec()));
}

#[test]
fn a_thread_takes_its_arguments_once_and_gives_its_last_yielded_value() {
    let mut machine = machine(&[]);
    let environment = ran(&mut machine, "function co(a) local b = coroutine.yield(a + 1, 'second') return b end");
    let mut thread = machine.scripts().thread(environment, b"co").unwrap();
    assert_eq!(machine.scripts().resume(&mut thread, &[number(5.0)]), Step::Yielded(HostValue::text("second")));
    assert_eq!(machine.scripts().resume(&mut thread, &[number(9.0)]), Step::Ended);
    assert!(machine.scripts().thread(environment, b"nothing").is_none());
}
