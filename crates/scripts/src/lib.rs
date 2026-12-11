//! The game's script API, which its Lua calls: the scripts' machine ([`ScriptMachine`], `lua.js`'s `LuaVM`), values
//! carried across it ([`HostValue`]), each script's `require`, the engine's objects ([`EngineObject`]), the
//! campaign's global values crossing between galaxy and battle ([`plain_global_values`]), the battle's script host
//! ([`ScriptHost`]), the engine's hash-table order ([`EngineHash`]), story flags ([`StoryFlags`]) and the numbers story parameters name ([`story_parameter`]).

mod bridge;
mod engine;
mod engine_hash;
mod global_values;
mod host;
mod host_globals;
mod host_instance;
mod host_object;
mod host_players;
mod host_slice;
mod host_types;
mod host_units;
mod host_values;
mod machine;
mod require;
mod space_battle;
mod story_enums;
mod story_flags;
mod thing;
mod value;

pub use engine::{EngineFunction, EngineObject, EngineRef, FORCE_ONLY_METHODS, Member, Returned, engine_lacks_method};
pub use engine_hash::{EngineHash, crc32};
pub use global_values::{is_plain, plain_global_values, take_battle_global_values};
pub use host::{Battle, HostSetup, PlayerInfo, ScriptFile, ScriptHost};
pub use machine::{Called, Environment, ScriptMachine, ScriptThread, Scripts, Source, Step};
pub use require::script_key;
pub use space_battle::SpaceBattle;
pub use story_enums::{STORY_PARAMETERS, story_parameter};
pub use story_flags::StoryFlags;
pub use thing::{Body, Thing};
pub use value::{HostValue, LuaRef, Record};
