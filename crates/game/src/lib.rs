//! What every rules crate stands on: each room's seeded random stream ([`Random`]) and the names dealt to its units
//! ([`UnitNames`]).

mod names;
mod random;
#[cfg(test)]
mod tests;

pub use names::{DealState, ListState, Named, UnitNames, roman_numeral};
pub use random::Random;
