//! Functions as Lua 5.0.0's compiler writes them, each run by the machine, each expectation as 5.0.0 gives it unless
//! it says otherwise. Each test shows the source its function was compiled from.

mod coroutines;
mod errors;
mod instructions;
mod library;
mod maths;
mod tables;
mod threads;

use super::chunks::{LUA_5_0, chunk};
use crate::{Constant, Instruction, Local, Machine, Proto, Value, number_to_string, read_chunk};

/// A function as the compiler writes one, built a part at a time.
struct Build(Proto);

impl Build {
    fn new(registers: usize) -> Self {
        Self(Proto {
            source: None,
            line_defined: 0,
            upvalue_count: 0,
            parameter_count: 0,
            is_vararg: false,
            max_stack: registers,
            registers,
            lines: Vec::new(),
            locals: Vec::new(),
            upvalue_names: Vec::new(),
            constants: Vec::new(),
            functions: Vec::new(),
            code: Vec::new(),
        })
    }

    const fn parameters(mut self, count: usize) -> Self {
        self.0.parameter_count = count;
        self
    }

    const fn vararg(mut self) -> Self {
        self.0.is_vararg = true;
        self
    }

    const fn upvalues(mut self, count: usize) -> Self {
        self.0.upvalue_count = count;
        self
    }

    fn constants(mut self, constants: &[Constant]) -> Self {
        self.0.constants = constants.to_vec();
        self
    }

    fn locals(mut self, locals: &[(&str, usize, usize)]) -> Self {
        let local = |&(name, start, end): &(&str, usize, usize)| Local { name: name.as_bytes().into(), start, end };
        self.0.locals = locals.iter().map(local).collect();
        self
    }

    fn function(mut self, inner: Self) -> Self {
        self.0.functions.push(inner.0.into());
        self
    }

    /// The code, each instruction with the line it was compiled from.
    fn code(mut self, code: &[(i32, Instruction)]) -> Self {
        (self.0.lines, self.0.code) = code.iter().copied().unzip();
        self
    }
}

fn text(text: &str) -> Constant {
    Constant::String(text.as_bytes().into())
}

/// A machine with the base library and the function, written as 5.0 writes it and read back, loaded as `story`.
fn loaded(program: Build) -> (Machine, Value) {
    let mut machine = Machine::new();
    machine.open_base();
    let proto = read_chunk(&chunk(&program.0, LUA_5_0)).unwrap();
    let function = machine.load(proto, b"=story", None);
    (machine, function)
}

/// What a function returns, each value written as `shown` writes it.
fn returned(program: Build) -> Vec<String> {
    let (mut machine, function) = loaded(program);
    let values = machine.call(function, &[]).unwrap();
    shown(&machine, &values)
}

/// Values written plainly, a number as 5.0 writes it and a string in quotes, to tell `1` from `"1"`.
fn shown(machine: &Machine, values: &[Value]) -> Vec<String> {
    let show = |&value: &Value| match value {
        Value::Nil => "nil".into(),
        Value::Boolean(boolean) => boolean.to_string(),
        Value::Number(number) => number_to_string(number),
        Value::String(string) => format!("\"{}\"", String::from_utf8_lossy(machine.heap.bytes(string))),
        other => other.type_name().into(),
    };
    values.iter().map(show).collect()
}

/// Claude's call: the key and value are the arguments in their places, as 5.0.3 fixed them. 5.0.0 to 5.0.2 take them
/// from the last arguments, so there `rawset(t, "a", 1, "b")` sets `t[1]` and `rawget(t, "a", "b")` reads `t.b`.
#[test]
fn rawget_and_rawset_take_their_key_and_value_in_place_as_5_0_3_does() {
    let mut machine = Machine::new();
    machine.open_base();
    let table = Value::Table(machine.heap.new_table());
    let (a, b) = (machine.string("a"), machine.string("b"));
    let (rawset, rawget) = (machine.global("rawset"), machine.global("rawget"));
    machine.call(rawset, &[table, a, Value::Number(1.0), b]).unwrap();
    let in_place = machine.call(rawget, &[table, a, b]).unwrap();
    let at_one = machine.call(rawget, &[table, Value::Number(1.0)]).unwrap();
    assert_eq!(shown(&machine, &[in_place, at_one].concat()), ["1", "nil"]);
}
