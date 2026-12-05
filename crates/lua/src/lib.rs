//! The game's Lua 5.0, run by a machine of our own rather than the reference's Fengari (`lua.js`).
//!
//! A value is plain data ([`Value`]): strings, tables, functions, userdata and threads live in the machine's [`Heap`]
//! and a value names them by number, so a whole state can be written into a save and read back. A [`Table`] keeps its
//! keys in the order the reference's keeps them, and [`Pairs`] walks one as the reference's `pairs` does.

mod heap;
mod pairs;
mod table;
#[cfg(test)]
mod tests;
mod value;

pub use heap::Heap;
pub use pairs::Pairs;
pub use table::{Table, TableError};
pub use value::{FunctionId, StringId, TableId, ThreadId, UserdataId, Value};
