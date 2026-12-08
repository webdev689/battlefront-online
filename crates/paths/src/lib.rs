//! Path search and routes: so far, the geometry the space search stands on, from the reference's `pathcore.js`:
//! whether two ships' outlines meet along their steps ([`touch`]), the turn onto a final facing
//! ([`arrival_tangent`]), the time to reach a speed ([`speed_time`]), the states a search may spend
//! ([`search_budget`]), and the route read back from the search's nodes ([`route_of`]).

mod geometry;
mod route;
#[cfg(test)]
mod tests;

pub use geometry::{Arrival, Extent, Sweep, Tangent, arrival_tangent, search_budget, speed_time, touch};
pub use route::{Node, RoutePoint, Step, route_of};
