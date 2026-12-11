//! Space battles' rules: so far, the units a shot can hit filed by map cell ([`HitGrid`]), the store of shots in
//! flight ([`ShotStore`]), the steering decisions of squadrons' fighters ([`decide_squadron`]), their flight round
//! obstacles ([`move_fighter`]), units' abilities as their types give them ([`abilities`]), and the battle's world
//! ([`World`]), so far its sides, the units and squadrons made from their types, damage and kills, the bonuses units
//! give, a unit's own turn, abilities in play, what each team sees, the scan, ships' movement, their firing, the
//! shots' flight, players' commands ([`Command`]), a campaign's battle set out and its result ([`CampaignBattle`],
//! [`BattleResult`]), and its retreat and a cinematic's jumps as it is fought ([`CampaignPlay`]).

mod abilities;
mod ability_auto;
mod ability_refusals;
mod ability_turn;
mod ability_use;
mod attack;
mod attack_slots;
mod blast;
mod bonuses;
mod build;
mod campaign_battle;
mod campaign_fleet;
mod campaign_layout;
mod campaign_play;
mod campaign_result;
mod campaign_retreat;
mod capture;
mod commands;
mod construct;
mod damage;
mod dogfight;
mod escort;
mod events;
mod fields;
mod fighter_decide;
mod fighter_fire;
mod fighter_flight;
mod fighter_moves;
mod fighter_turn;
mod formation;
mod garrison;
mod hardpoint;
mod hardpoint_aim;
mod heal;
mod hit_grid;
mod hyperspace;
mod income;
mod kill;
mod launch;
mod moving;
mod numbers;
mod orders;
mod player_special;
mod reinforce;
mod repairs;
mod scan;
mod setup;
mod shot_flight;
mod shots;
mod sides;
mod sight;
mod special_weapon;
mod squad;
mod squad_goals;
mod squad_pick;
mod squad_plan;
mod squad_turn;
mod status;
mod step;
mod strike;
mod swarms;
mod tactical_superweapon;
mod tactical_superweapon_turn;
mod turn;
mod unit;
mod unit_bonus;
mod unit_grid;
mod unit_parts;
mod unit_type;
mod weapons;
mod wings;
mod world;
mod world_paths;

pub use abilities::{Ability, Target, abilities, automatic_abilities};
pub use ability_auto::PendingAbility;
pub use ability_refusals::Refusal;
pub use attack::Force;
pub use blast::{Blast, Delayed, Timer};
pub use bonuses::{BonusHolder, Giver};
pub use build::{Building, Construction, Queued, Unbuildable, build_cost, build_time, is_upgrade_type};
pub use campaign_battle::{CampaignBattle, CampaignBook, CampaignSide, MapPlace, Orbital, Roster, Waiting};
pub use campaign_fleet::{
    Fielded, Linked, flagship_rider, flagship_score, rides_flagship, ship_class, small_craft_order, split_for_cap,
};
pub use campaign_layout::arrange;
pub use campaign_play::{CampaignPlay, CinematicJump};
pub use campaign_result::{BattleResult, space_victory_relevant};
pub use campaign_retreat::CampaignTold;
pub use commands::{Answer, Command, Why};
pub use construct::UpgradeObject;
pub use damage::Hit;
pub use dogfight::DogCells;
pub use events::{Event, Interdictor, Respawn, Reveal};
pub use fields::{InFields, field_of};
pub use fighter_decide::{
    Decision, Direct, Dogfight, Fighter, Fire, Route, SideErrors, Squadron, SquadronMode, decide_fighter,
    decide_squadron,
};
pub use fighter_flight::{
    Airspace, Course, Flight, Obstacle, PROBE_CELL, ProbeGrid, fly_toward, move_fighter, wrap_angle,
};
pub use fighter_turn::{Handling, handling};
pub use formation::MoveOptions;
pub use hardpoint::{FireRules, Hardpoint};
pub use hardpoint_aim::{Arc, bears_from, can_bear, hardpoint_place, nearest_hardpoint, pick_hardpoint, place_on_unit};
pub use hit_grid::{Found, HitGrid, Hitter};
pub use hyperspace::{Jump, Vulnerable};
pub use income::{IncomeMod, IncomeModAbility};
pub use launch::Shot;
pub use moving::side_firepower;
pub use orders::{Order, OrderKind};
pub use player_special::{PlayerSpecial, faction_weapon_index};
pub use reinforce::{Barred, Carried};
pub use scan::ScanAhead;
pub use setup::{MapObject, PlayerEntry, Setup, TeamSetup};
pub use shots::{Launch, STEPS_BEFORE_REUSE, ShotKind, ShotRow, ShotStore};
pub use sides::{Adjust, Player, PlayerSetup, Stats, Team};
pub use sight::{SIGHT_EVERY, Sighting, Spotting};
pub use special_weapon::{SpecialWeapon, enabling_upgrades, special_weapon_source};
pub use squad::{FighterState, Replenish, Squad, Wing};
pub use squad_plan::{About, Chase, EscortPlace, Goal, RouteKey, SquadPlan, SquadRoute};
pub use status::{Status, StatusSource, definitions};
pub use strike::HitTargets;
pub use swarms::Swarm;
pub use tactical_superweapon::{
    SuperweaponCommand, SuperweaponPlanet, SuperweaponRecord, SuperweaponTarget, TacticalSuperweapons, Transform,
    is_superweapon_target, is_tactical_superweapon,
};
pub use unit::{Making, Unit};
pub use unit_grid::{UNIT_CELL, UNIT_PAD, UnitGrid};
pub use unit_parts::{
    AbilityData, AbilityState, AbilityTarget, Bonus, Capture, Energy, Garrison, Heal, Hurt, Income, ModSource, Mods,
    Weapon, attach_abilities, weapons,
};
pub use unit_type::{
    SIZE_CLASSES, build_list_for, company_space_units, craft_scale_for, created_team, inaccuracy, is_build_pad_type,
    is_company_type, is_field_type, is_squadron_type, number_or, size_class, space_health_multiplier,
    space_hull_health, space_pop, team_leader_type, text_or,
};
pub use wings::GroupWing;
pub use world::{Refused, World};
pub use world_paths::Standing;
