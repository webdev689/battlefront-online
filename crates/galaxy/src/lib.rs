//! Galactic conquest's rules, run by a conquest's room: so far the galaxy's record ([`Galaxy`]) and its leaves: a
//! planet's values as a campaign overrides them ([`planet_credit_value`] and its kin), the game's speeds
//! ([`strategic_multiplier`]), a unit's owner changed where it is ([`change_galactic_owner`]) and story switches of
//! units' abilities ([`ability_enabled`]).

mod overrides;
mod owner;
mod record;
mod speed;
mod stats;

pub use overrides::{ability_enabled, set_ability_override, yes_unless_no};
pub use owner::{change_galactic_owner, fleet_of, ship_owner};
pub use record::{Fleet, GalacticUnit, Galaxy, Leg, Link, Planet, Player, Route, UnitPlace, given, key};
pub use speed::{STRATEGIC_DEFAULT, STRATEGIC_FRAMES, strategic_index_of, strategic_multiplier};
pub use stats::{planet_credit_value, planet_max_ground_slots, planet_max_starbase, planet_politics};
