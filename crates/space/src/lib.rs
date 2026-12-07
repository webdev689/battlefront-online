//! Space battles' rules: so far, the units a shot can hit filed by map cell ([`HitGrid`]), and the store of shots in
//! flight ([`ShotStore`]).

mod hit_grid;
mod shots;
#[cfg(test)]
mod tests;

pub use hit_grid::{Found, HitGrid, Hitter};
pub use shots::{Launch, STEPS_BEFORE_REUSE, ShotKind, ShotRow, ShotStore};
