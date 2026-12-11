//! A land unit (`land.js`'s `LandUnit`) and a squad of them (`LandSquad`): what the world holds of each so far, and a
//! squad's totals over its members.

use js::{max, min};

/// A land unit. The fields `spawn` gives it from its type and model come with spawning; these are what the world
/// reads of every unit so far.
#[derive(Debug, Clone, PartialEq)]
pub struct LandUnit {
    /// Its number, in the order the world made it.
    pub id: u32,
    /// Its type, by its place among the database's types.
    pub object_type: usize,
    pub side: i32,
    /// The squad it is in, by the squad's number.
    pub squad: Option<u32>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub dead: bool,
    pub health: f64,
    pub max_health: f64,
    pub shield: f64,
    pub max_shield: f64,
    pub hit_radius: f64,
    /// Its range before combat modifiers (`baseRange`); none where it has none.
    pub base_range: Option<f64>,
    /// The name dealt to it, where its type's list gives one.
    pub unit_name: Option<String>,
}

impl LandUnit {
    #[must_use]
    pub const fn new(id: u32, object_type: usize, side: i32) -> Self {
        Self {
            id,
            object_type,
            side,
            squad: None,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            heading: 0.0,
            dead: false,
            health: 0.0,
            max_health: 0.0,
            shield: 0.0,
            max_shield: 0.0,
            hit_radius: 0.0,
            base_range: None,
            unit_name: None,
        }
    }

    /// Its range (`range`); combat modifiers come with their slice.
    #[must_use]
    pub const fn range(&self) -> Option<f64> {
        self.base_range
    }
}

/// A squad, or a company's part of one (`LandSquad`): its type, side and members; the rest comes with the slices
/// that use it.
#[derive(Debug, Clone, PartialEq)]
pub struct LandSquad {
    /// Its number (`id`), from the world's count (`SQUAD_ID`).
    pub id: u32,
    pub object_type: usize,
    pub side: i32,
    /// Its members, by their numbers, in the order they joined.
    pub members: Vec<u32>,
    /// The company it was made in, by the world's count (`COMPANY_ID`).
    pub company: Option<u32>,
    /// Whether its members are still being made (`forming`).
    pub forming: bool,
    /// The health it is counted at least at (`full`).
    pub full: f64,
    /// Where a script put it while it has no members (`scriptPosition`).
    pub script_position: Option<[f64; 3]>,
}

/// A squad's totals over its members, which the world gives it in order.
#[derive(Debug, Clone, Copy)]
pub struct Members<'units> {
    pub squad: &'units LandSquad,
    pub units: &'units [&'units LandUnit],
}

impl LandSquad {
    #[must_use]
    pub const fn new(id: u32, object_type: usize, side: i32) -> Self {
        Self {
            id,
            object_type,
            side,
            members: Vec::new(),
            company: None,
            forming: false,
            full: 0.0,
            script_position: None,
        }
    }

    /// Whether it is gone: no members and none being made (`dead`).
    #[must_use]
    pub const fn dead(&self) -> bool {
        self.members.is_empty() && !self.forming
    }
}

impl Members<'_> {
    fn sum(&self, value: impl Fn(&LandUnit) -> f64) -> f64 {
        self.units.iter().fold(0.0, |sum, unit| sum + value(unit))
    }

    #[must_use]
    pub fn health(&self) -> f64 {
        self.sum(|unit| unit.health)
    }

    /// Its members' most health, its own at least (`maxHealth`).
    #[must_use]
    pub fn max_health(&self) -> f64 {
        let full = if self.squad.full.is_nan() || self.squad.full == 0.0 { 0.0 } else { self.squad.full };
        max(self.sum(|unit| unit.max_health), full)
    }

    /// Its health as a share of the most, from 0 to 1 (`healthFrac`).
    #[must_use]
    pub fn health_share(&self) -> f64 {
        let most = max(self.squad.full, self.sum(|unit| unit.max_health));
        let most = if most.is_nan() || most == 0.0 { 1.0 } else { most };
        max(0.0, min(1.0, self.health() / most))
    }

    #[must_use]
    pub fn shield(&self) -> f64 {
        self.sum(|unit| unit.shield)
    }

    #[must_use]
    pub fn max_shield(&self) -> f64 {
        self.sum(|unit| unit.max_shield)
    }

    /// Its first member's hit radius, 0 for none (`hitRadius`).
    #[must_use]
    pub fn hit_radius(&self) -> f64 {
        self.units
            .first()
            .map_or(0.0, |unit| if unit.hit_radius.is_nan() || unit.hit_radius == 0.0 { 0.0 } else { unit.hit_radius })
    }

    /// Its members' longest range (`maxRange`).
    #[must_use]
    pub fn max_range(&self) -> f64 {
        self.units.iter().fold(0.0, |longest, unit| {
            let range = unit.range().filter(|range| !range.is_nan() && *range != 0.0).unwrap_or(0.0);
            max(longest, range)
        })
    }

    /// Where it is: its first member's place, else where a script put it, else 0 (`x`, `y`, `z`).
    #[must_use]
    pub fn place(&self) -> [f64; 3] {
        if let Some(first) = self.units.first() {
            return [first.x, first.y, first.z];
        }
        let at = self.squad.script_position.unwrap_or([0.0; 3]);
        at.map(|value| if value.is_nan() || value == 0.0 { 0.0 } else { value })
    }

    /// The type its heroes are of: its first member's, else its own (`heroType`).
    #[must_use]
    pub fn hero_type(&self) -> usize {
        self.units.first().map_or(self.squad.object_type, |unit| unit.object_type)
    }
}
