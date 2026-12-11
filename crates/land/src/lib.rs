//! Land battles' rules, run by a land battle's room: so far the craters blasts dig ([`crater_for`], [`add_crater`]).

mod craters;

pub use craters::{CraterKind, add_crater, crater_for, dig_grid};
