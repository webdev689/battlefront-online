//! A unit's combat modifiers and energy (`land.js`'s `combatFactor`, `addCombatMod`, `dropCombatMod`,
//! `rescaleCombat`, `sightMod`, `LandEnergy`, `energyOf`, `serviceEnergy` and `energyEvery`).
//!
//! The reference gives each unit its side's modifiers too (`sideMods`), but nothing in a land battle adds to them, so
//! they are left out: a side's empty modifiers change no sum.

use js::{max, min};
use tactical::Mod;
use xml::Database;

use crate::unit::LandUnit;
use crate::world::LandWorld;

/// Ticks of the reference's logic a second (`LOGIC_FPS`).
const LOGIC_FPS: f64 = 30.0;

/// What gives a unit a combat modifier, as the reference names its sources: a holder's bonus by the holder's number
/// and the bonus's place among its type's, or the surface under it by its group (`surface:` and the group).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModSource {
    Bonus { holder: u32, place: usize },
    Surface(String),
}

/// What abilities and upgrades multiply of a unit (`mod`), each 1 as spawning gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitMods {
    pub speed: f64,
    pub taken: f64,
    pub delay: f64,
    pub dealt: f64,
    pub energy: f64,
    pub energy_interval: f64,
    pub no_diminish: bool,
}

impl Default for UnitMods {
    fn default() -> Self {
        Self { speed: 1.0, taken: 1.0, delay: 1.0, dealt: 1.0, energy: 1.0, energy_interval: 1.0, no_diminish: false }
    }
}

/// A powered unit's energy (`LandEnergy`): its pool before modifiers, what it refills by, what it holds, and the time
/// gathered toward its next refill and the time between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Energy {
    pub base: f64,
    pub refill: f64,
    pub value: f64,
    pub tick: f64,
    pub every: f64,
}

impl LandUnit {
    /// What its combat modifiers of a kind multiply by (`combatFactor`).
    #[must_use]
    pub fn combat_factor(&self, kind: Mod) -> f64 {
        self.combat_mods.factor(kind, None)
    }

    /// Its energy's pool, with its modifiers (`cap`).
    #[must_use]
    pub fn energy_cap(energy: &Energy, unit: &Self) -> f64 {
        energy.base * unit.combat_factor(Mod::Energy)
    }

    /// Its most health or shields, and what it has, scaled from one factor to the one its modifiers now give
    /// (`rescaleCombat`): adding, what it has rises or falls by the change, to no less than nothing (health no less
    /// than 1 where it had that), unless restored from a save; and it never has more than its most.
    fn rescale(&mut self, kind: Mod, was: f64, adding: bool) {
        let now = self.combat_factor(kind);
        let health = kind == Mod::Health;
        let (most, has) = if health { (self.max_health, self.health) } else { (self.max_shield, self.shield) };
        if now == was || most.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return;
        }
        let next = most / was * now;
        let mut has = has;
        if adding && !self.restoring {
            has = max(if health { min(has, 1.0) } else { 0.0 }, has + next - most);
        }
        if has > next && !self.restoring {
            has = next;
        }
        if health {
            (self.max_health, self.health) = (next, has);
        } else {
            (self.max_shield, self.shield) = (next, has);
        }
    }
}

impl LandWorld {
    /// What a unit's eyes see by (`sightMod`): the weather's change and its sight modifiers.
    #[must_use]
    pub fn sight_mod(&self, database: &Database, unit: &LandUnit) -> f64 {
        self.weather_of(database, unit).sight * unit.combat_factor(Mod::Sight)
    }

    /// Gives a unit a source's modifier in a category (`addCombatMod`). Where it changed, its health or shields are
    /// scaled to the new factor (unless the old was 0), and an energy modifier moves what its energy holds by the
    /// change in its pool, kept within the pool.
    pub fn add_combat_mod(&mut self, database: &Database, id: u32, kind: Mod, key: f64, source: ModSource, value: f64) {
        if kind == Mod::Energy {
            self.energy_of(database, id);
        }
        let Some(unit) = self.unit_mut(id) else { return };
        let cap = match &unit.energy {
            Some(Some(energy)) if kind == Mod::Energy => LandUnit::energy_cap(energy, unit),
            _ => 0.0,
        };
        let was = if matches!(kind, Mod::Health | Mod::Shield) { unit.combat_factor(kind) } else { 0.0 };
        if !unit.combat_mods.set(kind, key, source, value) {
            return;
        }
        if was != 0.0 && !was.is_nan() {
            unit.rescale(kind, was, true);
        }
        if kind == Mod::Energy
            && let Some(Some(energy)) = unit.energy
        {
            let now = LandUnit::energy_cap(&energy, unit);
            let value = min(now, max(0.0, energy.value + now - cap));
            if let Some(Some(energy)) = &mut unit.energy {
                energy.value = value;
            }
        }
    }

    /// Takes every modifier of a source from a unit (`dropCombatMod`). Where it had any, its health and shields are
    /// scaled to the new factors, and its energy kept within its pool.
    pub fn drop_combat_mod(&mut self, id: u32, source: &ModSource) {
        let Some(unit) = self.unit_mut(id) else { return };
        let (health, shield) = (unit.combat_factor(Mod::Health), unit.combat_factor(Mod::Shield));
        if !unit.combat_mods.drop(source.clone()) {
            return;
        }
        unit.rescale(Mod::Health, health, false);
        unit.rescale(Mod::Shield, shield, false);
        if let Some(Some(energy)) = unit.energy {
            let cap = LandUnit::energy_cap(&energy, unit);
            if energy.value > cap
                && let Some(Some(energy)) = &mut unit.energy
            {
                energy.value = cap;
            }
        }
    }

    /// A unit's energy, made the first time it is asked for (`energyOf`): a type `POWERED` among its behaviours, in any
    /// case, has a pool of its `Energy_Capacity` refilled by its `Energy_Refresh_Rate`, starting full; any other none.
    pub fn energy_of(&mut self, database: &Database, id: u32) -> Option<Energy> {
        let every = self.energy_every(database, id);
        let unit = self.unit_mut(id)?;
        if let Some(energy) = unit.energy {
            return energy;
        }
        let kind = database.types.at(unit.object_type);
        let powered = kind.is_some_and(|kind| {
            kind.list("Behavior")
                .iter()
                .chain(&kind.list("LandBehavior"))
                .any(|word| word.eq_ignore_ascii_case("POWERED"))
        });
        let energy = kind.filter(|_| powered).map(|kind| {
            let base = kind.num("Energy_Capacity").unwrap_or(0.0);
            Energy { base, refill: kind.num("Energy_Refresh_Rate").unwrap_or(0.0), value: base, tick: 0.0, every }
        });
        unit.energy = Some(energy);
        energy
    }

    /// The time between a unit's refills (`energyEvery`): the constants' `EnergyRechargeIntervalInSecs` (5) by what
    /// multiplies its interval, a tick of the logic at least.
    fn energy_every(&self, database: &Database, id: u32) -> f64 {
        let interval = database.constants().num("EnergyRechargeIntervalInSecs").unwrap_or(5.0);
        let by = self.unit(id).and_then(|unit| unit.mods).map_or(1.0, |mods| mods.energy_interval);
        max(1.0 / LOGIC_FPS, interval * by)
    }

    /// The step's turn for a unit's energy (`serviceEnergy`): once the time gathered reaches the time between
    /// refills, it refills by its rate times what multiplies it, kept within its pool, or is emptied while unpowered,
    /// and the time between refills is found again.
    pub fn service_energy(&mut self, database: &Database, id: u32, dt: f64) {
        let Some(mut energy) = self.energy_of(database, id) else { return };
        energy.tick += dt;
        if energy.tick.partial_cmp(&energy.every) != Some(std::cmp::Ordering::Less) {
            energy.tick -= energy.every;
            energy.every = self.energy_every(database, id);
            let Some(unit) = self.unit(id) else { return };
            let by = unit.mods.map_or(1.0, |mods| mods.energy);
            let cap = LandUnit::energy_cap(&energy, unit);
            energy.value = if unit.unpowered { 0.0 } else { min(cap, max(0.0, energy.value + energy.refill * by)) };
        }
        if let Some(unit) = self.unit_mut(id) {
            unit.energy = Some(Some(energy));
        }
    }
}
