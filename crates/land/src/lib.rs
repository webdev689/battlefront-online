//! Land battles' rules, run by a land battle's room: so far the craters blasts dig ([`crater_for`], [`add_crater`]),
//! the surface under a place and what it does to units ([`surface_at`], [`surface_effect`]), and what a type gives a
//! unit ([`land_health`], [`cost_of`], [`land_pop`], [`builds_for`]); and the world as it starts ([`LandWorld`]), its
//! squads and units ([`LandSquad`], [`LandUnit`]), and what each team and player sees ([`View`]).

mod craters;
mod grid;
mod member;
mod rooms;
mod routes;
mod sight;
mod spawn;
mod surfaces;
mod types;
mod unit;
mod unload;
mod view;
mod world;

pub use craters::{CraterKind, add_crater, crater_for, dig_grid};
pub use grid::{Dome, OPEN_CAP};
pub use routes::{Area, REPATH_PER_STEP};
pub use sight::{Glimpse, Ping, Reveal, Spot};
pub use spawn::{Making, ModelBox, SpawnAsk};
pub use surfaces::{SURFACES, SurfaceEffect, surface_at, surface_effect};
pub use types::{
    IncomeSplit, builds_for, cost_of, income_split, is_hero_company, is_upgrade, land_health, land_pop,
    member_pop_share, pass_bits, time_of,
};
pub use unit::{LandSquad, LandUnit, Members, Ranks, RosterEntry, SavedMember, UnitKind, Wear};
pub use view::{View, ViewCells};
pub use world::{Ground, LandSetup, LandWorld, SideMods, members};
