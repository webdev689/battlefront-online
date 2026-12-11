//! Path search and routes, from the reference's `pathcore.js` and `pathfind.js`: the space search's geometry
//! ([`touch`], [`arrival_tangent`], [`speed_time`], [`search_budget`], [`route_of`]); the scene it looks through
//! ([`PathCore`]: [`PathCore::sweep`], [`PathCore::slot`], [`PathCore::gather`]); the search itself
//! ([`PathCore::engine_find`]) and its detours ([`PathCore::find`]); what it reads of the game's data
//! ([`Constants::read`], [`layer_mask`], [`obstacle_offset`], [`path_extent`]); and the battle's path finder
//! ([`Pathfinder`]), which files the battle each step ([`Pathfinder::sync`]) and steers each ship along its route
//! ([`Pathfinder::next`]).

mod detour;
mod find;
mod gather;
mod geometry;
mod land_grid;
mod land_lines;
mod land_paths;
mod land_search;
mod land_smooth;
mod land_zones;
mod path_core;
mod pathfinder;
mod reading;
mod route;
mod scene;
mod search;
mod steer;
mod sweep;

pub use find::{Found, LOOSE_START, Searched};
pub use gather::Gathered;
pub use geometry::{Arrival, Extent, Sweep, Tangent, arrival_tangent, search_budget, speed_time, touch};
pub use land_grid::{LandGround, LandPoint};
pub use land_lines::Danger;
pub use land_paths::LandPaths;
pub use land_zones::{LandZonePaths, ZoneHint, ZoneRoute, ZoneRouteOptions};
pub use path_core::PathCore;
pub use pathfinder::{Battle, Pathfinder, Route, Solid, Solids};
pub use reading::{ALL_LAYERS, ASTEROID_LAYERS, Body, layer_mask, obstacle_offset, path_extent, path_scale, ring_step};
pub use route::{Node, RoutePoint, Step, route_of};
pub use scene::{Constants, Field, Place, STILL_CELL, Scene, Ship, Still, Track, TrackPoint};
pub use steer::{Order, Steered, Waypoint};
pub use sweep::{FIELD, Leg, MOVING, STILL, Scope};
