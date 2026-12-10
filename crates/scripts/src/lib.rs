//! The game's script API, which its Lua calls: the scripts' machine ([`ScriptMachine`], `lua.js`'s `LuaVM`), values
//! carried across it ([`HostValue`]), each script's `require`, the engine's hash-table order ([`EngineHash`]), story
//! flags ([`StoryFlags`]) and the numbers story parameters name ([`story_parameter`]).

mod bridge;
mod engine;
mod engine_hash;
mod machine;
mod require;
mod story_enums;
mod story_flags;
mod value;

pub use engine::{EngineFunction, EngineObject, EngineRef, FORCE_ONLY_METHODS, Member, Returned, engine_lacks_method};
pub use engine_hash::{EngineHash, crc32};
pub use machine::{Called, Environment, ScriptMachine, ScriptThread, Scripts, Source, Step};
pub use require::script_key;
pub use story_enums::{STORY_PARAMETERS, story_parameter};
pub use story_flags::StoryFlags;
pub use value::{HostValue, LuaRef, Record};
