//! Galactic conquest's rules, run by a conquest's room: so far the galaxy's record ([`Galaxy`]) and its leaves: a
//! planet's values as a campaign overrides them ([`planet_credit_value`] and its kin), the game's speeds
//! ([`strategic_multiplier`]), a unit's owner changed where it is ([`change_galactic_owner`]) and story switches of
//! units' abilities ([`ability_enabled`]); whether a unit is stealthed ([`strategic_stealth`]) and how factions hold
//! each other ([`relation`], [`conflict_at`]); what planets' abilities give ([`tech_factor`], [`battle_upgrades`],
//! [`step_gambling`]), the economy ([`planet_income`], [`player_income`], [`step_income`]) and politics
//! ([`presence_controller`], [`political_goal`], [`step_politics`]); the galaxy a campaign starts with
//! ([`starting_galaxy`]), forces placed in it ([`place_starting_force`]) and technology levels ([`set_tech_level`]).

mod economy;
mod forces;
mod overrides;
mod owner;
mod planet_abilities;
mod politics;
mod record;
mod relation;
mod speed;
mod starting;
mod stats;
mod stealth;
mod tech;

pub use economy::{
    Payment, Term, adjust_credits, credit_cap, cycle_number, fiscal_cycle_seconds, income_breakdown, net_income,
    orbit_fleets, planet_breakdown, planet_income, player_income, step_income,
};
pub use forces::{
    ForceKind, OrbitEntry, force_kind, is_human_faction, name_galactic_units, place_starting_force,
    replace_first_fleet, stamp_ids,
};
pub use overrides::{ability_enabled, set_ability_override, yes_unless_no};
pub use owner::{change_galactic_owner, fleet_of, ship_owner};
pub use planet_abilities::{
    Upgrades, battle_upgrades, corruption_upgrade, galaxy_wide_upgrades, give_free_upgrades, planet_bonuses_on,
    step_gambling, tech_factor,
};
pub use politics::{
    Capture, Claim, Goal, Handover, Presence, add_political_effect, change_controller, faction_political_max,
    political_effects, political_flip, political_goal, political_groups, politically_held, presence_controller,
    retains_residual_influence, step_politics, surface_reachable,
};
pub use record::{
    Fiscal, Fleet, GalacticUnit, Galaxy, Gambling, Leg, Link, Planet, Player, PoliticalEffect, Production,
    ProductionItem, Route, UnitPlace, given, key, text_or,
};
pub use relation::{ALLIED, ENEMIES, NEUTRAL, conflict_at, diplomacy, enemy, hidden, relation, set_relation};
pub use speed::{STRATEGIC_DEFAULT, STRATEGIC_FRAMES, strategic_index_of, strategic_multiplier};
pub use starting::{PLANET_RADIUS, starting_galaxy};
pub use stats::{planet_credit_value, planet_max_ground_slots, planet_max_starbase, planet_politics};
pub use stealth::{EffectsCache, Spy, TypeEffects, spy_mask, strategic_stealth, type_abilities};
pub use tech::{set_tech_level, tech_advance, unlock_below_tech};
