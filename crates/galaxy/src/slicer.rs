//! The slicer (`galacticslicer.js`): a hero slicing a planet's computers to unlock a type its side lacks, at a cost
//! and a chance the planet and the ability set; and production's `raiseTech` and `engineRoll`, which it calls.

use xml::{Database, Object};

use crate::production::ground_level;
use crate::record::{Galaxy, Planet, Player};
use crate::tech::set_tech_level;

fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().trim().to_uppercase()
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    key(a) == key(b)
}

/// One of the three sides that slice (`main`).
fn main_side(faction: Option<&str>) -> bool {
    ["REBEL", "EMPIRE", "UNDERWORLD"].contains(&key(faction).as_str())
}

fn allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    same(a, b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| same(Some(name), b)))
}

/// A draw as the engine rolls it, between two bounds, to a single's precision (`engineRoll`).
pub fn engine_roll(low: f64, high: f64, draw: f64) -> f64 {
    let single = |value: f64| {
        #[expect(clippy::cast_possible_truncation, reason = "Math.fround: to the nearest single")]
        let value = value as f32;
        f64::from(value)
    };
    single(low + (high - low) * single((draw * 32768.0).floor() / 32767.0))
}

/// Raises a faction's technology (`raiseTech`, its rules): the level it reached, for the turn to tell the story and
/// play the new options' sound; none where it has no player.
pub fn raise_tech(galaxy: &mut Galaxy, database: &Database, owner: &str, level: f64) -> Option<f64> {
    set_tech_level(galaxy, database, owner, level, true)
}

/// A piecewise straight curve through points read from a text, two numbers a point (`curve`): the fallback where it
/// gives fewer than two; flat before the first and after the last.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve(Vec<(f64, f64)>);

impl Curve {
    #[must_use]
    pub fn read(text: Option<&str>, fallback: &[(f64, f64)]) -> Self {
        let values: Vec<f64> = text
            .unwrap_or_default()
            .split(|character: char| character == ',' || js::is_space(character))
            .filter(|part| !part.is_empty())
            .map(js::parse_float)
            .filter(|value| value.is_finite())
            .collect();
        let points: Vec<(f64, f64)> = values.chunks_exact(2).map(|pair| (pair[0], pair[1])).collect();
        Self(if points.len() >= 2 { points } else { fallback.to_vec() })
    }

    #[must_use]
    pub fn at(&self, x: f64) -> f64 {
        let points = &self.0;
        if x <= points[0].0 {
            return points[0].1;
        }
        for pair in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            if x <= x1 {
                return if x1 > x0 { y0 + (y1 - y0) * (x - x0) / (x1 - x0) } else { y1 };
            }
        }
        points[points.len() - 1].1
    }
}

/// The types a slicer may unlock for a player (`pool`): those a slicer may unlock, locked at first, of the player's
/// affiliation and technology, not unlocked, nor locked by a story where those count.
#[must_use]
pub fn pool(database: &Database, player: &Player, story_locks: bool) -> Vec<usize> {
    let faction = Some(player.faction.as_str());
    let listed = |names: &[String], name: &str| names.iter().any(|held| same(Some(held), Some(name)));
    database
        .types
        .iter()
        .filter(|object| {
            object.bool("Build_Can_Be_Unlocked_By_Slicer") == Some(true)
                && object.bool("Build_Initially_Locked") == Some(true)
                && object.list("Affiliation").iter().any(|name| same(Some(name), faction))
                && object.num("Tech_Level").unwrap_or(0.0) <= player.tech
                && !listed(&player.unlocked_types, object.name())
                && !(story_locks && listed(&player.locked_types, object.name()))
        })
        .map(|object| object.place())
        .collect()
}

/// The base level a slice of a type is judged by (`baseLevelOf`): a station's level for a station or what needs one,
/// the ground's for a ground structure or what needs one; none for others, or a type that costs nothing.
fn base_level_of(object: &Object<'_>, planet: &Planet) -> Option<f64> {
    let positive = |key: &str| object.num(key).unwrap_or(0.0) > 0.0;
    let behaves = |name: &str| object.list("Behavior").iter().any(|behaviour| same(Some(behaviour), Some(name)));
    if !positive("Build_Cost_Credits") {
        return None;
    }
    let level = if planet.space_level.is_nan() { 0.0 } else { planet.space_level };
    if positive("Required_Star_Base_Level") || (behaves("DUMMY_STAR_BASE") && object.num("Base_Level") == Some(1.0)) {
        return Some(if planet.station.is_some() { level } else { 0.0 });
    }
    if positive("Required_Ground_Base_Level") || behaves("DUMMY_GROUND_STRUCTURE") {
        return Some(ground_level(planet, planet.owner.as_deref()));
    }
    None
}

/// A type a slice may unlock, its cost and its chance.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceRow {
    pub kind: usize,
    pub cost: f64,
    pub chance: f64,
}

#[path = "slicer_act.rs"]
mod act;
pub use act::{
    SliceActivation, SliceOutcome, activate_slicer, can_slice, execute_slice, respawn_roll, slice_options, vigilant,
};
