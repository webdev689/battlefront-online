//! The compiler and `loadstring`, each expectation as Lua 5.0.3 gives it unless a test says otherwise. Each
//! listing is 5.0.3's `string.dump` of the same source read back.

use super::machine::shown;
use crate::{Format, Machine, Proto, compile, read_chunk, write_chunk};

fn compiled(source: &str) -> Proto {
    compile(source.as_bytes(), b"=story").unwrap()
}

/// A source refused, in 5.0's words.
fn refused(source: &[u8], name: &str) -> String {
    String::from_utf8_lossy(&compile(source, name.as_bytes()).unwrap_err().0).into_owned()
}

/// Each instruction as its operation and operands.
fn listed(proto: &Proto) -> Vec<String> {
    let list = |instruction: &crate::Instruction| {
        let opcode = instruction.opcode().unwrap();
        match opcode.mode().format {
            Format::Abc => format!("{opcode:?} {} {} {}", instruction.a(), instruction.b(), instruction.c()),
            Format::Abx => format!("{opcode:?} {} {}", instruction.a(), instruction.bx()),
            Format::AsBx => format!("{opcode:?} {} {}", instruction.a(), instruction.sbx()),
        }
    };
    proto.code.iter().map(list).collect()
}

/// A machine with the base, string and math libraries, the last giving `^`.
fn machine() -> Machine {
    let mut machine = Machine::new();
    machine.open_base();
    machine.open_string();
    machine.open_math(|| 0.5);
    machine
}

/// What a source returns, run in the machine given.
fn ran_in(machine: &mut Machine, source: &str) -> Vec<String> {
    let function = machine.load(compiled(source), b"=story", None);
    match machine.call(function, &[]) {
        Ok(values) => shown(machine, &values),
        Err(error) => panic!("{source}: {:?}", shown(machine, &[error.value])),
    }
}

fn ran(source: &str) -> Vec<String> {
    ran_in(&mut machine(), source)
}

#[test]
fn compiles_arithmetic_with_constants_as_operands() {
    let proto = compiled("local a = 1; return a + 2");
    assert_eq!(listed(&proto), ["LoadConstant 0 0", "Add 1 0 251", "Return 1 2 0", "Return 0 1 0"]);
    assert_eq!(proto.registers, 2);
}

/// 5.0 writes a `while` loop's condition after its body, jumping to it first.
#[test]
fn compiles_a_while_loop_with_its_condition_last() {
    let proto = compiled("local i = 0; while i < 3 do i = i + 1 end; return i");
    let expected = [
        "LoadConstant 0 0",
        "Jump 0 1",
        "Add 0 0 252",
        "LessThan 1 0 251",
        "Jump 0 -3",
        "Return 0 2 0",
        "Return 0 1 0",
    ];
    assert_eq!(listed(&proto), expected);
}

/// `NEWTABLE`'s B is the list's size as 5.0's "floating point byte", and C the log of the record's size plus one.
#[test]
fn compiles_a_constructor_with_its_sizes() {
    let proto = compiled("local t = {1, 2, 3, x = 1, y = 2}");
    let expected = [
        "NewTable 0 3 2",
        "LoadConstant 1 0",
        "LoadConstant 2 1",
        "LoadConstant 3 2",
        "SetTable 0 253 250",
        "SetTable 0 254 251",
        "SetList 0 2",
        "Return 0 1 0",
    ];
    assert_eq!(listed(&proto), expected);
}

#[test]
fn compiles_a_chain_of_concatenations_as_one_instruction() {
    let proto = compiled("return a .. b .. c");
    let expected =
        ["GetGlobal 0 0", "GetGlobal 1 1", "GetGlobal 2 2", "Concatenate 0 0 2", "Return 0 2 0", "Return 0 1 0"];
    assert_eq!(listed(&proto), expected);
}

#[test]
fn compiles_a_swap_through_a_spare_register() {
    let proto = compiled("local a, b; a, b = b, a");
    assert_eq!(listed(&proto), ["LoadNil 0 1 0", "Move 2 1 0", "Move 1 0 0", "Move 0 2 0", "Return 0 1 0"]);
}

#[test]
fn compiles_a_recursive_local_function_through_its_upvalue() {
    let proto = compiled("local function f(n) if n < 2 then return n end return f(n - 1) + f(n - 2) end");
    assert_eq!(listed(&proto), ["Closure 0 0", "Move 0 0 0", "Return 0 1 0"]);
    let expected = [
        "LessThan 0 0 250",
        "Jump 0 1",
        "Return 0 2 0",
        "GetUpvalue 1 0 0",
        "Subtract 2 0 251",
        "Call 1 2 2",
        "GetUpvalue 2 0 0",
        "Subtract 3 0 250",
        "Call 2 2 2",
        "Add 1 1 2",
        "Return 1 2 0",
        "Return 0 1 0",
    ];
    assert_eq!(listed(&proto.functions[0]), expected);
    let source = "local function f(n) if n < 2 then return n end return f(n - 1) + f(n - 2) end return f(20)";
    assert_eq!(ran(source), ["6765"]);
}

/// 5.0 finds a number constant by its value, where -0 is 0, so `-0` folded from a `0` already stored is that `0`.
#[test]
fn folds_minus_zero_into_the_zero_constant_before_it() {
    let proto = compiled("return 1 / (-0), -0, 0");
    assert_eq!(
        listed(&proto),
        ["Divide 0 250 251", "LoadConstant 1 1", "LoadConstant 2 1", "Return 0 4 0", "Return 0 1 0"]
    );
    assert_eq!(ran("return 1 / (-0)"), ["inf"]);
    assert_eq!(ran("local zero = 0; return 1 / -zero"), ["-inf"]);
}

/// Claude's call: 5.0.3's code generator, which mended `not` of an `and` or `or` holding a constant. 5.0.2 gives 1
/// here, where `(1 and not 1) and nil` is false and `not` of it true.
#[test]
fn gives_not_of_a_false_and_true_as_5_0_3_does() {
    let mut machine = machine();
    machine.set_global("a", crate::Value::Number(1.0));
    machine.set_global("b", crate::Value::Number(1.0));
    let proto = compiled("x = {not ((a and not b) and nil)}");
    let expected = [
        "NewTable 0 1 0",
        "GetGlobal 1 1",
        "Test 1 1 0",
        "Jump 0 6",
        "GetGlobal 1 2",
        "Test 1 1 1",
        "Jump 0 3",
        "LoadBoolean 1 1 0",
        "Jump 0 2",
        "LoadBoolean 1 0 1",
        "LoadBoolean 1 1 0",
        "SetList 0 0",
        "SetGlobal 0 0",
        "Return 0 1 0",
    ];
    assert_eq!(listed(&proto), expected);
    assert_eq!(ran_in(&mut machine, "x = {not ((a and not b) and nil)} return x[1]"), ["true"]);
}

/// The compiled function written and read back as 5.0 writes and reads chunks. The closures made in a numeric `for`
/// share its one variable in 5.0, so each gives its last value.
#[test]
fn writes_a_compiled_function_as_a_chunk_that_reads_back() {
    let proto = compiled("local t = {} for i = 1, 10 do t[i] = function() return i end end return t[7]()");
    let read = read_chunk(&write_chunk(&proto)).unwrap();
    assert_eq!(listed(&read), listed(&proto));
    let mut machine = machine();
    let function = machine.load(read, b"=story", None);
    let values = machine.call(function, &[]).unwrap();
    assert_eq!(shown(&machine, &values), ["10"]);
}

#[test]
fn skips_a_first_line_starting_with_a_hash() {
    assert_eq!(ran("#!/usr/bin/lua\nreturn 5"), ["5"]);
    assert_eq!(ran("# x = \nreturn 6"), ["6"]);
    assert_eq!(refused(b"#\n\nx =", "=story"), "story:3: unexpected symbol near `<eof>'");
}

/// The text a syntax error is near: a name, a number or a string as written, quotes and all, or the token.
#[test]
fn refuses_syntax_errors_near_what_they_are_near() {
    let cases: [(&[u8], &str); 14] = [
        (b"x = ", "unexpected symbol near `<eof>'"),
        (b"x = }", "unexpected symbol near `}'"),
        (b"return return", "unexpected symbol near `return'"),
        (b"x = 1 2", "unexpected symbol near `2'"),
        (b"x = 1 'two'", "unexpected symbol near `'two''"),
        (b"x = 1 [[two]]", "unexpected symbol near `[[two]]'"),
        (b"for i = 1 do end", "`,' expected near `do'"),
        (b"local function end", "<name> expected near `end'"),
        (b"if x then", "`end' expected near `<eof>'"),
        (b"break", "no loop to break near `<eof>'"),
        (b"a.b:c = 1", "function arguments expected near `='"),
        (b"return 0x10", "<eof> expected near `x10'"),
        (b"return #t", "unexpected symbol near `#'"),
        (b"goto x", "`=' expected near `x'"),
    ];
    for (source, message) in cases {
        assert_eq!(refused(source, "=story"), format!("story:1: {message}"), "{}", String::from_utf8_lossy(source));
    }
    let unclosed = "story:3: `end' expected (to close `function' at line 1) near `<eof>'";
    assert_eq!(refused(b"function f()\n\n", "=story"), unclosed);
    let ambiguous = "story:2: ambiguous syntax (function call x new statement) near `('";
    assert_eq!(refused(b"x = f\n(g)()", "=story"), ambiguous);
}

/// A lexer's error is near the token read so far.
#[test]
fn refuses_malformed_tokens_near_what_was_read() {
    let cases: [(&[u8], &str); 8] = [
        (b"x = 'unfinished", "unfinished string near `<eof>'"),
        (b"x = 'line\nbreak'", "unfinished string near `'line'"),
        (b"x = [[unfinished", "unfinished long string near `<eof>'"),
        (b"--[[ unfinished", "unfinished long comment near `<eof>'"),
        (b"x = '\\300'", "escape sequence too large near `''"),
        (b"x = 3..4", "ambiguous syntax (decimal point x string concatenation) near `3..'"),
        (b"x = 1e", "malformed number near `1e'"),
        (b"x = \x01", "invalid control char near `char(1)'"),
    ];
    for (source, message) in cases {
        assert_eq!(refused(source, "=story"), format!("story:1: {message}"), "{}", String::from_utf8_lossy(source));
    }
}

/// A chunk's name in a message, in 80 bytes (`luaO_chunkid`): a `=` name cut to 79, a `@` name to its last 72 after
/// `...`, others as `[string "..."]`, cut at their first line or to 63 bytes.
#[test]
fn names_the_chunk_in_a_syntax_error_as_5_0_does() {
    let long = "n".repeat(100);
    let cases = [
        ("=name", "name".to_string()),
        ("@file.lua", "file.lua".to_string()),
        ("plain", "[string \"plain\"]".to_string()),
        (&format!("={long}"), "n".repeat(79)),
        (&format!("@{long}"), format!("...{}", "n".repeat(72))),
        (&long, format!("[string \"{}...\"]", "n".repeat(63))),
        ("first line\nsecond", "[string \"first line...\"]".to_string()),
    ];
    for (name, shown) in cases {
        assert_eq!(refused(b"x = ", name), format!("{shown}:1: unexpected symbol near `<eof>'"));
    }
}

/// Expressions and blocks nest at most 200 deep, the chunk's own block one of them, in Rust's 2 MiB of a test
/// thread's stack, unoptimised.
#[test]
fn nests_to_5_0_s_limit_of_syntax_levels() {
    let parentheses = |depth: usize| format!("return {}1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(ran(&parentheses(198)), ["1"]);
    let too_deep = "too many syntax levels near `1'";
    assert!(refused(parentheses(199).as_bytes(), "=story").ends_with(too_deep));
    let blocks = |depth: usize| format!("{}{}", "do ".repeat(depth), "end ".repeat(depth));
    assert!(compile(blocks(199).as_bytes(), b"=story").is_ok());
    assert_eq!(refused(blocks(200).as_bytes(), "=story"), "story:1: too many syntax levels near `end'");
    let tables = format!("return {}{}", "{".repeat(199), "}".repeat(199));
    assert!(compile(tables.as_bytes(), b"=story").is_ok());
    let functions = format!("{}{}", "local function f() ".repeat(199), "end ".repeat(199));
    assert!(compile(functions.as_bytes(), b"=story").is_ok());
}

#[test]
fn refuses_what_passes_5_0_s_limits() {
    let locals =
        |count: usize| format!("local a1{}", (2..=count).map(|place| format!(", a{place}")).collect::<String>());
    assert!(compile(locals(200).as_bytes(), b"=story").is_ok());
    assert_eq!(refused(locals(201).as_bytes(), "=story"), "story:1: too many local variables (limit=200) near `<eof>'");
    let arguments = format!("return f({}1)", (1..=260).map(|place| format!("{place}, ")).collect::<String>());
    assert_eq!(refused(arguments.as_bytes(), "=story"), "story:1: function or expression too complex near `250'");
    let sum = format!("return 1{}", (1..=300).map(|place| format!(" + {place}")).collect::<String>());
    assert_eq!(ran(&sum), ["45151"]);
}

#[test]
fn runs_compiled_code_as_5_0_does() {
    assert_eq!(ran("local t = {1, 2, 3; n = 3} return t.n, t[3]"), ["3", "3"]);
    assert_eq!(ran("return 'a' .. 'b' .. 1 .. 2"), ["\"ab12\""]);
    assert_eq!(ran("return not nil, not 1, -(-2), 2^3^2"), ["true", "false", "2", "512"]);
    assert_eq!(ran("local s = 0 for i = 10, 1, -3 do s = s + i end return s"), ["22"]);
    assert_eq!(ran("local t = {} for k, v in pairs({a = 1}) do t[k] = v end return t.a"), ["1"]);
    assert_eq!(ran("local a = 1 local function f() a = a + 1 return a end f() return f()"), ["3"]);
    assert_eq!(ran("local a, b = 1 return a, b"), ["1", "nil"]);
    assert_eq!(ran("return \"a\\\nb\", [[\na\nb]], [[a[[b]]c]]"), ["\"a\nb\"", "\"a\nb\"", "\"a[[b]]c\""]);
    assert_eq!(ran("return .5, 5., 5e2"), ["0.5", "5", "500"]);
    assert_eq!(ran("x = 1 y = 2 return x + y"), ["3"]);
    // `until`'s condition is outside the loop's block in 5.0, so `x` here is the global.
    assert_eq!(ran("x = 'global' local n = 0 repeat local x = nil n = n + 1 until x return n"), ["1"]);
}

/// `loadstring` from Lua: the chunk's function, or nil and the message.
#[test]
fn loads_a_string_as_a_function_or_gives_the_error() {
    assert_eq!(ran("return loadstring('return 1 + 2')()"), ["3"]);
    let refused = ["nil", "\"[string \"x = \"]:1: unexpected symbol near `<eof>'\""];
    assert_eq!(ran("return loadstring('x = ')"), refused);
    assert_eq!(ran("return loadstring('x = ', nil)"), refused);
    assert_eq!(ran("return loadstring('x = ', '=name')")[1], "\"name:1: unexpected symbol near `<eof>'\"");
    assert_eq!(ran("return loadstring('x = ', 'a\\0b')")[1], "\"[string \"a\"]:1: unexpected symbol near `<eof>'\"");
    assert_eq!(ran("return loadstring('x = ', 12)")[1], "\"[string \"12\"]:1: unexpected symbol near `<eof>'\"");
    assert_eq!(ran("return loadstring(123)")[1], "\"[string \"123\"]:1: unexpected symbol near `123'\"");
    assert_eq!(ran("return type(loadstring('')), loadstring('#!lua')()"), ["\"function\""]);
}

#[test]
fn loads_a_string_through_its_arguments_checks() {
    let mut machine = machine();
    let loadstring = machine.global("loadstring");
    let error = machine.call(loadstring, &[]).unwrap_err();
    assert_eq!(
        shown(&machine, &[error.value]),
        ["\"bad argument #1 to `loadstring' (string expected, got no value)\""]
    );
    let (source, name) = (machine.string("x"), crate::Value::Table(machine.heap.new_table()));
    let error = machine.call(loadstring, &[source, name]).unwrap_err();
    assert_eq!(shown(&machine, &[error.value]), ["\"bad argument #2 to `loadstring' (string expected, got table)\""]);
}

/// A loaded chunk's errors name it as its source was named.
#[test]
fn names_a_loaded_chunk_in_its_errors() {
    assert_eq!(ran("return pcall(loadstring('error(\\'boom\\')'))")[1], "\"[string \"error('boom')\"]:1: boom\"");
    assert_eq!(ran("return pcall(loadstring('error(\\'boom\\')', '=here'))")[1], "\"here:1: boom\"");
    let indexed = "\"there.lua:1: attempt to index local `t' (a nil value)\"";
    assert_eq!(ran("return pcall(loadstring('local t = nil return t.x', '@there.lua'))")[1], indexed);
    let arithmetic = "\"[string \"...\"]:3: attempt to perform arithmetic on a nil value\"";
    assert_eq!(ran("return pcall(loadstring('\\n\\nreturn nil + 1'))")[1], arithmetic);
}

/// A string starting with a compiled chunk's escape is read as one, and refused in `luaU_undump`'s words: its name
/// without `=` or `@`, or "binary string" where the name is the chunk.
#[test]
fn loads_a_compiled_chunk_or_refuses_it_by_name() {
    assert_eq!(ran("return loadstring(string.dump(function(a) return a * 2 end))(21)"), ["42"]);
    assert_eq!(ran("return loadstring(string.dump(function() return 1 end) .. 'trailing')()"), ["1"]);
    let cases = [
        ("'\\27'", "unexpected end of file in binary string"),
        ("'\\27Lua'", "unexpected end of file in binary string"),
        ("'\\27Lux', '=x'", "bad signature in x"),
        ("'\\27Lux', '@x'", "bad signature in x"),
        ("'\\27Lux', 'x'", "bad signature in x"),
        ("'\\27Lux', '\\27y'", "bad signature in binary string"),
        ("'\\27Lua\\64\\1'", "binary string too old: read version 4.0; expected at least 5.0"),
        ("string.sub(string.dump(function() return 1 end), 1, -3)", "unexpected end of file in binary string"),
    ];
    for (arguments, message) in cases {
        assert_eq!(ran(&format!("return loadstring({arguments})")), ["nil".to_string(), format!("\"{message}\"")]);
    }
}

/// A loaded chunk finds its globals in the running thread's table, as `lua_load` gives it, not its caller's.
#[test]
fn loads_a_chunk_with_the_running_thread_s_globals() {
    let source = "x = 1 local h = function() return loadstring('return x')() end \
                  setfenv(h, {loadstring = loadstring, x = 3}) return h()";
    assert_eq!(ran(source), ["1"]);
    assert_eq!(ran("x = 1 setfenv(0, {loadstring = loadstring, x = 2}) return loadstring('return x')()"), ["2"]);
}
