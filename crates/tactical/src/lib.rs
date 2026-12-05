//! The rules both kinds of battle share: so far, diminishing firepower ([`DiminishingFirepower`]), which ability modes
//! let a hardpoint fire and how fast ([`mode_allows`]), and the survivors a dying object leaves
//! ([`survivor_picks`]).

mod diminishing;
mod fire_modes;
mod survivors;
#[cfg(test)]
mod tests;

pub use diminishing::{DiminishingFirepower, normal_damage};
pub use fire_modes::{
    ALL_MODES, ModeAbility, ModeDelays, hardpoint_delays, hardpoint_modes, mode_allows, mode_delay, recharge_delay,
};
pub use survivors::survivor_picks;
