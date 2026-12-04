//! The game's text: the MasterTextFile strings ([`Text`]), in the language chosen or the nearest the game has, and
//! the unit name files ([`name_list`]). Dealing the names belongs to the rules; reading them is here.

mod master;
mod names;
#[cfg(test)]
mod tests;

pub use master::{Error, Text};
pub use names::{decode_name_file, name_list};
