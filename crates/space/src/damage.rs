//! Damage to a space unit (`sim.js`'s `applyDamage` and `destroyHardpoint`): what diminishes or scales a hit, the
//! mods a projectile's hit puts on, then the shields, a powered unit's energy and the hull or the hardpoint struck,
//! killing what falls, and the abilities and statuses that go with them. The reference's effects, sounds and voices
//! are the client's. A unit's cover while it jumps or retreats, the defense a reinforcement lacks as it arrives, Space
//! Battlefront's hook on hits and the parts a model shows damaged come with their slices.

use tactical::{Struck, normal_damage};
use xml::Database;

use crate::events::Event;
use crate::fields::in_ion_storm;
use crate::numbers::{STEPS_PER_SECOND, truthy};
use crate::status::{Status, StatusSource};
use crate::unit::Unit;
use crate::unit_parts::{Hurt, ModSource};
use crate::unit_type::number_or;
use crate::world::World;

/// How often, in steps, the step fades who has hurt a unit (`ATTACKER_DECAY_FRAMES`).
const ATTACKER_DECAY_STEPS: u16 = 150;
/// Records of who hurt a unit beyond which they are all forgotten.
const HURT_RECORDS: usize = 12;
/// Seconds between a team's alerts that its base is under attack.
const BASE_ALERT_SECONDS: f64 = 30.0;

/// What a hit is and who made it (`applyDamage`'s options).
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub damage_type: String,
    /// The hardpoint struck, by its unit's number and its place on it.
    pub hardpoint: Option<(u32, usize)>,
    /// The player whose fire it is, the unit that fired it and the projectile's type by its place.
    pub attacker: Option<i32>,
    pub from: Option<u32>,
    pub projectile: Option<usize>,
    /// Whether it may strike the shields and the hull.
    pub shields: bool,
    pub hull: bool,
    /// Whether a script deals it, which passes through invulnerability.
    pub script: bool,
}

impl Default for Hit {
    fn default() -> Self {
        Self {
            damage_type: String::new(),
            hardpoint: None,
            attacker: None,
            from: None,
            projectile: None,
            shields: true,
            hull: true,
            script: false,
        }
    }
}

/// The share of a unit's shield generators standing (`shieldGenerators`): those alive or that cannot fall, 1 where it
/// has none.
pub(crate) fn shield_generators(unit: &Unit) -> f64 {
    let generators = unit.hardpoints.iter().filter(|hardpoint| hardpoint.kind == "HARD_POINT_SHIELD_GENERATOR");
    let (count, up) = generators.fold((0.0, 0.0), |(count, up), hardpoint| {
        (count + 1.0, if hardpoint.alive || !hardpoint.destroyable { up + 1.0 } else { up })
    });
    if count > 0.0 { up / count } else { 1.0 }
}

impl Unit {
    /// Whether its engines run (`engineAlive`): any engine hardpoint standing, or none at all.
    #[must_use]
    pub fn engine_alive(&self) -> bool {
        let engines = || self.hardpoints.iter().filter(|hardpoint| hardpoint.kind == "HARD_POINT_ENGINE");
        engines().next().is_none() || engines().any(|hardpoint| hardpoint.alive)
    }
}

/// A station's level as its hardpoints leave it (`stationLevel`): its base level, less a share for each that can
/// fall and has; 0 once all have; its base level where it has none or fewer than its base level.
fn station_level(unit: &Unit, base: f64) -> f64 {
    let destroyable = unit.hardpoints.iter().filter(|hardpoint| hardpoint.destroyable);
    let (total, gone) = destroyable
        .fold((0.0, 0.0), |(total, gone), hardpoint| (total + 1.0, if hardpoint.alive { gone } else { gone + 1.0 }));
    if total == 0.0 || base > total {
        return base;
    }
    if gone >= total {
        return 0.0;
    }
    js::max(0.0, js::min(base, base - (gone * base / total).trunc()))
}

/// When the step next fades who has hurt a unit (`nextAttackerDecay`): every 5 seconds, each unit at its own phase
/// by its number, after now.
fn next_attacker_decay(id: u32, time: f64) -> f64 {
    let period = f64::from(ATTACKER_DECAY_STEPS) / STEPS_PER_SECOND;
    // `id | 0`: a number past 32-bit signed integers wraps below 0.
    let wrapped = if id >= 1 << 31 { i64::from(id) - (1_i64 << 32) } else { i64::from(id) };
    let phase =
        u16::try_from(wrapped.abs() % i64::from(ATTACKER_DECAY_STEPS)).map_or(0.0, f64::from) / STEPS_PER_SECOND;
    let next = phase + ((time - phase) / period).ceil() * period;
    if next > time { next } else { next + period }
}

impl World {
    /// Deals damage to a unit (`damage` and `applyDamage`). A dead unit, one out of the battle and an invulnerable
    /// one a script does not hit take none. A normal hit from a unit whose hits diminish is worth less soon after
    /// another; the target's own scaling and defense, and the attacker's damage adjustment against another, scale it.
    /// Up shields take it first, by the damage type against their armour, and fall at 0 for a while; a hit while they
    /// are down holds them down longer. A projectile that drains energy then takes it from a powered unit's energy.
    /// The rest strikes the hull, or the hardpoint struck where it routes to one that can fall; a unit falls at 0
    /// health, or with its last hardpoint where it dies with them.
    pub fn damage(&mut self, database: &Database, target: u32, amount: f64, hit: &Hit) {
        let Some(place) = self.place_of(target) else { return };
        let unit = &self.units[place];
        if unit.dead || unit.in_jump() || unit.limbo || (unit.invulnerable && !hit.script) {
            return;
        }
        let (owner, kind) = (unit.player, unit.kind);
        let mut amount = amount;
        if let Some(state) = self.retreat_state.as_ref().filter(|state| state.list.contains(&target)) {
            if state.phase == tactical::Phase::Flight {
                return;
            }
            amount *= state.damage(database, self.player(owner).map_or("", |player| &player.faction_name));
        }
        let projectile = hit.projectile.and_then(|projectile| database.types.at(projectile));
        let from = hit.from.and_then(|from| self.place_of(from));
        // One let go strikes as the reference's, which keeps it as it went.
        let diminishes = match from {
            Some(from) => self.units[from].mods.diminish,
            None => hit.from.is_some_and(|from| !self.plain_hitters_gone.contains(&from)),
        };
        if let Some(projectile) = &projectile
            && diminishes
            && normal_damage(projectile)
        {
            amount *= self.diminishing.hit(&mut self.units[place].last_normal_hit, self.time);
        }
        let damage_taken = self.units[place].mods.damage_taken;
        amount *= damage_taken * self.defense_of(place);
        if let Some(projectile) = &projectile {
            let unit_type = database.types.at(kind);
            let struck = unit_type.as_ref().map(|unit_type| Struck { unit: target, dead: false, kind: unit_type });
            let applied = struck.and_then(|struck| self.projectile_mods.apply(self.time, database, projectile, struck));
            if let Some((made, _)) = applied {
                let source = ModSource::Projectile(projectile.place());
                let (made_kind, key, value) = (made.kind, made.key, made.value);
                let adjust = self.player(owner).and_then(|player| player.adjust);
                let unit = &mut self.units[place];
                if unit.combat_mods.set(made_kind, key, source, value)
                    && let Some(unit_type) = &unit_type
                {
                    unit.apply_bonuses(unit_type, adjust);
                }
            }
        }
        let by = hit.attacker.and_then(|attacker| self.player(attacker)).filter(|player| player.id != owner);
        if let Some(adjust) = by.and_then(|player| player.adjust) {
            amount *= adjust.damage;
        }
        if amount <= 0.0 {
            return;
        }
        self.mark_hit(place, from, amount);
        self.alert_base(place);
        let Some(amount) = self.strike_shields(database, place, amount, hit) else { return };
        let Some(amount) = self.drain_energy(database, place, amount, hit) else { return };
        if hit.hull {
            self.strike_hull(database, place, amount, hit);
        }
    }

    /// Notes a hit on a unit: the damage it is taking, who dealt it, and when.
    fn mark_hit(&mut self, place: usize, from: Option<usize>, amount: f64) {
        let time = self.time;
        let from = from.filter(|&from| !self.units[from].dead).map(|from| self.units[from].id);
        let unit = &mut self.units[place];
        // `damageRate`: what it was taking, faded since.
        let rate = if truthy(unit.loss_rate) { unit.loss_rate * libm::exp(-(time - unit.loss_at) / 2.0) } else { 0.0 };
        unit.loss_rate = rate + amount / 2.0;
        unit.loss_at = time;
        if let Some(from) = from {
            if let Some(record) = unit.hurt_by.iter_mut().find(|record| record.from == from) {
                record.value = record.value * libm::exp(-(time - record.at) / 6.0) + amount;
                record.at = time;
                record.tracked += amount;
            } else {
                if unit.hurt_by.len() > HURT_RECORDS {
                    unit.hurt_by.clear();
                }
                unit.hurt_by.push(Hurt { from, value: amount, at: time, tracked: amount });
            }
            if unit.hurt_by_next.is_none() {
                unit.hurt_by_next = Some(next_attacker_decay(unit.id, time));
            }
        }
        unit.last_hit_time = time;
    }

    /// Tells a team with a human player that its station is under attack, at most once in 30 seconds.
    fn alert_base(&mut self, place: usize) {
        let unit = &self.units[place];
        let team = self.player(unit.player).map_or(-1, |player| player.team);
        let human = self.team(team).is_some_and(|team| {
            team.players.iter().any(|&player| self.player(player).is_some_and(|player| player.human))
        });
        let last = self.base_alerts.iter().position(|&(alerted, _)| alerted == team);
        let since = self.time - last.map_or(-99.0, |last| self.base_alerts[last].1);
        if !unit.is_station || !human || since <= BASE_ALERT_SECONDS {
            return;
        }
        let event = Event::BaseAttacked { unit: unit.id };
        match last {
            Some(last) => self.base_alerts[last].1 = self.time,
            None => self.base_alerts.push((team, self.time)),
        }
        self.events.push(event);
    }

    /// A hit on a unit's shields: what passes them, none where they took it all. All passes shields an ion storm holds,
    /// and switches off the unit's defence where it is in play.
    fn strike_shields(&mut self, database: &Database, place: usize, amount: f64, hit: &Hit) -> Option<f64> {
        let constants = database.constants();
        let disable = number_or(&constants, "Depleted_Shield_Disable_Time", 5.0);
        let unit = &mut self.units[place];
        if !hit.shields || unit.max_shield.is_nan() || unit.max_shield <= 0.0 {
            return Some(amount);
        }
        if in_ion_storm(database, self.time, unit) {
            let id = unit.id;
            if self.is_active(database, place, "DEFEND") {
                // The answer goes nowhere, as the reference's does.
                let _ = self.use_ability(database, id, "DEFEND", false, None);
            }
            return Some(amount);
        }
        if unit.shield_down_timer > 0.0 {
            let increment = number_or(&constants, "Depleted_Shield_Damage_Increment", 0.25);
            let increment = (STEPS_PER_SECOND * increment).trunc() / STEPS_PER_SECOND;
            if increment > 0.0 {
                unit.shield_down_timer = js::min(disable, unit.shield_down_timer + increment);
            }
            return Some(amount);
        }
        if unit.shield.is_nan() || unit.shield <= 0.0 {
            return Some(amount);
        }
        let factor = database.damage_mod(&hit.damage_type, &unit.shield_armor);
        let dealt = amount * factor;
        let taken = js::min(dealt, unit.shield);
        unit.shield -= taken;
        if unit.shield <= 0.0 {
            unit.shield = 0.0;
            unit.shield_down_timer = disable;
            self.switch_off(database, place, &["DEFEND"]);
        }
        if factor.is_nan() || factor <= 0.0 || dealt <= taken {
            return None;
        }
        Some((dealt - taken) / factor)
    }

    /// A hit on a powered unit's energy, by a projectile that drains it: what is left over, none where it took all.
    fn drain_energy(&mut self, database: &Database, place: usize, amount: f64, hit: &Hit) -> Option<f64> {
        let projectile = hit.projectile.and_then(|projectile| database.types.at(projectile));
        let drains =
            projectile.is_some_and(|projectile| projectile.bool("Projectile_Does_Energy_Damage") == Some(true));
        let unit = &mut self.units[place];
        let armor = &unit.shield_armor;
        let Some(energy) = unit.energy.as_mut().filter(|energy| drains && energy.value > 0.0) else {
            return Some(amount);
        };
        let factor = database.damage_mod(&hit.damage_type, armor);
        let factor = if truthy(factor) { factor } else { 1.0 };
        let dealt = amount * factor;
        let drained = js::min(energy.value, dealt);
        energy.value -= drained;
        let id = unit.id;
        let stops = projectile.filter(|projectile| {
            drained > 0.0 && projectile.bool("Projectile_Disables_Engines_When_Power_Drained") == Some(true)
        });
        let seconds =
            stops.map_or(0.0, |projectile| number_or(&projectile, "Projectile_Disable_Engines_Duration", 0.0));
        if seconds > 0.0 {
            self.add_status(
                database,
                id,
                Status { speed: 0.0, ..Status::new("ENGINES_OFF", StatusSource::None, seconds) },
            );
        }
        if dealt <= drained {
            return None;
        }
        Some((dealt - drained) / factor)
    }

    /// A hit on a unit's hull, or on the hardpoint struck where it routes to one that can fall.
    fn strike_hull(&mut self, database: &Database, place: usize, amount: f64, hit: &Hit) {
        let unit = &mut self.units[place];
        let (id, dies_with_hardpoints) = (unit.id, unit.hardpoints_kill);
        let dealt = amount * database.damage_mod(&hit.damage_type, &unit.armor);
        let struck = hit.hardpoint.filter(|&(owner, _)| owner == id).and_then(|(_, at)| unit.hardpoints.get(at));
        let part = struck.and_then(|hardpoint| hardpoint.route).filter(|&route| unit.hardpoints[route].destroyable);
        let Some(part) = part else {
            unit.health -= dealt;
            if unit.health <= 0.0 {
                self.kill(database, id, hit.attacker);
            }
            return;
        };
        let hardpoint = &mut unit.hardpoints[part];
        if !hardpoint.alive {
            return;
        }
        hardpoint.health -= dealt;
        if hardpoint.health > 0.0 || hardpoint.health.is_nan() {
            return;
        }
        self.destroy_hardpoint(database, place, part);
        let unit = &mut self.units[place];
        if dies_with_hardpoints && !unit.hardpoints.iter().any(|hardpoint| hardpoint.destroyable && hardpoint.alive) {
            unit.health = 0.0;
            self.kill(database, id, hit.attacker);
        }
    }

    /// A hardpoint falls (`destroyHardpoint`): a unit whose last engine falls stops its boosts and spoilers, one whose
    /// gravity well falls stops interdicting, one whose last shield generator falls loses its shields, held down, and a
    /// station whose level falls with it says so.
    pub(crate) fn destroy_hardpoint(&mut self, database: &Database, place: usize, hardpoint: usize) {
        let disable = number_or(&database.constants(), "Depleted_Shield_Disable_Time", 5.0);
        let base = database.types.at(self.units[place].kind).map_or(0.0, |kind| number_or(&kind, "Base_Level", 0.0));
        let unit = &mut self.units[place];
        let fallen = &mut unit.hardpoints[hardpoint];
        fallen.alive = false;
        fallen.health = 0.0;
        let kind = fallen.kind.clone();
        if kind == "HARD_POINT_ENGINE" && !unit.engine_alive() {
            self.switch_off(database, place, &["TURBO", "SPOILER_LOCK"]);
        }
        if kind == "HARD_POINT_GRAVITY_WELL" {
            self.switch_off(database, place, &["INTERDICT"]);
        }
        let unit = &mut self.units[place];
        if kind == "HARD_POINT_SHIELD_GENERATOR" && shield_generators(unit) == 0.0 {
            unit.shield = 0.0;
            if unit.shield_down_timer.is_nan() || unit.shield_down_timer <= 0.0 {
                unit.shield_down_timer = disable;
            }
        }
        if unit.is_station {
            let level = station_level(unit, base);
            if unit.station_level.unwrap_or(base) != level {
                unit.station_level = Some(level);
                self.events.push(Event::StationLevelLost { unit: unit.id, level });
            }
        }
    }
}
