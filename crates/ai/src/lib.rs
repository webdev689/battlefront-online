//! The computer players, as the reference's AI files give them ([`GalacticForces`]): so far the galactic AI's picture
//! of forces and what a weighted type list finds at a planet ([`types_present`]). The strategic weights they stand on
//! are the galaxy's (`galaxy::strategic_power`), as auto-resolve reads them too.

mod forces;
mod type_list;

pub use forces::{ForceEntry, ForceObject, ForceUnit, GalacticForces, Side};
pub use type_list::{Listed, types_present};
