//! 5.0's base library (`lbaselib.c`), but for `require`, which the engine gives each script's globals as the
//! reference does, and `loadfile` and `dofile`, which the reference's sandbox leaves out.

use super::auxiliary::{Level, MAX_NATIVE_STACK, c_int};
use crate::call::is_true;
use crate::chunk::{ChunkError, SIGNATURE, read_chunk};
use crate::compile::compile;
use crate::error::LuaError;
use crate::function::{Function, NativeFunction, Outcome};
use crate::machine::Machine;
use crate::number::number_to_string;
use crate::pairs::Pairs;
use crate::value::{FunctionId, TableId, Value};

/// The version `_VERSION` names: 5.0.2, the release the machine's calls follow.
const VERSION: &str = "Lua 5.0.2";

impl Machine {
    /// Gives Lua the base functions as globals, in 5.0's order, and the coroutine library (`luaopen_base`).
    pub fn open_base(&mut self) {
        let globals = Value::Table(self.globals());
        self.set_global("_G", globals);
        let natives: [(&'static str, NativeFunction); 5] = [
            ("error", error),
            ("getmetatable", get_metatable),
            ("setmetatable", set_metatable),
            ("getfenv", get_environment),
            ("setfenv", set_environment),
        ];
        self.set_natives(&natives);
        let next = self.register_native("next", next);
        let next = self.native_function(next, Vec::new());
        self.set_global("next", next);
        self.set_natives(&[("ipairs", ipairs)]);
        let step = self.register_native("pairs step", pairs_step);
        let pairs = self.register_native("pairs", pairs);
        let step = self.native_function(step, Vec::new());
        let pairs = self.native_function(pairs, vec![next, step]);
        self.set_global("pairs", pairs);
        let natives: [(&'static str, NativeFunction); 14] = [
            ("print", print),
            ("tonumber", to_number),
            ("tostring", to_string),
            ("type", type_of),
            ("assert", assert),
            ("unpack", unpack),
            ("rawequal", raw_equal),
            ("rawget", raw_get),
            ("rawset", raw_set),
            ("pcall", protected_call),
            ("xpcall", handled_call),
            ("collectgarbage", collect_garbage),
            ("gcinfo", garbage_info),
            ("loadstring", load_string),
        ];
        self.set_natives(&natives);
        let version = self.string(VERSION);
        self.set_global("_VERSION", version);
        self.open_coroutine();
    }

    /// Gives Lua natives, each as a global of its name.
    fn set_natives(&mut self, natives: &[(&'static str, NativeFunction)]) {
        for &(name, function) in natives {
            let native = self.register_native(name, function);
            let value = self.native_function(native, Vec::new());
            self.set_global(name, value);
        }
    }

    /// The function at the level `getfenv` and `setfenv` name, or itself if given (`getfunc`): None for a native at
    /// that level.
    fn level_function(&mut self, function: FunctionId, arguments: &[Value]) -> Result<Option<FunctionId>, LuaError> {
        if let Some(&Value::Function(given)) = arguments.first() {
            return Ok(Some(given));
        }
        let level = self.optional_integer(function, arguments, 1, 1)?;
        let Ok(level) = usize::try_from(level) else {
            return Err(self.argument_error(function, 1, "level must be non-negative"));
        };
        match self.level(level) {
            None => Err(self.argument_error(function, 1, "invalid level")),
            Some(Level::Lua(index)) => Ok(Some(self.thread().frames[index].closure)),
            Some(Level::Native) => Ok(None),
            Some(Level::TailCall) => {
                Err(self.library_error(format!("no function environment for tail call at level {level}")))
            }
        }
    }

    /// The table a function finds its globals in: a native's are its thread's (`lua_getfenv`).
    fn environment_of(&self, function: Option<FunctionId>) -> TableId {
        match function.map(|function| self.heap.function(function)) {
            Some(Function::Lua(closure)) => closure.environment,
            _ => self.globals(),
        }
    }

    /// The field `__fenv` of an environment, which stands for it and protects it (`aux_getfenv`).
    fn environment_guard(&mut self, environment: TableId) -> Value {
        let name = self.string("__fenv");
        self.heap.table(environment).get(name)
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
    let [next, step] = native.upvalues[..] else {
        return Err(machine.library_error("pairs is a native"));
    };
    let Some(step) = machine.native_of(step) else {
        return Err(machine.library_error("pairs is a native"));
    };
    let walk = Pairs::new(machine.heap.table(table));
    if walk.count() == 0 {
        return Ok(Outcome::Return(vec![next, Value::Table(table), Value::Nil]));
    }
    let mut state = vec![Value::Table(table)];
    state.extend(walk.to_values());
    let step = machine.native_function(step, state);
    Ok(Outcome::Return(vec![step]))
}

/// A step of a walk `pairs` began: its state kept in its own values, as the reference keeps it in its upvalues.
fn pairs_step(machine: &mut Machine, function: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("a walk is a native"));
    };
    let Some((&Value::Table(table), Some(mut walk))) =
        native.upvalues.split_first().map(|(table, state)| (table, Pairs::from_values(state)))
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
    Ok(Outcome::CallProtected { function: called, arguments: arguments[1..].to_vec(), handler: None })
}

/// `xpcall(f, handler)` (`luaB_xpcall`): `f` called with no arguments, protected; an error is what the handler,
/// called where it was raised, returns for it.
fn handled_call(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let handler = machine.check_any(function, &arguments, 2)?;
    Ok(Outcome::CallProtected { function: arguments[0], arguments: Vec::new(), handler: Some(handler) })
}

/// `assert(v, message)` (`luaB_assert`): `v` alone if true, else an error of the message, "assertion failed!" by
/// default.
fn assert(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let value = machine.check_any(function, &arguments, 1)?;
    if is_true(value) {
        return Ok(Outcome::Return(vec![value]));
    }
    let message = machine.optional_string(function, &arguments, 2, b"assertion failed!")?;
    // `luaL_error` writes it with `%s`, as far as its first NUL.
    Err(machine.library_error(until_nul(&message)))
}

/// `tonumber(v, base)` (`luaB_tonumber`): in base 10 a number or a string read as one; in another, from 2 to 36, a
/// string read as a whole number. Else nil.
fn to_number(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let base = machine.optional_integer(function, &arguments, 2, 10)?;
    if base == 10 {
        let value = machine.check_any(function, &arguments, 1)?;
        return Ok(Outcome::Return(vec![machine.to_number(value).map_or(Value::Nil, Value::Number)]));
    }
    let text = machine.check_string(function, &arguments, 1)?;
    let Some(base) = u32::try_from(base).ok().filter(|base| (2..=36).contains(base)) else {
        return Err(machine.argument_error(function, 2, "base out of range"));
    };
    let read = read_unsigned(until_nul(machine.heap.bytes(text)), base);
    Ok(Outcome::Return(vec![read.map_or(Value::Nil, |number| Value::Number(f64::from(number)))]))
}

/// A string read as `tonumber` reads it in a base but 10, by 32-bit Windows' `strtoul`: spaces, a sign, `0x` in
/// base 16, digits, then spaces alone. Too large a number is 4294967295, and a minus sign wraps it round, so
/// `-4294967296` is 1, as Microsoft's `strtoul` has it.
fn read_unsigned(text: &[u8], base: u32) -> Option<u32> {
    let is_space = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
    let mut at = text.iter().take_while(|byte| is_space(byte)).count();
    let negative = text.get(at) == Some(&b'-');
    if matches!(text.get(at), Some(b'-' | b'+')) {
        at += 1;
    }
    if base == 16 && text.get(at) == Some(&b'0') && matches!(text.get(at + 1), Some(b'x' | b'X')) {
        at += 2;
    }
    let (start, mut number, mut overflow) = (at, 0_u32, false);
    while let Some(digit) = text.get(at).and_then(|&byte| char::from(byte).to_digit(base)) {
        match number.checked_mul(base).and_then(|number| number.checked_add(digit)) {
            Some(more) => number = more,
            None => overflow = true,
        }
        at += 1;
    }
    if at == start || !text[at..].iter().all(is_space) {
        return None;
    }
    let number = if overflow { u32::MAX } else { number };
    Some(if negative { number.wrapping_neg() } else { number })
}

/// `tostring(v)` (`luaB_tostring`): what its metatable's `__tostring` returns for it, else it written out; a table,
/// function or thread by its type and its place in the heap, as eight hexadecimal digits, as 32-bit Windows writes a
/// pointer.
fn to_string(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let value = machine.check_any(function, &arguments, 1)?;
    let metamethod = machine.meta_field(value, "__tostring");
    if !metamethod.is_nil() {
        let results = machine.call(metamethod, &[value])?;
        return Ok(Outcome::Return(vec![results.first().copied().unwrap_or(Value::Nil)]));
    }
    let text = match value {
        Value::Nil => "nil".to_owned(),
        Value::Boolean(boolean) => boolean.to_string(),
        Value::Number(number) => number_to_string(number),
        Value::String(_) => return Ok(Outcome::Return(vec![value])),
        Value::Table(table) => format!("table: {:08X}", table.0),
        Value::Function(function) => format!("function: {:08X}", function.0),
        Value::Userdata(userdata) => format!("userdata: {:08X}", userdata.0),
        Value::Thread(thread) => format!("thread: {:08X}", thread.0),
    };
    Ok(Outcome::Return(vec![machine.string(text)]))
}

/// `print(...)` (`luaB_print`): each value through the global `tostring`, tab between, a newline after, written to
/// the machine's output as it goes, each as far as its first NUL, as `fputs` writes it.
fn print(machine: &mut Machine, _: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let (globals, name) = (Value::Table(machine.globals()), machine.string("tostring"));
    let to_string = machine.get_through(globals, name)?;
    for (index, &value) in arguments.iter().enumerate() {
        let written = machine.call(to_string, &[value])?.first().copied().unwrap_or(Value::Nil);
        let Some(Value::String(text)) = machine.coerce_to_string(written) else {
            return Err(machine.library_error("`tostring' must return a string to `print'"));
        };
        if index > 0 {
            machine.output.push(b'\t');
        }
        let bytes = until_nul(machine.heap.bytes(text)).to_vec();
        machine.output.extend(bytes);
    }
    machine.output.push(b'\n');
    Ok(Outcome::Return(Vec::new()))
}

/// Bytes as far as the first NUL, as C reads a string.
fn until_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&byte| byte == 0).next().unwrap_or_default()
}

/// `ipairs(t)` (`luaB_ipairs`): the global `ipairs`, read raw, the table and 0, to step a `for` with; given an index
/// too, the next one and its value, or nothing at the first nil.
fn ipairs(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let index = arguments.get(1).and_then(|&index| machine.to_number(index)).unwrap_or(0.0);
    let table = machine.check_table(function, &arguments, 1)?;
    if index == 0.0 && arguments.len() < 2 {
        let name = machine.string("ipairs");
        let generator = machine.heap.table(machine.globals()).get(name);
        return Ok(Outcome::Return(vec![generator, Value::Table(table), Value::Number(0.0)]));
    }
    let next = index + 1.0;
    let value = machine.heap.table(table).get(Value::Number(f64::from(c_int(next))));
    Ok(Outcome::Return(if value.is_nil() { Vec::new() } else { vec![Value::Number(next), value] }))
}

/// `unpack(t)` (`luaB_unpack`): the values of a list from 1 to its length, as `table.getn` takes it.
fn unpack(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 1)?;
    let length = machine.list_length(table);
    if arguments.len() + usize::try_from(length).unwrap_or(0) > MAX_NATIVE_STACK {
        return Err(machine.library_error("stack overflow (table too big to unpack)"));
    }
    let list = machine.heap.table(table);
    Ok(Outcome::Return((1..=length).map(|index| list.get(Value::Number(f64::from(index)))).collect()))
}

/// `getfenv(f)` (`luaB_getfenv`): the table a function, or the call at a level, finds globals in; its field
/// `__fenv` in its place if it has one.
fn get_environment(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let target = machine.level_function(function, &arguments)?;
    let environment = machine.environment_of(target);
    let guard = machine.environment_guard(environment);
    Ok(Outcome::Return(vec![if guard.is_nil() { Value::Table(environment) } else { guard }]))
}

/// `setfenv(f, t)` (`luaB_setfenv`): gives a function, or the call at a level, a table to find globals in; level 0
/// gives it to the running thread. Refused where the table it had has `__fenv`, and for a native.
fn set_environment(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let table = machine.check_table(function, &arguments, 2)?;
    let target = machine.level_function(function, &arguments)?;
    let environment = machine.environment_of(target);
    if !machine.environment_guard(environment).is_nil() {
        return Err(machine.library_error("`setfenv' cannot change a protected environment"));
    }
    if arguments.first().and_then(|&level| machine.to_number(level)) == Some(0.0) {
        machine.thread_mut().globals = table;
        return Ok(Outcome::Return(Vec::new()));
    }
    match target.map(|target| machine.heap.function_mut(target)) {
        Some(Function::Lua(closure)) => closure.environment = table,
        _ => return Err(machine.library_error("`setfenv' cannot change environment of given function")),
    }
    Ok(Outcome::Return(Vec::new()))
}

/// `gcinfo()` (`luaB_gcinfo`): the kilobytes in use and the kilobytes in use that set off the next collection, as
/// C's `int` holds them (`lua_getgccount`, `lua_getgcthreshold`).
fn garbage_info(machine: &mut Machine, _: FunctionId, _: Vec<Value>) -> Result<Outcome, LuaError> {
    let kilobytes = |bytes: u64| Value::Number(f64::from((bytes >> 10) as u32 as i32));
    Ok(Outcome::Return(vec![kilobytes(machine.heap.in_use), kilobytes(machine.heap.threshold)]))
}

/// `collectgarbage(limit)` (`luaB_collectgarbage`, `lua_setgcthreshold`): the next collection is set off at `limit`
/// kilobytes in use, 0 by default, so at once where that is no more than is in use: as this native returns, when no
/// other is under way. A negative limit sets none off.
fn collect_garbage(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let limit = machine.optional_integer(function, &arguments, 1, 0)?;
    machine.heap.threshold = u64::try_from(limit).map_or(u64::MAX, |limit| limit << 10);
    Ok(Outcome::Return(Vec::new()))
}

/// `loadstring(s, name)` (`luaB_loadstring`, `lua_load`): the function of the chunk `s`, compiled, or read where it
/// starts with a compiled chunk's escape, finding its globals in the running thread's; nil and 5.0's message where it
/// is refused. The name defaults to `s`, and is cut at its first NUL, as 5.0 reads it as a C string.
fn load_string(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let source = machine.check_string(function, &arguments, 1)?;
    let source = machine.heap.bytes(source).to_vec();
    let mut name = machine.optional_string(function, &arguments, 2, &source)?;
    if let Some(end) = name.iter().position(|&byte| byte == 0) {
        name.truncate(end);
    }
    let loaded = if source.first() == SIGNATURE.first() {
        read_chunk(&source).map_err(|error| refused_chunk(error, &name))
    } else {
        compile(&source, &name).map_err(|error| error.0)
    };
    match loaded {
        Ok(proto) => Ok(Outcome::Return(vec![machine.load(proto, &name, None)])),
        Err(message) => Ok(Outcome::Return(vec![Value::Nil, machine.string(message)])),
    }
}

/// 5.0's message for a compiled chunk refused, naming it as `luaU_undump` does: without a leading `@` or `=`, and
/// "binary string" for a name that is the chunk itself.
fn refused_chunk(error: ChunkError, name: &[u8]) -> Vec<u8> {
    let name = match name.first() {
        Some(b'@' | b'=') => &name[1..],
        first if first == SIGNATURE.first() => b"binary string",
        _ => name,
    };
    // The name has no NUL, and no message has one of its own, so a NUL marks where the name goes.
    let message = error.describe("\0");
    let at = message.find('\0').expect("every message names the chunk");
    [&message.as_bytes()[..at], name, &message.as_bytes()[at + 1..]].concat()
}
