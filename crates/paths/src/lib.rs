//! Path search and routes: so far, what the space search stands on, from the reference's `pathcore.js`. Its geometry:
//! whether two ships' outlines meet along their steps ([`touch`]), the turn onto a final facing
//! ([`arrival_tangent`]), the time to reach a speed ([`speed_time`]), the states a search may spend
//! ([`search_budget`]) and the route read back from the search's nodes ([`route_of`]). And the scene it looks
//! through ([`PathCore`]): what a step runs into ([`PathCore::sweep`]), the fields a ship avoids, the free place
//! nearest a goal ([`PathCore::slot`]), and what a search gathers before it looks ([`PathCore::gather`]).

mod gather;
mod geometry;
mod path_core;
mod route;
mod scene;
mod sweep;
#[cfg(test)]
mod tests;

pub use gather::Gathered;
pub use geometry::{Arrival, Extent, Sweep, Tangent, arrival_tangent, search_budget, speed_time, touch};
pub use path_core::PathCore;
pub use route::{Node, RoutePoint, Step, route_of};
pub use scene::{Constants, Field, Place, STILL_CELL, Scene, Ship, Still, Track, TrackPoint};
pub use sweep::{FIELD, Leg, MOVING, STILL, Scope};
