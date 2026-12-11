//! The game's XML, read as the reference reads it, and the object database built from it.
//!
//! [`parse`] reads a file into a tree of [`Node`]s as leniently as the reference does. [`Database::load`] reads every
//! data file the game's lists name into tables of objects: types and their variants, hardpoints, sound events,
//! factions and music events, with the constants, the armour table and the object categories; [`CampaignData::load`]
//! the campaigns and trade routes, read apart; [`LandTables::load`] land battles' tables. An [`Object`] reads its own values first, then those of the object it
//! is a variant of. Text is read the way the reference's JavaScript reads it (the `js` crate), so every value is the
//! same to the bit natively and as WebAssembly.

mod campaign;
mod database;
mod land_tables;
mod land_tables_text;
mod node;
mod object;
mod parse;
mod priority_sets;
mod skirmish;

pub use campaign::CampaignData;
pub use database::{Database, Error, crc32, file_list, records};
pub use land_tables::{
    AnimationCue, AnimationEvent, Decal, Difficulty, LandTables, Lightning, Phase, Radar, Scenario, Surface,
    SurfaceGroup, Track, Weather, WeatherAudio, WeatherSound, terrain,
};
pub use node::Node;
pub use object::{Object, Record, Table};
pub use parse::parse;
pub use priority_sets::{PrioritySet, PrioritySets};
pub use skirmish::{SPAWN_TIERS, Spawn};
