use crate::check::symbolic_execution;
use crate::chunk::{Constant, Proto};
use crate::heap::Heap;
use crate::opcodes::{CONSTANT_BASE, Opcode};
use crate::value::Value;

/// An error raised in Lua, carrying the value it was raised with: most often a message, which 5.0 begins with the
/// chunk and line where it arose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LuaError {
    pub value: Value,
    /// Raised for want of memory (5.0's `LUA_ERRMEM`), which `xpcall` gives without calling its handler.
    pub(crate) out_of_memory: bool,
}

impl LuaError {
    /// An error raised with a value, as `error` raises it.
    #[must_use]
    pub const fn new(value: Value) -> Self {
        Self { value, out_of_memory: false }
    }

    /// Whether the error was raised for want of memory, past the machine's limit.
    #[must_use]
    pub const fn is_out_of_memory(&self) -> bool {
        self.out_of_memory
    }

    /// The error as text: its message, or what its value is.
    #[must_use]
    pub fn message(&self, heap: &Heap) -> String {
        match self.value {
            Value::String(string) => String::from_utf8_lossy(heap.bytes(string)).into_owned(),
            value => format!("(error object is a {} value)", value.type_name()),
        }
    }
}

/// The most a chunk's name takes in a message, with its closing byte (`LUA_IDSIZE`).
const NAME_SIZE: usize = 60;

/// A chunk's name as a running function's messages give it (`luaO_chunkid` with `LUA_IDSIZE`).
pub(crate) fn chunk_name(source: &[u8]) -> Vec<u8> {
    chunk_name_in(source, NAME_SIZE)
}

/// A chunk's name in this much room, as C's string, to its first zero byte (`luaO_chunkid`): after `=` as written,
/// after `@` a file's name, its start cut to fit, and otherwise the start of its source.
pub(crate) fn chunk_name_in(source: &[u8], size: usize) -> Vec<u8> {
    let source = &source[..source.iter().position(|&byte| byte == 0).unwrap_or(source.len())];
    match source.split_first() {
        Some((b'=', name)) => name[..name.len().min(size - 1)].to_vec(),
        Some((b'@', name)) => {
            let room = size - " `...' ".len() - 1;
            if name.len() > room { [b"...", &name[name.len() - room..]].concat() } else { name.to_vec() }
        }
        _ => {
            let line = source.iter().position(|&byte| byte == b'\n').unwrap_or(source.len());
            let room = size - " [string \"...\"] ".len() - 1;
            let length = line.min(room);
            let cut = if length < source.len() { "..." } else { "" };
            [b"[string \"", &source[..length], cut.as_bytes(), b"\"]"].concat()
        }
    }
}

/// Where an instruction of a function is, for messages: its chunk's name and line (`addinfo`).
pub(crate) fn position(proto: &Proto, pc: usize) -> Vec<u8> {
    let name = proto.source.as_deref().map(chunk_name).unwrap_or_default();
    let line = proto.lines.get(pc).copied().unwrap_or(0);
    [name, format!(":{line}: ").into_bytes()].concat()
}

/// What a register holds as a message names it (`getobjname`): a local by its name, or the global, field or method
/// it was last read from, found by following the code to the instruction at `pc`.
pub(crate) fn register_name(proto: &Proto, pc: usize, register: usize) -> Option<(&'static str, Vec<u8>)> {
    if let Some(name) = local_name(proto, register + 1, pc) {
        return Some(("local", name.to_vec()));
    }
    let (last, _) = symbolic_execution(proto, pc, register)?;
    let instruction = proto.code[last];
    match instruction.opcode()? {
        Opcode::GetGlobal => match &proto.constants[instruction.bx()] {
            Constant::String(name) => Some(("global", name.to_vec())),
            _ => None,
        },
        Opcode::Move if instruction.b() < instruction.a() => register_name(proto, pc, instruction.b()),
        Opcode::GetTable => Some(("field", constant_name(proto, instruction.c()))),
        Opcode::Method => Some(("method", constant_name(proto, instruction.c()))),
        _ => None,
    }
}

/// The name of the `number`th local live at `pc`, counting from 1 (`luaF_getlocalname`).
fn local_name(proto: &Proto, number: usize, pc: usize) -> Option<&[u8]> {
    let mut left = number;
    for local in proto.locals.iter().take_while(|local| local.start <= pc) {
        if pc < local.end {
            left -= 1;
            if left == 0 {
                return Some(&local.name);
            }
        }
    }
    None
}

/// A constant string naming a field, or `?` (`kname`).
fn constant_name(proto: &Proto, argument: usize) -> Vec<u8> {
    match argument.checked_sub(CONSTANT_BASE).and_then(|index| proto.constants.get(index)) {
        Some(Constant::String(name)) => name.to_vec(),
        _ => b"?".to_vec(),
    }
}

/// The words of a comparison that cannot be made (`luaG_ordererror`). As in 5.0, two types are taken for one when the
/// third letters of their names agree, so a string and a thread are "two string values".
pub(crate) fn order_message(left: Value, right: Value) -> String {
    let (first, second) = (left.type_name(), right.type_name());
    if first.as_bytes()[2] == second.as_bytes()[2] {
        format!("attempt to compare two {first} values")
    } else {
        format!("attempt to compare {first} with {second}")
    }
}
