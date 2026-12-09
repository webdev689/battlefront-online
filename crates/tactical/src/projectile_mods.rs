//! Projectile combat mods (`projectilemods.js`): a hit by some projectiles puts a timed change on the unit it
//! strikes (its damage, speed, sight and the like), refreshed by each further hit of the same kind and taken off
//! when its time is up.

use std::collections::BTreeMap;

use xml::{Database, Object};

use crate::Mod;
use crate::flight::above;

/// The first stacking category of projectiles' mods, above any an ability names.
const FIRST_KEY: f64 = 1_000_000.0;

/// What a projectile's hit puts on a unit.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileMod {
    /// The projectile type it comes from, by its place in the database's types.
    pub projectile: usize,
    pub kind: Mod,
    pub value: f64,
    /// How long it lasts, in seconds.
    pub duration: f64,
    /// Its stacking category: one of its own for each kind of projectile, in the order the room first meets them.
    pub key: f64,
    /// The type shown on the unit while it lasts, and its models in space and on land.
    pub effect: String,
    pub space_effect: String,
    pub land_effect: String,
    categories: Vec<String>,
}

fn kind_of(name: &str) -> Option<Mod> {
    Some(match name {
        "COMBAT_MOD_DEFENSE" => Mod::Defense,
        "COMBAT_MOD_DAMAGE" => Mod::Damage,
        "COMBAT_MOD_HEALTH" => Mod::Health,
        "COMBAT_MOD_SHIELD" => Mod::Shield,
        "COMBAT_MOD_ENERGY" => Mod::Energy,
        "COMBAT_MOD_SPEED" => Mod::Speed,
        "COMBAT_MOD_FIRE_RATE" => Mod::FireRate,
        "COMBAT_MOD_SIGHT" => Mod::Sight,
        "COMBAT_MOD_FIRE_RANGE" | "COMBAT_MOD_RANGE" => Mod::Range,
        _ => return None,
    })
}

/// A unit a projectile strikes: how the room names it, whether it is dead, and its type.
#[derive(Debug, Clone, Copy)]
pub struct Struck<'a, 'b, U> {
    pub unit: U,
    pub dead: bool,
    pub kind: &'b Object<'a>,
}

/// A change on a unit, and when it ends.
#[derive(Debug, Clone, PartialEq)]
struct Live<U> {
    unit: U,
    made: usize,
    until: f64,
}

/// A battle's projectile mods (`ProjectileMods`): each kind of projectile's, made when first met, and those on units
/// now.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileMods<U> {
    /// By the place of each projectile type met: its mod's place among those made, if it has one.
    met: BTreeMap<usize, Option<usize>>,
    made: Vec<ProjectileMod>,
    live: Vec<Live<U>>,
}

impl<U> Default for ProjectileMods<U> {
    fn default() -> Self {
        Self { met: BTreeMap::new(), made: Vec::new(), live: Vec::new() }
    }
}

impl<U: Copy + PartialEq> ProjectileMods<U> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A projectile's mod (`projectileMod`): a known kind, lasting above 0 seconds, by a value not 0; none otherwise.
    pub fn of(&mut self, database: &Database, projectile: &Object<'_>) -> Option<&ProjectileMod> {
        let place = *self.met.entry(projectile.place()).or_insert_with(|| {
            let made = read(database, projectile, FIRST_KEY + (self.made.len() + 1) as f64)?;
            self.made.push(made);
            Some(self.made.len() - 1)
        });
        place.map(|place| &self.made[place])
    }

    /// Puts a projectile's mod on the unit it struck (`apply`), unless the unit is dead or of no category the mod
    /// names: its mod and whether it is new on the unit, or only made to last longer.
    pub fn apply(
        &mut self,
        time: f64,
        database: &Database,
        projectile: &Object<'_>,
        struck: Struck<'_, '_, U>,
    ) -> Option<(&ProjectileMod, bool)> {
        self.of(database, projectile)?;
        let made = self.met[&projectile.place()]?;
        let found = &self.made[made];
        if struck.dead {
            return None;
        }
        if !found.categories.is_empty() {
            let own = database.categories(struck.kind);
            if !found.categories.iter().any(|category| own.contains(category)) {
                return None;
            }
        }
        let until = time + found.duration;
        let held = self.live.iter_mut().find(|live| live.unit == struck.unit && live.made == made);
        let fresh = held.is_none();
        match held {
            Some(live) => live.until = until,
            None => self.live.push(Live { unit: struck.unit, made, until }),
        }
        Some((&self.made[made], fresh))
    }

    /// Takes off the mods whose time is up (`tick`): each, with its unit, in the order put on. Those on dead units
    /// go without being given back.
    pub fn tick(&mut self, time: f64, dead: impl Fn(U) -> bool) -> Vec<(U, &ProjectileMod)> {
        let mut ended = Vec::new();
        self.live.retain(|live| {
            if dead(live.unit) {
                return false;
            }
            if time >= live.until {
                ended.push((live.unit, live.made));
                return false;
            }
            true
        });
        ended.into_iter().map(|(unit, made)| (unit, &self.made[made])).collect()
    }
}

/// A projectile's mod as its type gives it, with its stacking category.
fn read(database: &Database, projectile: &Object<'_>, key: f64) -> Option<ProjectileMod> {
    let kind = kind_of(&projectile.str("Projectile_Combat_Mod").to_uppercase())?;
    let duration = projectile.num("Projectile_Combat_Mod_Duration").unwrap_or(0.0);
    let value = projectile.num("Projectile_Combat_Mod_Value").unwrap_or(0.0);
    if !above(duration, 0.0) || value == 0.0 {
        return None;
    }
    let effect = projectile.str("Projectile_Combat_Mod_Effect").to_owned();
    let shown = (!effect.is_empty()).then(|| database.object_type(&effect)).flatten();
    let model = |first: &str, second: &str| {
        shown.map_or(String::new(), |shown| {
            let model = shown.str(first);
            if model.is_empty() { shown.str(second) } else { model }.to_owned()
        })
    };
    Some(ProjectileMod {
        projectile: projectile.place(),
        kind,
        value,
        duration,
        key,
        space_effect: model("Space_Model_Name", "Land_Model_Name"),
        land_effect: model("Land_Model_Name", "Space_Model_Name"),
        effect,
        categories: projectile.list("Projectile_Combat_Mod_Category_Mask").into_iter().map(str::to_uppercase).collect(),
    })
}
