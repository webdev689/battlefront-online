//! The game's XML, read as the reference reads it, and the object database built from it.
//!
//! [`parse`] reads a file into a tree of [`Node`]s as leniently as the reference does. [`Database::load`] reads every
//! data file the game's lists name into tables of objects: types and their variants, hardpoints, sound events,
//! factions and music events, with the constants, the armour table and the object categories. An [`Object`] reads its
//! own values first, then those of the object it is a variant of. Text is read the way the reference's JavaScript
//! reads it ([`js`]), so every value is the same to the bit natively and as WebAssembly.

mod database;
pub mod js;
mod node;
mod object;
mod parse;
mod skirmish;
#[cfg(test)]
mod tests;

pub use database::{Database, Error, crc32, file_list, records};
pub use node::Node;
pub use object::{Object, Record, Table};
pub use parse::parse;
pub use skirmish::{SPAWN_TIERS, Spawn};
