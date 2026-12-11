//! The game's TED map files, read as the reference reads them (`ted.js`): the header the skirmish list reads
//! ([`parse_map_header`], [`parse_map_players`]), the markers the galactic base layout reads
//! ([`parse_map_layout_header`]), and the whole map the battles stand on ([`parse_ted`]): its bounds, environments,
//! terrain, zones and objects.
//!
//! A map's markers and objects name their types by CRC, and its environments name their skies; each is found in the
//! object database, and one whose type is not there is left out, as the reference leaves it out.

mod environment;
mod ground;
mod header;
mod read;
mod ted;
mod terrain;
mod zones;

pub use environment::{Environment, Fog, Light};
pub use ground::{CELL, Dig, Ground, Tops, height_at};
pub use header::{
    Header, Layout, Marker, parse_map_header, parse_map_layout_header, parse_map_marker_header, parse_map_players,
};
pub use ted::{Map, MapObject, parse_ted};
pub use terrain::{Clouds, Layer, OUTSIDE_MAP, Ripple, Terrain, Water};
pub use zones::{Zone, ZoneLink};

/// Why a map cannot be read: where the reference throws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Read(models::chunks::Error),
    /// The terrain's grid is more than memory holds.
    TooLarge,
}

impl From<models::chunks::Error> for Error {
    fn from(error: models::chunks::Error) -> Self {
        Self::Read(error)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => error.fmt(formatter),
            Self::TooLarge => formatter.write_str("the terrain's grid is more than memory holds"),
        }
    }
}

impl std::error::Error for Error {}
