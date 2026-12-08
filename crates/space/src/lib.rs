//! Space battles' rules: so far, the units a shot can hit filed by map cell ([`HitGrid`]), the store of shots in
//! flight ([`ShotStore`]), the steering decisions of squadrons' fighters ([`decide_squadron`]), their flight round
//! obstacles ([`move_fighter`]), and units' abilities as their types give them ([`abilities`]).

mod abilities;
mod fighter_decide;
mod fighter_flight;
mod hit_grid;
mod numbers;
mod shots;
#[cfg(test)]
mod tests;

pub use abilities::{Ability, Target, abilities, automatic_abilities};
pub use fighter_decide::{Decision, Direct, Fighter, Fire, Route, SideErrors, Squadron, SquadronMode, decide_squadron};
pub use fighter_flight::{
    Airspace, Course, Flight, Obstacle, PROBE_CELL, ProbeGrid, fly_toward, move_fighter, wrap_angle,
};
pub use hit_grid::{Found, HitGrid, Hitter};
pub use shots::{Launch, STEPS_BEFORE_REUSE, ShotKind, ShotRow, ShotStore};
