//! Space battles' rules: so far, the units a shot can hit filed by map cell ([`HitGrid`]), the store of shots in
//! flight ([`ShotStore`]), and the steering decisions of squadrons' fighters ([`decide_squadron`]).

mod fighter_decide;
mod hit_grid;
mod shots;
#[cfg(test)]
mod tests;

pub use fighter_decide::{Decision, Direct, Fighter, Fire, Route, SideErrors, Squadron, SquadronMode, decide_squadron};
pub use hit_grid::{Found, HitGrid, Hitter};
pub use shots::{Launch, STEPS_BEFORE_REUSE, ShotKind, ShotRow, ShotStore};
