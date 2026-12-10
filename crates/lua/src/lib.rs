//! The game's Lua 5.0, run by a machine of our own rather than the reference's Fengari (`lua.js`).
//!
//! A value is plain data ([`Value`]): strings, tables, functions, userdata and threads live in the machine's [`Heap`]
//! and a value names them by number, so a whole state can be written into a save and read back. A [`Table`] keeps its
//! keys in the order the reference's keeps them, and [`Pairs`] walks one as the reference's `pairs` does. A [`Machine`]
//! runs compiled chunks ([`read_chunk`]) as 5.0 runs them, each call a record in its thread, so a thread can stop at a
//! yield and be saved. What scripts no longer reach is collected as 5.0 collects it; the host holds a value between
//! runs by keeping it ([`Machine::keep`]).

mod call;
mod check;
mod chunk;
mod collect;
mod compile;
mod dump;
mod error;
mod execute;
mod function;
mod heap;
mod host;
mod library;
mod machine;
mod memory;
mod meta;
mod number;
mod opcodes;
mod operations;
mod pairs;
mod registry;
mod slots;
mod state;
mod table;
mod thread;
mod userdata;
mod value;

pub use chunk::{ChunkError, Constant, Local, MAX_DEPTH, Proto, SIGNATURE, read_chunk};
pub use compile::{CompileError, compile};
pub use dump::{LUA_5_0, Layout, write_chunk, write_chunk_as};
pub use error::LuaError;
pub use function::{Closure, Code, Function, NativeClosure, NativeFunction, NativeId, Outcome};
pub use heap::Heap;
pub use machine::{Machine, RUN_LIMIT};
pub use number::{number_to_string, string_to_number};
pub use opcodes::{CONSTANT_BASE, Format, Instruction, LIST_BATCH, MAX_STACK, Mode, Opcode};
pub use pairs::Pairs;
pub use registry::Kept;
pub use state::StateError;
pub use table::{Table, TableError};
pub use thread::{Resumed, Status};
pub use userdata::Userdata;
pub use value::{FunctionId, StringId, TableId, ThreadId, UserdataId, Value};
