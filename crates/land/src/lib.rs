//! Land battles' rules, run by a land battle's room: so far the craters blasts dig ([`crater_for`], [`add_crater`]),
//! the surface under a place and what it does to units ([`surface_at`], [`surface_effect`]), and what a type gives a
//! unit ([`land_health`], [`cost_of`], [`land_pop`], [`builds_for`]); and the world as it starts ([`LandWorld`]), its
//! squads and units ([`LandSquad`], [`LandUnit`]), what each team and player sees ([`View`]), its capture points
//! ([`CapturePoint`]), population and the income structures earn ([`Income`]); the weather ([`Weather`]), combat modifiers, energy and
//! the bonuses units give each other ([`BonusHolder`]), the surface under each unit ([`Standing`]), and the foe a unit
//! takes ([`LandWorld::pick_foe`]) with the damage it tracks ([`DamageTrack`]).

mod bonuses;
mod combat;
mod craters;
mod economy;
mod grid;
mod member;
mod points;
mod population;
mod rooms;
mod routes;
mod sight;
mod spawn;
mod standing;
mod surfaces;
mod targeting;
mod tracking;
mod types;
mod unit;
mod unload;
mod view;
mod weather;
mod world;

pub use bonuses::BonusHolder;
pub use combat::{Energy, ModSource, UnitMods};
pub use craters::{CraterKind, add_crater, crater_for, dig_grid};
pub use economy::{Heal, Healed, Income};
pub use grid::{Dome, OPEN_CAP};
pub use points::{CapturePoint, PointEvent};
pub use population::{CantReinforce, CapMemo};
pub use routes::{Area, REPATH_PER_STEP};
pub use sight::{Glimpse, Ping, Reveal, Spot};
pub use spawn::{Making, ModelBox, SpawnAsk};
pub use standing::{Burn, Standing};
pub use surfaces::{SURFACES, SurfaceEffect, surface_at, surface_effect};
pub use targeting::{Among, GunAim, edge_of};
pub use tracking::{Attacker, DamageTrack};
pub use types::{
    IncomeSplit, builds_for, cost_of, income_split, is_hero_company, is_upgrade, land_health, land_pop,
    member_pop_share, pass_bits, time_of,
};
pub use unit::{LandSquad, LandUnit, Members, Ranks, RosterEntry, SavedMember, Turret, UnitKind, Wear};
pub use view::{View, ViewCells};
pub use weather::{Weather, WeatherEffect};
pub use world::{Ground, LandSetup, LandWorld, SideMods, members};
