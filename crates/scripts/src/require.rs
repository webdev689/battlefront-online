//! `require` (`lua.js`'s `requireFunction`): each script's own, loading the game's scripts by name into its globals,
//! each once.

use lua::{Function, FunctionId, LuaError, Machine, NativeId, Outcome, TableId, Value};

use crate::machine::{Bridge, load_chunk};

const NAME: &str = "require";

/// Gives the machine the native every script's `require` runs.
pub(crate) fn open_require(machine: &mut Machine) -> NativeId {
    machine.register_native(NAME, require)
}

/// A script's `require`, holding its globals and the scripts it has loaded.
pub(crate) fn require_function(machine: &mut Machine, native: NativeId, globals: TableId, loaded: TableId) -> Value {
    machine.native_function(native, vec![Value::Table(globals), Value::Table(loaded)])
}

/// The key a script is loaded by: its name without a last `.lua` in any case, `.` and `\` as `/`, in capitals.
pub fn script_key(name: &[u8]) -> Vec<u8> {
    let cut = name.len().checked_sub(4).filter(|&at| name[at..].eq_ignore_ascii_case(b".lua")).unwrap_or(name.len());
    let slashed: Vec<u8> =
        name[..cut].iter().map(|&byte| if byte == b'.' || byte == b'\\' { b'/' } else { byte }).collect();
    upper(&slashed)
}

/// Text in capitals as JavaScript writes them, where it is UTF-8; bytes that are not are left as they are, past ASCII.
pub(crate) fn upper(text: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(text) {
        Ok(text) => text.to_uppercase().into_bytes(),
        Err(_) => text.to_ascii_uppercase(),
    }
}

/// `require(name)`: what the script of that name gave, loaded and run in the caller's globals the first time; true
/// for a script that gave nothing. A script is marked loaded before it runs, so one that requires itself, or failed,
/// gives true.
fn require(machine: &mut Machine, function: FunctionId, arguments: Vec<Value>) -> Result<Outcome, LuaError> {
    let Function::Native(native) = machine.heap.function(function) else {
        return Err(machine.library_error("require is not a native"));
    };
    let [Value::Table(globals), Value::Table(loaded)] = native.upvalues[..] else {
        return Err(machine.library_error("require lost its globals"));
    };
    let name = match arguments.first() {
        Some(Value::String(text)) => machine.heap.bytes(*text).to_vec(),
        Some(Value::Number(number)) => lua::number_to_string(*number).into_bytes(),
        _ => Vec::new(),
    };
    let key = script_key(&name);
    let key_value = machine.string(&key);
    let held = machine.heap.table(loaded).get(key_value);
    if !held.is_nil() {
        return Ok(Outcome::Return(vec![held]));
    }
    let source = machine.host::<Bridge>().and_then(|bridge| (bridge.source.borrow_mut())(&key));
    let Some(source) = source else {
        let message = [b"module '", name.as_slice(), b"' not found"].concat();
        return Err(machine.library_error(message));
    };
    let _ = machine.heap.set(loaded, key_value, Value::Boolean(true));
    let chunk = match load_chunk(machine, &source, &name, Some(globals)) {
        Ok(chunk) => chunk,
        Err(message) => return Err(machine.library_error(message)),
    };
    let given = machine.call(chunk, &[])?.first().copied().unwrap_or(Value::Nil);
    let given = if given.is_nil() { Value::Boolean(true) } else { given };
    let _ = machine.heap.set(loaded, key_value, given);
    Ok(Outcome::Return(vec![given]))
}
