//! Land battles' rules, run by a land battle's room: so far the craters blasts dig ([`crater_for`], [`add_crater`]),
//! and the surface under a place and what it does to units ([`surface_at`], [`surface_effect`]).

mod craters;
mod surfaces;

pub use craters::{CraterKind, add_crater, crater_for, dig_grid};
pub use surfaces::{SURFACES, SurfaceEffect, surface_at, surface_effect};
