//! What the libraries share, from 5.0's auxiliary library (`lauxlib.c`): argument checks, errors raised where the
//! caller stands, the levels of calls (`lua_getstack`), and the length of a list (`luaL_getn`, `luaL_setn`).

use crate::call::is_true;
use crate::error::{LuaError, position, register_name};
use crate::machine::Machine;
use crate::meta::Reach;
use crate::opcodes::Opcode;
use crate::operations::Compared;
use crate::table::TableError;
use crate::value::{FunctionId, StringId, TableId, Value};

/// The most values a native may hold in its part of the stack (`LUA_MAXCSTACK`).
pub(crate) const MAX_NATIVE_STACK: usize = 2048;

/// A number cut to a whole one as 32-bit Windows casts it to `int`: toward zero, and `-2147483648` where it does not
/// fit, NaN included, as the processor's conversion gives.
pub(crate) fn c_int(number: f64) -> i32 {
    let whole = number.trunc();
    if (-2_147_483_648.0..=2_147_483_647.0).contains(&whole) { whole as i32 } else { i32::MIN }
}

/// A call at a level below the running native, as 5.0 counts them (`lua_getstack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    /// A frame of a chunk's function, by its place in the thread.
    Lua(usize),
    /// A native, which has no line and no environment of its own.
    Native,
    /// A call lost to `return f(...)`.
    TailCall,
}

impl Machine {
    /// The call `level` calls below the running native: 0 the native itself. Natives are calls of their own; the
    /// host and a thread's resumer are none. None past the last. Counted down rather than listed, as a frame may
    /// stand for millions of tail calls.
    pub(crate) fn level(&self, level: usize) -> Option<Level> {
        let frames = &self.thread().frames;
        let mut left = level;
        let mut passes = |calls: usize| match left.checked_sub(calls) {
            Some(rest) => {
                left = rest;
                true
            }
            None => false,
        };
        if !passes(1) {
            return Some(Level::Native);
        }
        if !self.native_from_lua && !frames.is_empty() && !passes(1) {
            return Some(Level::Native);
        }
        for (index, frame) in frames.iter().enumerate().rev() {
            if !passes(1) {
                return Some(Level::Lua(index));
            }
            if !passes(frame.tail_calls) {
                return Some(Level::TailCall);
            }
            if frame.called_by_native && index > 0 && !passes(1) {
                return Some(Level::Native);
            }
        }
        None
    }

    /// An error raised by a native, after where the function that called it stands (`luaL_error`).
    pub fn library_error(&mut self, message: impl AsRef<[u8]>) -> LuaError {
        let at = self.where_at(1);
        LuaError { value: self.string([&at, message.as_ref()].concat()) }
    }

    /// Where the function `level` calls below the running native stands, if its line is known (`luaL_where`).
    pub(crate) fn where_at(&self, level: usize) -> Vec<u8> {
        let Some(Level::Lua(index)) = self.level(level) else {
            return Vec::new();
        };
        let frame = &self.thread().frames[index];
        let line = frame.code.proto.lines.get(frame.pc - 1).copied().unwrap_or(0);
        if line > 0 { position(&frame.code.proto, frame.pc - 1) } else { Vec::new() }
    }

    /// The name a native was called by, and what kind of name it is (`getfuncname`), else a global holding it.
    fn called_name(&self, function: FunctionId) -> (&'static str, Vec<u8>) {
        let frames = &self.thread().frames;
        if let Some(frame) = frames.get(self.run_floor()..).and_then(<[_]>::last).filter(|_| self.native_from_lua) {
            let instruction = frame.code.proto.code[frame.pc - 1];
            if matches!(instruction.opcode(), Some(Opcode::Call | Opcode::TailCall))
                && let Some(named) = register_name(&frame.code.proto, frame.pc - 1, instruction.a())
            {
                return named;
            }
        }
        let globals = self.heap.table(self.globals());
        let mut key = Value::Nil;
        let mut found = None;
        while let Ok(Some((next_key, value))) = globals.next(key) {
            if let (Value::String(name), Value::Function(held)) = (next_key, value)
                && held == function
            {
                found = Some(self.heap.bytes(name).to_vec());
            }
            key = next_key;
        }
        found.map_or(("", b"?".to_vec()), |name| ("global", name))
    }

    /// An error in an argument of a native (`luaL_argerror`): its number, not counting the object of a method.
    pub fn argument_error(&mut self, function: FunctionId, number: usize, message: &str) -> LuaError {
        let (kind, name) = self.called_name(function);
        let name = String::from_utf8_lossy(&name).into_owned();
        if kind == "method" {
            if number == 1 {
                return self.library_error(format!("calling `{name}' on bad self ({message})"));
            }
            return self.library_error(format!("bad argument #{} to `{name}' ({message})", number - 1));
        }
        self.library_error(format!("bad argument #{number} to `{name}' ({message})"))
    }

    /// An argument of the wrong type (`luaL_typerror`).
    pub fn type_argument_error(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
        expected: &str,
    ) -> LuaError {
        let got = arguments.get(number - 1).map_or("no value", |value| value.type_name());
        self.argument_error(function, number, &format!("{expected} expected, got {got}"))
    }

    /// A table argument (`luaL_checktype`).
    pub fn check_table(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
    ) -> Result<TableId, LuaError> {
        match arguments.get(number - 1) {
            Some(&Value::Table(table)) => Ok(table),
            _ => Err(self.type_argument_error(function, arguments, number, "table")),
        }
    }

    /// Any argument at all, nil included (`luaL_checkany`).
    pub fn check_any(&mut self, function: FunctionId, arguments: &[Value], number: usize) -> Result<Value, LuaError> {
        match arguments.get(number - 1) {
            Some(&value) => Ok(value),
            None => Err(self.argument_error(function, number, "value expected")),
        }
    }

    /// A number argument, or a string read as one (`luaL_checknumber`).
    pub fn check_number(&mut self, function: FunctionId, arguments: &[Value], number: usize) -> Result<f64, LuaError> {
        match arguments.get(number - 1).and_then(|&value| self.to_number(value)) {
            Some(found) => Ok(found),
            None => Err(self.type_argument_error(function, arguments, number, "number")),
        }
    }

    /// A number argument, or `default` where it is nil or missing (`luaL_optnumber`).
    pub fn optional_number(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
        default: f64,
    ) -> Result<f64, LuaError> {
        match arguments.get(number - 1) {
            None | Some(Value::Nil) => Ok(default),
            Some(_) => self.check_number(function, arguments, number),
        }
    }

    /// A whole number argument, cut as C casts it to `int` (`luaL_optint`).
    pub fn optional_integer(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
        default: i32,
    ) -> Result<i32, LuaError> {
        Ok(c_int(self.optional_number(function, arguments, number, f64::from(default))?))
    }

    /// A whole number argument, cut as C casts it to `int` (`luaL_checkint`).
    pub fn check_integer(&mut self, function: FunctionId, arguments: &[Value], number: usize) -> Result<i32, LuaError> {
        Ok(c_int(self.check_number(function, arguments, number)?))
    }

    /// A function argument (`luaL_checktype`).
    pub fn check_function(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
    ) -> Result<Value, LuaError> {
        match arguments.get(number - 1) {
            Some(&value @ Value::Function(_)) => Ok(value),
            _ => Err(self.type_argument_error(function, arguments, number, "function")),
        }
    }

    /// A string argument, or a number written as one (`luaL_checklstring`).
    pub fn check_string(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
    ) -> Result<StringId, LuaError> {
        match arguments.get(number - 1).and_then(|&value| self.coerce_to_string(value)) {
            Some(Value::String(string)) => Ok(string),
            _ => Err(self.type_argument_error(function, arguments, number, "string")),
        }
    }

    /// A string argument, or `default` where it is nil or missing (`luaL_optlstring`).
    pub fn optional_string(
        &mut self,
        function: FunctionId,
        arguments: &[Value],
        number: usize,
        default: &[u8],
    ) -> Result<Vec<u8>, LuaError> {
        match arguments.get(number - 1) {
            None | Some(Value::Nil) => Ok(default.to_vec()),
            Some(_) => {
                let string = self.check_string(function, arguments, number)?;
                Ok(self.heap.bytes(string).to_vec())
            }
        }
    }

    /// A table's metatable's field, without metatables (`luaL_getmetafield`).
    pub(crate) fn meta_field(&mut self, value: Value, field: &str) -> Value {
        let name = self.string(field);
        self.metatable_of(value).map_or(Value::Nil, |metatable| self.heap.table(metatable).get(name))
    }

    /// `object[key]` through metatables, a function of `__index` called at once (`lua_gettable`).
    pub(crate) fn get_through(&mut self, object: Value, key: Value) -> Result<Value, LuaError> {
        match self.index(object, key, None)? {
            Reach::Value(value) => Ok(value),
            Reach::Call(function, [object, key, _]) => {
                Ok(self.call(function, &[object, key])?.first().copied().unwrap_or(Value::Nil))
            }
        }
    }

    /// Whether `left < right`, as 5.0's interface compares (`lua_lessthan`): `__lt` called at once.
    pub(crate) fn less_than(&mut self, left: Value, right: Value) -> Result<bool, LuaError> {
        match self.less(left, right, false)? {
            Compared::Answer(answer) => Ok(answer),
            Compared::Ask { metamethod, left, right, negate } => {
                let answer = self.call(metamethod, &[left, right])?.first().copied().unwrap_or(Value::Nil);
                Ok(is_true(answer) != negate)
            }
        }
    }

    pub(crate) fn table_error(&mut self, error: TableError) -> LuaError {
        self.runtime_error(&error.to_string())
    }

    /// A list's length as 5.0 takes it (`luaL_getn`): its field `n` if a number not below 0, else the length
    /// `table.setn` gave it, else its values counted from 1 to the first nil.
    pub fn list_length(&mut self, table: TableId) -> i32 {
        let n = self.string("n");
        let field = self.heap.table(table).get(n);
        if let Some(length) = self.whole_length(field) {
            return length;
        }
        if let Some(length) = self.whole_length(self.heap.table(self.sizes).get(Value::Table(table))) {
            return length;
        }
        let list = self.heap.table(table);
        (1..).find(|&index| list.get(Value::Number(f64::from(index))).is_nil()).map_or(0, |end| end - 1)
    }

    /// Sets a list's length as 5.0 does (`luaL_setn`): in its field `n` if it has a number there, else apart.
    pub fn set_list_length(&mut self, table: TableId, length: i32) -> Result<(), LuaError> {
        let n = self.string("n");
        let field = self.heap.table(table).get(n);
        let length = Value::Number(f64::from(length));
        if self.whole_length(field).is_some() {
            return self.set_raw(table, n, length);
        }
        let sizes = self.sizes;
        self.set_raw(sizes, Value::Table(table), length)
    }

    /// A value as a list's length, as `checkint` reads it: a number or a string read as one, cut to a whole one,
    /// and not below 0.
    fn whole_length(&self, value: Value) -> Option<i32> {
        Some(c_int(self.to_number(value)?)).filter(|&length| length >= 0)
    }
}
