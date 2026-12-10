//! What every rules crate stands on: each room's seeded random stream ([`Random`]), the names dealt to its units
//! ([`UnitNames`]), and the rules its battle is played by ([`RuleMode`]).

mod names;
mod random;
mod rules;

pub use names::{DealState, ListState, Named, UnitNames, roman_numeral};
pub use random::Random;
pub use rules::RuleMode;
