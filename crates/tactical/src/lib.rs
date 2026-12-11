//! The rules both kinds of battle share: so far, diminishing firepower ([`DiminishingFirepower`]), which ability modes
//! let a hardpoint fire and how fast ([`mode_allows`]), units that swap weapons ([`swap_mode`]), the survivors a dying
//! object leaves ([`survivor_picks`]), combat modifiers ([`CombatMods`]) and their sources ([`bonus_sources`]), how
//! projectiles fly ([`intercept`], [`rocket_path`], [`sweep`] and the rest), the mods their hits put on units
//! ([`ProjectileMods`]), targeting priorities ([`priority_of`]), the bonus to teams behind ([`losing_side_bonus`]),
//! building costs ([`tactical_cost`]), map beacons ([`Beacons`]), the powers stories switch ([`BattlePowers`]), victory
//! ([`TacticalVictory`]), bounties ([`BountyBook`]), a side's retreat ([`Retreat`]), and what a conquest brings its
//! battles ([`force_kind`], [`company_transport`], [`give_free_upgrades`]).

mod battle_powers;
mod beacons;
mod bonus_sources;
mod bounty;
mod build_costs;
mod campaign_forces;
mod combat_mods;
mod diminishing;
mod fire_modes;
mod flight;
mod lead;
mod losing_bonus;
mod priorities;
mod projectile_mods;
mod retreat;
mod retreat_flight;
mod retreat_losses;
mod retreat_saved;
mod rocket_paths;
mod survivors;
mod victory;
mod weapon_swap;

pub use battle_powers::BattlePowers;
pub use beacons::{Beacon, Beacons, beacon_type};
pub use bonus_sources::{BonusSource, CombatBonus, LAND, SPACE, bonus_sources, combat_bonus};
pub use bounty::{BountyBook, bounty_value, round_away};
pub use build_costs::{build_list_tag, pad_cost, tactical_cost};
pub use campaign_forces::{ForceKind, company_transport, force_kind, free_upgrade_lines, give_free_upgrades};
pub use combat_mods::{CombatMods, Mod};
pub use diminishing::{DiminishingFirepower, normal_damage};
pub use fire_modes::{
    ALL_MODES, ModeAbility, ModeDelays, hardpoint_delays, hardpoint_modes, mode_allows, mode_delay, recharge_delay,
};
pub use flight::{
    Category, Point, Track, aims_off, category_of, inaccuracy, intercept, lead_turning, sweep, sweep_box, turn_toward,
};
pub use lead::lead_circle;
pub use losing_bonus::{Earners, losing_side_bonus};
pub use priorities::{priority_of, priority_set};
pub use projectile_mods::{ProjectileMod, ProjectileMods, Struck};
pub use retreat::{BattleKind, Line, Phase, Retreat, RetreatBattle, RetreatRules, RetreatState};
pub use retreat_losses::has_retreat_prevention;
pub use retreat_saved::{RetreatDisabled, SavedCountdown, SavedFlight, SavedRetreat};
pub use rocket_paths::{Ground, Path, boomerang_path, rocket_path};
pub use survivors::survivor_picks;
pub use victory::{TacticalVictory, Told, Win};
pub use weapon_swap::{fire_number, fixed_muzzle, starting_weapon, swap_mode, swapped, thrown_reach};
