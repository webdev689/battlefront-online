//! Galactic conquest's rules, run by a conquest's room ([`Galaxy`]): so far the galaxy's record and its leaves, stealth
//! and relations ([`strategic_stealth`], [`relation`]), planets' abilities and the economy ([`step_income`]),
//! politics ([`step_politics`]), the starting galaxy ([`starting_galaxy`], [`place_starting_force`]) and production
//! ([`prerequisite`], [`queue_unit`], [`step_production`]); bribes, routes and fleets ([`order_move`], [`step_fleets`]);
//! and the fog ([`step_visibility`], [`unit_visible`]); and players' orders ([`Order`], [`Game::execute`]).

mod autoresolve;
mod autoresolve_fight;
mod base_layout;
mod battle_result;
mod battle_setup;
mod battles;
mod battles_fight;
mod battles_invade;
mod battles_turn;
mod bounty;
mod bribe;
mod corruption;
mod corruption_act;
mod corruption_step;
mod detect;
mod drop_units;
mod economy;
mod fleet_management;
mod fleets;
mod fog;
mod forces;
mod game;
mod hack;
mod held;
mod hero_respawn;
mod history;
mod invasion;
mod invasion_result;
mod land_setup;
mod landing;
mod market;
mod movement;
mod obliterate;
mod orbit;
mod orders;
mod orders_panel;
mod orders_run;
mod orders_story;
mod overrides;
mod owner;
mod panel;
mod pause;
mod pending;
mod planet_abilities;
mod planet_destruction;
mod politics;
mod prerequisites;
mod production;
mod queue;
mod raid;
mod record;
mod relation;
mod sabotage;
mod sell;
mod settings;
mod simulate;
mod slicer;
mod slots;
mod speed;
mod spy;
mod starting;
mod stats;
mod stealth;
mod strategic;
mod tech;
mod turn;
mod turn_fleets;
mod victory;
mod waiting;

pub use autoresolve::{
    BombingRun, Combatant, CombatantOptions, Contrast, ContrastList, auto_combatant, contrast_weight, land_bomber,
    named_hero, native_auto_contrast, orbit_bombing_run, special_combatant,
};
pub use autoresolve_fight::{AutoBattle, AutoOptions, Bucket, Survivors, overrun_side, resolve_auto_battle};
pub use base_layout::{
    BaseLayout, BuildingSlot, LayoutMarker, MarkerGroups, UnitSlot, assign_base_layout, can_view_base_layout,
    embark_layout_company, land_layout_company, layout_marker_groups, layout_orbit_companies,
};
pub use battle_result::{BattleCredits, BattleTally, SpaceResult, battle_tally, take_battle_powers};
pub use battle_setup::{BattleSetup, SetupSide, SetupUnit, SpaceSetup, rides_flagship, space_setup};
pub use battles::{
    BattleRequest, BattleTurn, Battles, Engagement, TurnState, battle_hostile, defender_of, land_forces, land_records,
};
pub use battles_fight::{BattleRow, FightContext, Fought, Resolved, roster};
pub use battles_invade::{Engage, SpaceTest};
pub use bounty::galactic_bounty;
pub use bribe::{
    BribeRun, FLEET_PRESENCE, allied, bribe_run, can_bribe, controller_of, credits_of, hostile_presence, hud_quote,
    human_penalty, human_reach, order_cost, pass_by_bribe, pay_bribes, retreat_destination,
};
pub use corruption::{
    CORRUPTION_TYPES, CorruptionChoice, beneficiary, can_corrupt, choice_of_type, choices_of, clear_siphon,
    owner_changed, start_corruption, start_removal, type_named,
};
pub use corruption_act::{
    Corrupted, CorruptionActivation, CorruptionMission, CorruptionTurn, Requirements, Siphoned, activate_corruption,
    activate_removal, activate_siphon, ai_pick, can_remove, execute_corruption, mission_result, requirements,
};
pub use corruption_step::{CorruptionChanged, Revolt, set_corruption_now, step_corruption};
pub use detect::{anti_stealth, step_detection};
pub use economy::{
    Payment, Term, adjust_credits, credit_cap, cycle_number, fiscal_cycle_seconds, income_breakdown, net_income,
    orbit_fleets, planet_breakdown, planet_income, player_income, step_income,
};
pub use fleet_management::{
    ai_pathfinder, mark_pathfinder, orbital_fleet, pathfinder_auto, reachable_fleet_planets, transfer_fleet_units,
};
pub use fleets::{
    AiRoutes, CanEnter, LOGIC_FPS, PathRules, Penalty, arrival_slot, base_speed, blocks, bribe_quote, find_path,
    human_path, hyperspace_speed, leg_factor, leg_frames, pull_in, start_leg,
};
pub use fog::{
    connection_owner, display_income, display_owner, intelligence, step_other_visibility, step_visibility,
    unit_visible, vis, visibility_level, visible_transit,
};
pub use forces::{
    ForceKind, OrbitEntry, force_kind, is_human_faction, name_galactic_units, place_starting_force,
    replace_first_fleet, stamp_ids,
};
pub use game::{BattlePath, Game, Setup};
pub use hack::{Hacked, activate_hack, can_hack, execute_hack, hack_cost};
pub use held::Held;
pub use hero_respawn::{
    Respawned, ability_respawn_time, force_hero_respawn, schedule_hero_respawn, step_hero_respawns,
};
pub use history::{sample_history, update_history};
pub use invasion::{
    Embark, Invaded, InvadingForce, InvasionResult, StructureLeft, can_land, carried_company, company_space_form,
    company_transport, embark_ground, invasion_forces, land_friendly, raise_ground, space_battle_type,
    tactical_transport_type,
};
pub use invasion_result::apply_invasion_result;
pub use land_setup::{GroundUnit, LandAttacker, LandDefender, LandSetup, LandingForce, land_setup, local_team};
pub use market::{
    MarketActivation, MarketItem, MarketRow, activate_black_market, ai_choice, black_market_items, buy_item,
    can_black_market, complete_purchase, displayed_tech, galactic_ability_locked, item_for, item_price, market_locked,
    offers, roll_respawn,
};
pub use movement::{MoveHooks, MoveOrder, Moved, Stepped, order_move, retreat_fleet, step_fleet, step_fleets};
pub use obliterate::{Wiped, obliterate, planet_faction_change};
pub use orbit::{fleet_stealthed, fleets_visible_at, orbit_controller};
pub use orders::{Answer, FleetRef, Order, PanelPick, RecordRef, Side, SideKind};
pub use orders_panel::{PanelRows, Picked};
pub use overrides::{ability_enabled, set_ability_override, yes_unless_no};
pub use owner::{change_galactic_owner, fleet_of, ship_owner};
pub use panel::{PanelOffer, PanelOffers, PanelSide, panel_side};
pub use pause::Pause;
pub use pending::{Choice, Decision, Pending, PendingContext, Seat, Vote, forbidden, playable, story_locked, tutorial};
pub use planet_abilities::{
    Upgrades, battle_upgrades, corruption_upgrade, galaxy_wide_upgrades, give_free_upgrades, planet_bonuses_on,
    step_gambling, tech_factor,
};
pub use planet_destruction::{
    GroundActivated, GroundContext, GroundOutcome, activate_planet_destruction, activate_political, destroy_planet,
    ground_activated, has_planet_destruction, planet_destruction_allowed, planet_records,
};
pub use politics::{
    Capture, Claim, Goal, Handover, Presence, add_political_effect, change_controller, faction_political_max,
    political_effects, political_flip, political_goal, political_groups, politically_held, presence_controller,
    retains_residual_influence, step_politics, step_politics_with, surface_reachable,
};
pub use prerequisites::{
    NO_PLANET, NOT_HERE, NOT_PRODUCED, POP_CAP, ai_production_block, ai_type_blocked, available_units, enemy_in_orbit,
    next_starbase_level, pay_as_you_go, planet_allows_company, prerequisite, production_block, strategic_prerequisite,
    structure_requirements,
};
pub use production::{
    ProductionEffect, QueueKind, Snapshot, corruption_factor, current_count, discount, ground_level, kind_of,
    limit_count, owned_types, population_cap, population_used, production_context, production_cost, production_effects,
    production_kind, production_snapshot, production_time, strategic_item, strategic_production_kind,
};
pub use queue::{Built, Completed, ProductionAi, cancel_production, queue_ai_production, queue_unit, step_production};
pub use raid::{is_raid_force, raid_capable};
pub use record::{
    BaseLevels, CorruptionWork, Fiscal, Fleet, GalacticUnit, Galaxy, Gambling, HistoryRow, Intel, KilledHero, Leg,
    Link, Planet, Player, PoliticalEffect, Production, ProductionItem, Route, TacticalStructure, UnitPlace, Visibility,
    VisibilityModifier, given, key, text_or,
};
pub use relation::{ALLIED, ENEMIES, NEUTRAL, conflict_at, diplomacy, enemy, hidden, relation, set_relation};
pub use sabotage::{
    Sabotaged, activate_sabotage, can_sabotage_with, sabotage_options, sabotage_price, sabotage_reward,
    sabotage_structure, structures_of,
};
pub use sell::{can_sell, is_hero, locate_record, sell_price, sell_record};
pub use settings::{
    CampaignLimits, CampaignSettings, SetupOptions, apply_campaign_settings, apply_ground_auto_resolve,
    campaign_defaults, campaign_limits, credit_steps, credits_at, set_pop_caps, tech_adjust, tech_range,
};
pub use slicer::{
    Curve, SliceActivation, SliceOutcome, SliceRow, activate_slicer, can_slice, engine_roll, execute_slice, pool,
    raise_tech, respawn_roll, slice_options, vigilant,
};
pub use slots::{SLOTS, Slot, SlotContext, slot_for};
pub use speed::{STRATEGIC_DEFAULT, STRATEGIC_FRAMES, strategic_index_of, strategic_multiplier};
pub use spy::{Spied, activate_spy, can_spy, spy_duration};
pub use starting::{PLANET_RADIUS, starting_galaxy};
pub use stats::{planet_credit_value, planet_max_ground_slots, planet_max_starbase, planet_politics};
pub use stealth::{EffectsCache, Spy, TypeEffects, spy_mask, strategic_stealth, type_abilities};
pub use strategic::{
    Spawn, StrategicCache, faction_related, orbit_blockaded, starting_spawns, strategic_categories, strategic_power,
    tactical_power,
};
pub use tech::{set_tech_level, tech_advance, unlock_below_tech};
pub use turn::{Told, TurnHooks};
pub use turn_fleets::{merge_fleets, sweep_empty_fleets};
pub use victory::{
    BattleOutcome, DeadLeader, GALACTIC_VICTORIES, Victory, VictoryRecord, VictorySaved, Winner, campaign_planet,
    current_owner, target_owner,
};
