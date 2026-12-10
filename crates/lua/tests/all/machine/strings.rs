//! The string library, called from the host, each expectation as 5.0.2 gives it unless a test says otherwise.

use std::sync::Arc;

use super::{Build, loaded, shown};
use crate::chunks::{abc, abx};
use lua::Opcode::{Closure, GetUpvalue, LoadConstant, Move, Return};
use lua::{Constant, FunctionId, LuaError, Machine, Outcome, Value, read_chunk, write_chunk};

/// An argument as the host gives it.
#[derive(Clone, Copy)]
enum Given<'text> {
    Text(&'text [u8]),
    Number(f64),
    Table,
}

use Given::{Number, Table, Text};

fn strings() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_string();
    machine
}

fn library_function(machine: &mut Machine, name: &str) -> Value {
    let Value::Table(library) = machine.global("string") else { panic!("`string` is a table") };
    let key = machine.string(name);
    machine.heap.table(library).get(key)
}

fn values(machine: &mut Machine, arguments: &[Given]) -> Vec<Value> {
    let value = |machine: &mut Machine, argument: &Given| match *argument {
        Text(text) => machine.string(text),
        Number(number) => Value::Number(number),
        Table => Value::Table(machine.heap.new_table()),
    };
    arguments.iter().map(|argument| value(machine, argument)).collect()
}

/// What `string.<name>` gives for its arguments, called from the host: its results as `shown` writes them, or
/// "error" and the message.
fn called(machine: &mut Machine, name: &str, arguments: &[Given]) -> Vec<String> {
    let function = library_function(machine, name);
    let arguments = values(machine, arguments);
    match machine.call(function, &arguments) {
        Ok(values) => shown(machine, &values),
        Err(error) => vec!["error".into(), error.message(&machine.heap)],
    }
}

/// The bytes of the string `string.<name>` gives first.
fn bytes(machine: &mut Machine, name: &str, arguments: &[Given]) -> Vec<u8> {
    let function = library_function(machine, name);
    let arguments = values(machine, arguments);
    let Value::String(string) = machine.call(function, &arguments).unwrap()[0] else { panic!("a string") };
    machine.heap.bytes(string).to_vec()
}

/// Each case's name, arguments and what 5.0.2 gives.
type Cases<'case> = [(&'case str, &'case [Given<'case>], &'case [&'case str])];

fn check(machine: &mut Machine, cases: &Cases) {
    for &(name, arguments, expected) in cases {
        assert_eq!(called(machine, name, arguments), expected, "{name}");
    }
}

#[test]
fn places_count_from_either_end_and_letters_are_the_c_locale_s() {
    let mut machine = strings();
    check(
        &mut machine,
        &[
            ("sub", &[Text(b"hello"), Number(2.0), Number(4.0)], &[r#""ell""#]),
            ("sub", &[Text(b"hello"), Number(-3.0)], &[r#""llo""#]),
            ("sub", &[Text(b"hello"), Number(0.0)], &[r#""hello""#]),
            ("sub", &[Text(b"hello"), Number(4.0), Number(2.0)], &[r#""""#]),
            ("byte", &[Text(b"A")], &["65"]),
            ("byte", &[Text(b"abc"), Number(-1.0)], &["99"]),
            ("byte", &[Text(b"abc"), Number(10.0)], &[]),
            ("len", &[Text(b"a\0b")], &["3"]),
            ("upper", &[Text(b"aBc1")], &[r#""ABC1""#]),
            ("rep", &[Text(b"ab"), Number(3.0)], &[r#""ababab""#]),
            ("rep", &[Text(b"x"), Number(-1.0)], &[r#""""#]),
            ("char", &[Number(72.0), Number(105.0)], &[r#""Hi""#]),
            ("char", &[Number(256.0)], &["error", "bad argument #1 to `?' (invalid value)"]),
        ],
    );
    assert_eq!(bytes(&mut machine, "lower", &[Text(b"\xc0B")]), b"\xc0b");
}

#[test]
fn find_gives_where_a_pattern_matches_and_its_captures() {
    let mut machine = strings();
    check(
        &mut machine,
        &[
            ("find", &[Text(b"hello world"), Text(b"o w")], &["5", "7"]),
            ("find", &[Text(b"key = value"), Text(b"(%w+)%s*=%s*(%w+)")], &["1", "11", r#""key""#, r#""value""#]),
            ("find", &[Text(b"a.b"), Text(b"."), Number(1.0), Number(1.0)], &["2", "2"]),
            ("find", &[Text(b"abc"), Text(b"b"), Number(-1.0)], &["nil"]),
            ("find", &[Text(b"abc"), Text(b"^b")], &["nil"]),
            ("find", &[Text(b"abc"), Text(b"()b()")], &["2", "2", "2", "3"]),
            ("find", &[Text(b"THE (quick) fox"), Text(b"%((%a+)%)")], &["5", "11", r#""quick""#]),
            ("find", &[Text(b"x(a(b)c)y"), Text(b"%b()")], &["2", "8"]),
            ("find", &[Text(b"<a><b>"), Text(b"<.->")], &["1", "3"]),
            ("find", &[Text(b"<a><b>"), Text(b"<.*>")], &["1", "6"]),
            ("find", &[Text(b"THE (quick) fox"), Text(b"%f[%a]%a+"), Number(4.0)], &["6", "10"]),
            // C's `char` is signed, so an escaped byte past 127 is never the byte itself; a plain one is.
            ("find", &[Text(b"\xe9"), Text(b"%\xe9")], &["nil"]),
            ("find", &[Text(b"\xe9"), Text(b"\xe9")], &["1", "1"]),
        ],
    );
}

/// A replacement for `gsub` that gives a match's upper case, but `false` for `b`, which 5.0 replaces with nothing.
fn raised(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let Value::String(matched) = arguments[0] else { panic!("a string") };
    let bytes = machine.heap.bytes(matched).to_ascii_uppercase();
    Ok(Outcome::Return(vec![if bytes == b"B" { Value::Boolean(false) } else { machine.string(bytes) }]))
}

#[test]
fn gsub_replaces_each_match_as_5_0_does() {
    let mut machine = strings();
    let no_capture = ["error", "invalid capture index"];
    check(
        &mut machine,
        &[
            ("gsub", &[Text(b"hello world"), Text(b"o"), Text(b"0")], &[r#""hell0 w0rld""#, "2"]),
            ("gsub", &[Text(b"hello"), Text(b""), Text(b"-")], &[r#""-h-e-l-l-o-""#, "6"]),
            ("gsub", &[Text(b"aaa"), Text(b"a"), Text(b"b"), Number(2.0)], &[r#""bba""#, "2"]),
            ("gsub", &[Text(b"hello world"), Text(b"(%w+) (%w+)"), Text(b"%2 %1")], &[r#""world hello""#, "1"]),
            ("gsub", &[Text(b"abc"), Text(b"%w"), Text(b"%%")], &[r#""%%%""#, "3"]),
            // 5.0 has no `%0`, and `%1` is no capture where the pattern has none.
            ("gsub", &[Text(b"abc"), Text(b"%w"), Text(b"%0")], &no_capture),
            ("gsub", &[Text(b"abc"), Text(b"%w"), Text(b"%1")], &no_capture),
            (
                "gsub",
                &[Text(b"abc"), Text(b"%w"), Table],
                &["error", "bad argument #3 to `?' (string or function expected)"],
            ),
        ],
    );
    // A `%` ending the replacement escapes C's terminator.
    assert_eq!(bytes(&mut machine, "gsub", &[Text(b"a"), Text(b"a"), Text(b"%")]), b"\0");
    let native = machine.register_native("raised", raised);
    let function = machine.native_function(native, Vec::new());
    let gsub = library_function(&mut machine, "gsub");
    let arguments = [machine.string("abc"), machine.string("%w"), function];
    let replaced = machine.call(gsub, &arguments).unwrap();
    assert_eq!(shown(&machine, &replaced), [r#""AC""#, "3"]);
}

#[test]
fn gfind_gives_each_match_in_turn_an_empty_one_moving_on_a_byte() {
    let mut machine = strings();
    let mut walked = |subject: &str, pattern: &str| {
        let gfind = library_function(&mut machine, "gfind");
        let arguments = [machine.string(subject), machine.string(pattern)];
        let step = machine.call(gfind, &arguments).unwrap()[0];
        let mut matches = Vec::new();
        loop {
            let values = machine.call(step, &[]).unwrap();
            let found = shown(&machine, &values);
            if found.is_empty() {
                return matches;
            }
            matches.push(found.join(" "));
        }
    };
    assert_eq!(walked("one two  three", "%a+"), [r#""one""#, r#""two""#, r#""three""#]);
    assert_eq!(walked("a=1, b=2", "(%w+)=(%w+)"), [r#""a" "1""#, r#""b" "2""#]);
    assert_eq!(walked("abc", "x*"), [r#""""#; 4]);
}

#[test]
fn format_writes_each_item_as_c_s_printf_does() {
    let mut machine = strings();
    let items = b"%5.2f|%-5d|%05d|%x|%X|%#o|%e|%g|%s|%6s|%-4s|%.2s|%c|%%";
    let arguments = [
        Text(items),
        Number(1.234),
        Number(42.0),
        Number(-42.0),
        Number(255.0),
        Number(255.0),
        Number(8.0),
        Number(12_345.678),
        Number(0.0001),
        Text(b"s"),
        Text(b"pad"),
        Text(b"l"),
        Text(b"cut"),
        Number(65.0),
    ];
    let written = r#"" 1.23|42   |-0042|ff|FF|010|1.234568e+04|0.0001|s|   pad|l   |cu|A|%""#;
    check(
        &mut machine,
        &[
            ("format", &arguments, &[written]),
            (
                "format",
                &[Text(b"%+d % d %.3d %5.1f"), Number(5.0), Number(5.0), Number(7.0), Number(f64::INFINITY)],
                &[r#""+5  5 007   inf""#],
            ),
            ("format", &[Text(b"%g %g"), Number(1e20), Number(100_000.0)], &[r#""1e+20 100000""#]),
            // An item is cut at its first zero byte, as 5.0 adds it by its length in C.
            ("format", &[Text(b"%s|%5s"), Text(b"a\0b"), Text(b"a\0b")], &[r#""a|    a""#]),
            ("format", &[Text(b"%y"), Number(1.0)], &["error", "invalid option to `format'"]),
            ("format", &[Text(b"%100d"), Number(1.0)], &["error", "invalid format (width or precision too long)"]),
            ("format", &[Text(b"%-+ #0-+ #0-+ #0-+ #05d"), Number(1.0)], &["error", "invalid format (too long)"]),
            ("format", &[Text(b"%1$d"), Number(1.0)], &["error", "obsolete option (d$) to `format'"]),
            ("format", &[Text(b"%d"), Text(b"x")], &["error", "bad argument #2 to `?' (number expected, got string)"]),
        ],
    );
    let quoted = bytes(&mut machine, "format", &[Text(b"%q"), Text(b"a \"b\"\n\0\\")]);
    assert_eq!(quoted, b"\"a \\\"b\\\"\\\n\\000\\\\\"");
}

/// The reference's cases (`tools/test-lua-compat.mjs`) for its `string.format` (`COMPAT` in `lua.js`), which cuts a
/// whole number's fraction toward 0 as 5.0's cast to C's `int` does. The reference runs them in programs, joining
/// some; here each is called alone.
#[test]
#[expect(clippy::approx_constant, reason = "the reference's 3.14159, written for `%5.1f` to cut")]
fn format_cuts_a_fraction_toward_0_for_a_whole_number_s_item() {
    let mut machine = strings();
    let items = [Text(b"%d items %s %5.1f %d"), Number(2.7), Text(b"x"), Number(3.14159), Number(-2.7)];
    check(
        &mut machine,
        &[
            ("format", &items, &[r#""2 items x   3.1 -2""#]),
            ("format", &[Text(b"%d"), Number(5.0)], &[r#""5""#]),
            ("format", &[Text(b"%d"), Number(5.9)], &[r#""5""#]),
            ("format", &[Text(b"%x"), Number(255.5)], &[r#""ff""#]),
            ("format", &[Text(b"100%% of %s"), Text(b"all")], &[r#""100% of all""#]),
            ("format", &[Text(b"%d-%d"), Number(1.5), Number(2.5)], &[r#""1-2""#]),
            ("format", &[Text(b"%d-%d"), Number(3.5), Number(4.5)], &[r#""3-4""#]),
        ],
    );
}

/// Claude's calls: NaN is `nan` whatever its sign, as `tostring` writes it, where glibc writes `-nan`; and an item's
/// flags end at the format's end, where 5.0 reads on past it, so a lone `%` is an invalid option.
#[test]
fn format_writes_nan_plainly_and_stops_at_the_format_s_end() {
    let mut machine = strings();
    check(
        &mut machine,
        &[
            ("format", &[Text(b"%f %5.1f"), Number(-f64::NAN), Number(f64::NAN)], &[r#""nan   nan""#]),
            ("format", &[Text(b"%"), Number(1.0)], &["error", "invalid option to `format'"]),
        ],
    );
}

#[test]
fn a_malformed_pattern_is_refused_with_5_0_s_words() {
    let mut machine = strings();
    let cases: [(Vec<u8>, &str); 7] = [
        (b"[a".into(), "malformed pattern (missing `]')"),
        (b"(a".into(), "unfinished capture"),
        (b"%1".into(), "invalid capture index"),
        (b"%b".into(), "unbalanced pattern"),
        (b"%f".into(), "missing `[' after `%f' in pattern"),
        (b"()".repeat(33), "too many captures"),
        // Claude's call: 5.0 writes this message wrong, having no way to write a `'` after a `%`.
        (b"%".into(), "malformed pattern (ends with `%')"),
    ];
    for (pattern, message) in cases {
        assert_eq!(called(&mut machine, "find", &[Text(b"a"), Text(&pattern)]), ["error", message]);
    }
}

/// Claude's call: a match goes at most 200 calls deep, as 5.1's does, where 5.0's goes as deep as C's stack.
#[test]
fn a_match_too_deep_is_too_complex() {
    let mut machine = strings();
    let (subject, pattern) = (b"a".repeat(199), b"a?".repeat(199));
    assert_eq!(called(&mut machine, "find", &[Text(&subject), Text(&pattern)]), ["1", "199"]);
    let (subject, pattern) = (b"a".repeat(300), b"a?".repeat(300));
    assert_eq!(called(&mut machine, "find", &[Text(&subject), Text(&pattern)]), ["error", "pattern too complex"]);
}

/// Claude's call: each copy `rep` makes, each step of a match and each byte `dump` writes is a step of the run, so
/// none can hold the machine past its limit.
#[test]
fn copies_match_steps_and_dumped_bytes_run_into_the_run_limit() {
    let too_long = ["error", "script ran too long without yielding (a loop that never ends?)"];
    let mut machine = strings();
    machine.set_run_limit(10_000);
    assert_eq!(called(&mut machine, "rep", &[Text(b"x"), Number(2_147_483_647.0)]), too_long);
    let (subject, pattern) = (b"a".repeat(40), b"a*a*a*a*b");
    assert_eq!(called(&mut machine, "find", &[Text(&subject), Text(pattern)]), too_long);
    let (mut machine, function) = upvalues();
    machine.set_run_limit(20);
    let dump = library_function(&mut machine, "dump");
    let error = machine.call(dump, &[function]).unwrap_err();
    assert_eq!(error.message(&machine.heap), too_long[1]);
}

/// `local up = 1 return function() return up end, function() return 2 end`, loaded as `story`.
fn upvalues() -> (Machine, Value) {
    let (mut machine, function) = loaded(
        Build::new(3)
            .constants(&[Constant::Number(1.0)])
            .locals(&[("up", 1, 5)])
            .function(Build::new(2).upvalues(1).code(&[
                (2, abc(GetUpvalue, 0, 0, 0)),
                (2, abc(Return, 0, 2, 0)),
                (2, abc(Return, 0, 1, 0)),
            ]))
            .function(Build::new(2).constants(&[Constant::Number(2.0)]).code(&[
                (2, abx(LoadConstant, 0, 0)),
                (2, abc(Return, 0, 2, 0)),
                (2, abc(Return, 0, 1, 0)),
            ]))
            .code(&[
                (1, abx(LoadConstant, 0, 0)),
                (2, abx(Closure, 1, 0)),
                (2, abc(Move, 0, 0, 0)),
                (2, abx(Closure, 2, 1)),
                (2, abc(Return, 1, 3, 0)),
                (2, abc(Return, 0, 1, 0)),
            ]),
    );
    machine.open_string();
    (machine, function)
}

/// 5.0 dumps the last argument, though it checks the first, and refuses a function with upvalues.
#[test]
fn dump_writes_a_lua_function_s_chunk_and_refuses_the_rest() {
    let (mut machine, story) = upvalues();
    let closures = machine.call(story, &[]).unwrap();
    // Held across the calls below, which the collector may run in.
    for value in [story, closures[0], closures[1]] {
        machine.keep(value);
    }
    let Value::Function(chunk) = story else { panic!("a function") };
    let lua::Function::Lua(loaded) = machine.heap.function(chunk) else { panic!("a Lua function") };
    let (proto, inner) = (Arc::clone(&loaded.code.proto), Arc::clone(&loaded.code.proto.functions[1]));
    let dump = library_function(&mut machine, "dump");
    let Value::String(dumped) = machine.call(dump, &[story]).unwrap()[0] else { panic!("a string") };
    assert_eq!(machine.heap.bytes(dumped), write_chunk(&proto));
    assert_eq!(read_chunk(machine.heap.bytes(dumped)).unwrap(), *proto);
    let Value::String(dumped) = machine.call(dump, &[closures[1]]).unwrap()[0] else { panic!("a string") };
    assert_eq!(read_chunk(machine.heap.bytes(dumped)).unwrap(), *inner);
    let print = machine.global("print");
    for arguments in [vec![closures[0]], vec![print], vec![story, Value::Number(1.0)]] {
        let error = machine.call(dump, &arguments).unwrap_err();
        assert_eq!(error.message(&machine.heap), "unable to dump given function");
    }
    let error = machine.call(dump, &[]).unwrap_err();
    assert_eq!(error.message(&machine.heap), "bad argument #1 to `?' (function expected, got no value)");
}
