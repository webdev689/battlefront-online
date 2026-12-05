//! The base functions the machine's own instructions call on, and those that reach its tables and errors (`lbaselib.c`),
//! with the argument checks of 5.0's auxiliary library (`lauxlib.c`).

use crate::error::{LuaError, position, register_name};
use crate::function::{Function, Outcome};
use crate::machine::Machine;
use crate::opcodes::Opcode;
use crate::pairs::Pairs;
use crate::table::TableError;
use crate::value::{FunctionId, TableId, Value};

impl Machine {
    /// Gives Lua the base functions ported so far, as globals.
    pub fn open_base(&mut self) {
        let next = self.register_native("next", next);
        let next = self.native_function(next, Vec::new());
        self.set_global("next", next);
        let step = self.register_native("pairs step", pairs_step);
        let pairs = self.register_native("pairs", pairs);
        let pairs = self.native_function(pairs, vec![next, Value::Number(step.0 as f64)]);
        self.set_global("pairs", pairs);
        let natives: [(&'static str, crate::function::NativeFunction); 8] = [
            ("setmetatable", set_metatable),
            ("getmetatable", get_metatable),
            ("rawget", raw_get),
            ("rawset", raw_set),
            ("rawequal", raw_equal),
            ("type", type_of),
            ("error", error),
            ("pcall", protected_call),
        ];
        for (name, function) in natives {
            let native = self.register_native(name, function);
            let value = self.native_function(native, Vec::new());
            self.set_global(name, value);
        }
    }

    /// An error raised by a native, after where the function that called it stands (`luaL_error`).
    pub fn library_error(&mut self, message: &str) -> LuaError {
        let at = self.where_at(1);
        LuaError { value: self.string([at, message.as_bytes().to_vec()].concat()) }
    }

    /// Where the function `level` calls below the running native stands, if its line is known (`luaL_where`).
    /// Levels are counted as 5.0 counts them (`lua_getstack`): natives are calls of their own, and calls lost to
    /// `return f(...)` count, with no line.
    fn where_at(&self, level: usize) -> Vec<u8> {
        let frames = &self.thread().frames;
        // The calls from the running native down: none for a native, else a frame's place.
        let mut calls = vec![None];
        if !self.native_from_lua {
            calls.push(None);
        }
        for (index, frame) in frames.iter().enumerate().rev() {
            calls.push(Some(index));
            if frame.called_by_native {
                calls.push(None);
            }
        }
        let mut left = level as isize;
        let mut at = 0;
        while left > 0 && at < calls.len() {
            left -= 1;
            if let Some(index) = calls[at] {
                left -= frames[index].tail_calls as isize;
            }
            at += 1;
        }
        match calls.get(at) {
            Some(&Some(index)) if left == 0 => {
                let frame = &frames[index];
                let line = frame.code.proto.lines.get(frame.pc - 1).copied().unwrap_or(0);
                if line > 0 { position(&frame.code.proto, frame.pc - 1) } else { Vec::new() }
            }
            _ => Vec::new(),
        }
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
        let globals = self.heap.table(self.globals);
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
                return self.library_error(&format!("calling `{name}' on bad self ({message})"));
            }
            return self.library_error(&format!("bad argument #{} to `{name}' ({message})", number - 1));
        }
        self.library_error(&format!("bad argument #{number} to `{name}' ({message})"))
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

    /// A table's metatable's field, without metatables (`luaL_getmetafield`).
    fn meta_field(&mut self, value: Value, field: &str) -> Value {
        let name = self.string(field);
        self.metatable_of(value).map_or(Value::Nil, |metatable| self.heap.table(metatable).get(name))
    }

    fn table_error(&mut self, error: TableError) -> LuaError {
        self.runtime_error(&error.to_string())
    }
}

/// `next(t, k)`: the key after `k` in the table's order, and its value; nil after the last (`luaB_next`).
fn next(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let key = arguments.get(1).copied().unwrap_or(Value::Nil);
    match machine.heap.table(table).next(key) {
        Ok(Some((key, value))) => Ok(Outcome::Return(vec![key, value])),
        Ok(None) => Ok(Outcome::Return(vec![Value::Nil])),
        Err(error) => Err(machine.table_error(error)),
    }
}

/// `pairs(t)` as the reference has it (`pairsLua50`): `next` for a table of length 0, else a walk from 1 to its
/// length first. A table is required, in 5.0's words, where the reference first takes its length.
fn pairs(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("pairs is a native"));
    };
    let [next, Value::Number(step)] = native.upvalues[..] else {
        return Err(machine.library_error("pairs is a native"));
    };
    let walk = Pairs::new(machine.heap.table(table));
    if walk.count() == 0 {
        return Ok(Outcome::Return(vec![next, Value::Table(table), Value::Nil]));
    }
    let mut state = vec![Value::Table(table)];
    state.extend(walk.to_values());
    let step = machine.native_function(crate::function::NativeId(step as usize), state);
    Ok(Outcome::Return(vec![step]))
}

/// A step of a walk `pairs` began: its state kept in its own values, as the reference keeps it in its upvalues.
fn pairs_step(machine: &mut Machine, function: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("a walk is a native"));
    };
    let (Some(&Value::Table(table)), Some(mut walk)) =
        (native.upvalues.first(), Pairs::from_values(&native.upvalues[1..]))
    else {
        return Err(machine.library_error("a walk is a native"));
    };
    let stepped = walk.step(machine.heap.table(table));
    if let Function::Native(native) = machine.heap.function_mut(function) {
        native.upvalues.truncate(1);
        native.upvalues.extend(walk.to_values());
    }
    match stepped {
        Ok(Some((key, value))) => Ok(Outcome::Return(vec![key, value])),
        Ok(None) => Ok(Outcome::Return(vec![Value::Nil])),
        Err(error) => Err(machine.table_error(error)),
    }
}

/// `setmetatable(t, mt)` (`luaB_setmetatable`): refused when the metatable it has carries `__metatable`.
fn set_metatable(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let metatable = arguments.get(1).copied().unwrap_or(Value::Nil);
    let table = machine.check_table(function, &arguments, 1)?;
    let metatable = match metatable {
        Value::Nil => None,
        Value::Table(metatable) => Some(metatable),
        _ => return Err(machine.argument_error(function, 2, "nil or table expected")),
    };
    if !machine.meta_field(Value::Table(table), "__metatable").is_nil() {
        return Err(machine.library_error("cannot change a protected metatable"));
    }
    machine.heap.table_mut(table).set_metatable(metatable);
    Ok(Outcome::Return(vec![Value::Table(table)]))
}

/// `getmetatable(v)` (`luaB_getmetatable`): its `__metatable` field in place of the metatable, if it has one.
fn get_metatable(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let value = machine.check_any(function, &arguments, 1)?;
    let Some(metatable) = machine.metatable_of(value) else {
        return Ok(Outcome::Return(vec![Value::Nil]));
    };
    let field = machine.meta_field(value, "__metatable");
    Ok(Outcome::Return(vec![if field.is_nil() { Value::Table(metatable) } else { field }]))
}

fn raw_get(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let key = machine.check_any(function, &arguments, 2)?;
    Ok(Outcome::Return(vec![machine.heap.table(table).get(key)]))
}

fn raw_set(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let key = machine.check_any(function, &arguments, 2)?;
    let value = machine.check_any(function, &arguments, 3)?;
    machine.set_raw(table, key, value)?;
    Ok(Outcome::Return(vec![Value::Table(table)]))
}

fn raw_equal(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let left = machine.check_any(function, &arguments, 1)?;
    let right = machine.check_any(function, &arguments, 2)?;
    Ok(Outcome::Return(vec![Value::Boolean(left == right)]))
}

fn type_of(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let value = machine.check_any(function, &arguments, 1)?;
    Ok(Outcome::Return(vec![machine.string(value.type_name())]))
}

/// `error(message, level)` (`luaB_error`): a string or number message gets where the function `level` calls out
/// stands, 1 by default; any other value is raised as it is.
fn error(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let level = match arguments.get(1) {
        None | Some(Value::Nil) => 1,
        Some(&value) => match machine.to_number(value) {
            Some(level) => level as i64,
            None => return Err(machine.type_argument_error(function, &arguments, 2, "number")),
        },
    };
    let message = machine.check_any(function, &arguments, 1)?;
    let text = match machine.coerce_to_string(message) {
        Some(Value::String(text)) if level != 0 => text,
        _ => return Err(LuaError { value: message }),
    };
    let at = usize::try_from(level).map(|level| machine.where_at(level)).unwrap_or_default();
    let bytes = [at, machine.heap.bytes(text).to_vec()].concat();
    Err(LuaError { value: machine.string(bytes) })
}

/// `pcall(f, ...)` (`luaB_pcall`): `true` and f's results, or `false` and the error.
fn protected_call(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let called = machine.check_any(function, &arguments, 1)?;
    Ok(Outcome::CallProtected(called, arguments[1..].to_vec()))
}
