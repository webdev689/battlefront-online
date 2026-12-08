//! What a skirmish starts with, read from the object database (`spawnList`, `skirmishStation`, `skirmishFactions` and
//! `particleFile` in the reference's `gamedata.js`).

use crate::database::Database;
use crate::object::Object;
use js::{finite, parse_int, trim};

/// The tech levels a station names spawned units for, 0 to 5.
pub const SPAWN_TIERS: usize = 6;

/// A unit a station starts with: how many at the start, and how many it can field in all (-1 without end), as the
/// reference's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawn<'a> {
    pub object: Object<'a>,
    pub start: f64,
    pub remaining: f64,
}

impl Database {
    /// The units a station spawns at a tech level: those its starting list names, with the reserves of each.
    pub fn spawn_list<'a>(&'a self, station: &Object<'a>, tech: f64) -> Vec<Spawn<'a>> {
        let reserves = pairs(tier_rows(station, "Reserve_Spawned_Units_Tech_", tech));
        let mut spawns = Vec::new();
        for (name, count) in pairs(tier_rows(station, "Starting_Spawned_Units_Tech_", tech)) {
            let Some(object) = self.object_type(name) else { continue };
            let start = finite(count).unwrap_or(1.0);
            let wanted = name.to_uppercase();
            let reserve = reserves.iter().find(|(reserved, _)| reserved.to_uppercase() == wanted);
            let reserve = reserve.and_then(|&(_, count)| finite(count)).unwrap_or(0.0);
            spawns.push(Spawn { object, start, remaining: if reserve < 0.0 { -1.0 } else { reserve + start } });
        }
        spawns
    }

    /// The space station a faction starts a skirmish with: the first type the marker (Team_00_Space_Station unless
    /// given) names that is affiliated with the faction.
    pub fn skirmish_station<'a>(&'a self, faction: &str, marker: Option<Object<'a>>) -> Option<Object<'a>> {
        let marker = marker.or_else(|| self.object_type("Team_00_Space_Station"))?;
        let faction = faction.to_uppercase();
        marker.list("Marker_For_Specific_Object_Type").into_iter().find_map(|name| {
            let object = self.object_type(name)?;
            object.list("Affiliation").iter().any(|affiliation| affiliation.to_uppercase() == faction).then_some(object)
        })
    }

    /// The factions a skirmish offers: the playable ones, and of those, the ones with a station when the data marks
    /// stations and any has one.
    pub fn skirmish_factions(&self) -> Vec<&str> {
        let playable: Vec<Object<'_>> = self
            .factions
            .iter()
            .filter(|faction| matches!(faction.str("Is_Playable").to_lowercase().as_str(), "yes" | "true"))
            .collect();
        let marked = self.object_type("Team_00_Space_Station").is_some();
        let stationed: Vec<&Object<'_>> = playable
            .iter()
            .filter(|faction| !marked || self.skirmish_station(faction.name(), None).is_some())
            .collect();
        let chosen = if stationed.is_empty() { playable.iter().collect() } else { stationed };
        chosen.into_iter().map(|faction| faction.name()).collect()
    }

    /// The model a type's particles are drawn with: its space model, else its land model, else `""`.
    pub fn particle_file(&self, name: &str) -> &str {
        let Some(object) = self.object_type(trim(name)) else { return "" };
        let space = object.str("Space_Model_Name");
        if space.is_empty() { object.str("Land_Model_Name") } else { space }
    }
}

/// The rows a station gives for its tech level, or for the nearest level below that has any.
fn tier_rows<'a>(station: &Object<'a>, prefix: &str, tech: f64) -> Vec<Vec<&'a str>> {
    if !(tech >= 0.0 && tech < SPAWN_TIERS as f64) {
        return Vec::new();
    }
    // In range, so its whole part is one of the tiers.
    let top = (0..SPAWN_TIERS).rev().find(|&tier| tier as f64 <= tech).unwrap_or(0);
    (0..=top)
        .rev()
        .map(|tier| station.tuples(&format!("{prefix}{tier}")))
        .find(|rows| !rows.is_empty())
        .unwrap_or_default()
}

/// Each row read as name and count pairs; a count is `parseInt`'s.
fn pairs(rows: Vec<Vec<&str>>) -> Vec<(&str, f64)> {
    rows.iter().flat_map(|row| row.chunks_exact(2).map(|pair| (pair[0], parse_int(pair[1])))).collect()
}
