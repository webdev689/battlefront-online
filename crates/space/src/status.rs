//! The timed changes abilities and hits put on a space unit (`abilities.js`'s `addStatus`), and what its abilities in
//! play and its statuses scale (`refreshMods`).

use xml::Database;

use crate::abilities::{Ability, abilities};
use crate::squad::squadron_abilities;
use crate::unit::Unit;
use crate::unit_parts::Mods;
use crate::world::World;

/// Who put a status on a unit: nobody, a team, or a unit by its number. A unit's new status of the same kind from the
/// same source takes the old one's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusSource {
    None,
    Team(i32),
    Unit(u32),
}

/// A timed change on a unit (`statuses`' rows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Status {
    /// Its kind, as the reference names it: `WEAKEN`, `CONCENTRATE`, `CORRUPT`, `BUZZ`, `TRACTOR`, `ENGINES_OFF` or `ION`.
    pub kind: &'static str,
    pub source: StatusSource,
    /// How long it lasts, and when it ends.
    pub duration: f64,
    pub until: f64,
    /// What it multiplies the unit's speed, the damage it takes and deals, its weapons' delay and its shields'
    /// recharge by.
    pub speed: f64,
    pub damage_taken: f64,
    pub damage_dealt: f64,
    pub weapon_delay: f64,
    pub shield_regen: f64,
    /// The shields it drains and the damage it deals, by the second.
    pub shield_drain: f64,
    pub damage_per_second: f64,
    /// Whether it throws sparks, the player whose damage it deals, and whether it marks the unit for its enemies.
    pub sparks: bool,
    pub owner: Option<i32>,
    pub mark: bool,
}

impl Status {
    /// A status of a kind from a source for so many seconds, which changes nothing until told to.
    #[must_use]
    pub const fn new(kind: &'static str, source: StatusSource, duration: f64) -> Self {
        Self {
            kind,
            source,
            duration,
            until: 0.0,
            speed: 1.0,
            damage_taken: 1.0,
            damage_dealt: 1.0,
            weapon_delay: 1.0,
            shield_regen: 1.0,
            shield_drain: 0.0,
            damage_per_second: 0.0,
            sparks: false,
            owner: None,
            mark: false,
        }
    }
}

/// A unit's abilities as its type gives them, or its squadron's shared ones, in the order of its abilities' states.
#[must_use]
pub fn definitions<'a>(database: &'a Database, unit: &Unit) -> Vec<Ability<'a>> {
    if let Some(wing) = unit.wing.filter(|wing| wing.abilities_of[0].is_some()) {
        return squadron_abilities(database, wing.abilities_of);
    }
    database.types.at(unit.kind).map(|kind| abilities(database, &kind)).unwrap_or_default()
}

/// The number an ability multiplies a modifier by, where it names it.
fn multiplier(definition: &Ability<'_>, name: &str) -> Option<f64> {
    definition.mods.iter().find(|(named, _)| named == name).map(|&(_, value)| value)
}

impl Unit {
    /// Scales again what its abilities in play and its statuses scale (`refreshMods`), its abilities' definitions
    /// given: each active ability's multipliers, a fire rate dividing its weapons' delay (by 0.1 at least), one that
    /// holds it still stopping it, one that turns diminishing off doing so, and a blast that has fired multiplying
    /// the damage it deals; then each status's. It is cloaked while a stealth of its own is on.
    pub fn refresh_mods(&mut self, definitions: &[Ability<'_>]) {
        let mut mods = Mods::default();
        let active = || self.abilities.iter().zip(definitions).filter(|(state, _)| state.active);
        for (state, definition) in active() {
            if definition.no_diminish {
                mods.diminish = false;
            }
            let times = |name: &str| multiplier(definition, name).unwrap_or(1.0);
            mods.weapon_delay *= times("WEAPON_DELAY_MULTIPLIER");
            if let Some(rate) = multiplier(definition, "FIRE_RATE_MULTIPLIER") {
                mods.weapon_delay /= js::max(0.1, rate);
            }
            mods.shield_regen *= times("SHIELD_REGEN_MULTIPLIER");
            mods.shield_interval *= times("SHIELD_REGEN_INTERVAL_MULTIPLIER");
            mods.energy_regen *= times("ENERGY_REGEN_MULTIPLIER");
            mods.energy_interval *= times("ENERGY_REGEN_INTERVAL_MULTIPLIER");
            mods.speed *= times("SPEED_MULTIPLIER");
            mods.damage_taken *= times("TAKE_DAMAGE_MULTIPLIER");
            if definition.immobile {
                mods.speed = 0.0;
            }
            if definition.kind == "BLAST" && state.data.is_some_and(|data| data.fired) {
                mods.damage_dealt *= definition.spec.and_then(|spec| spec.num("Damage_Multiplier")).unwrap_or(5.0);
            }
        }
        for status in &self.statuses {
            mods.speed *= status.speed;
            mods.damage_taken *= status.damage_taken;
            mods.damage_dealt *= status.damage_dealt;
            mods.weapon_delay *= status.weapon_delay;
            mods.shield_regen *= status.shield_regen;
        }
        self.cloaked = active().any(|(_, definition)| definition.kind == "STEALTH");
        self.mods = mods;
    }
}

impl World {
    /// Puts a status on a unit (`addStatus`), none on a dead one: it ends its duration from now, takes the place of
    /// one of the same kind from the same source, and the unit's mods are scaled again.
    pub fn add_status(&mut self, database: &Database, unit: u32, status: Status) {
        let Some(place) = self.place_of(unit).filter(|&place| !self.units[place].dead) else { return };
        let target = &mut self.units[place];
        let same = |old: &Status| old.kind == status.kind && old.source == status.source;
        if let Some(old) = target.statuses.iter().position(same) {
            target.statuses.remove(old);
        }
        target.statuses.push(Status { until: self.time + status.duration, ..status });
        self.refresh_mods(database, place);
    }

    /// Scales again what a unit's abilities and statuses scale, by its place ([`Unit::refresh_mods`]).
    pub(crate) fn refresh_mods(&mut self, database: &Database, place: usize) {
        let definitions = definitions(database, &self.units[place]);
        self.units[place].refresh_mods(&definitions);
    }
}
