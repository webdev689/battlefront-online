//! The game's script API, which its Lua calls: the engine's hash-table order ([`EngineHash`]), story flags
//! ([`StoryFlags`]) and the numbers story parameters name ([`story_parameter`]).

mod engine_hash;
mod story_enums;
mod story_flags;

pub use engine_hash::{EngineHash, crc32};
pub use story_enums::{STORY_PARAMETERS, story_parameter};
pub use story_flags::StoryFlags;
