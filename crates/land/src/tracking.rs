//! The damage a unit tracks and what it does to targeting (`land.js`'s `tracksDamage`, `damageTrack`, `trackDamage`,
//! `attackedBy`, `timeToKill`, `sticky` and `rethink`): who hurt it and how fast, how long a target has left, and a
//! unit's look now and then for a better target.

use std::collections::BTreeMap;

use game::Random;
use js::max;
use xml::Database;

use crate::targeting::{Among, GunAim, behaves};
use crate::world::LandWorld;

/// The reference's frames a second (`LOGIC_FPS`), by which first looks and rethinks are timed.
const FRAMES: f64 = 30.0;
/// The length of the time the damage taken is summed over (`P`).
const PERIOD: f64 = 1.0;

/// Who did damage: a squad, or a unit of none (`from.squad || from`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attacker {
    Squad(u32),
    Unit(u32),
}

/// The damage a unit has taken (`dmgTrack`): what it has taken this period (`acc`), at what rate it took it the last
/// (`rate`), when the period ends (`next`), and by whom, decaying each period (`by`).
#[derive(Debug, Clone, PartialEq)]
pub struct DamageTrack {
    pub taken: f64,
    pub rate: f64,
    pub next: f64,
    pub by: BTreeMap<Attacker, f64>,
}

impl DamageTrack {
    /// The periods ended by a time (`damageTrack`): with nothing taken, none remembered, the rate is 0 and the next
    /// end is the first past the time; else each period ended decays what each attacker did by `decay`, forgetting
    /// those it brings to nothing, and the rate is what was taken over it.
    fn catch_up(&mut self, time: f64, decay: impl Fn() -> f64) {
        if time < self.next || time.is_nan() || self.next.is_nan() {
            return;
        }
        if (self.taken == 0.0 || self.taken.is_nan()) && self.by.is_empty() {
            self.rate = 0.0;
            self.next += libm::ceil((time - self.next + 1e-9) / PERIOD) * PERIOD;
            if self.next <= time {
                self.next += PERIOD;
            }
            return;
        }
        let decay = decay();
        while time >= self.next {
            self.next += PERIOD;
            self.by.retain(|_, done| {
                *done -= decay;
                *done > 0.0
            });
            self.rate = self.taken / PERIOD;
            self.taken = 0.0;
        }
    }
}

impl LandWorld {
    /// A unit's damage track brought up to now, where it has one.
    fn catch_up(&mut self, database: &Database, unit: u32) -> Option<&DamageTrack> {
        let time = self.time;
        let step = database.constants().num("AI_SpaceThreatDecayStep").unwrap_or(0.05);
        let found = self.unit_mut(unit)?;
        let most = found.max_health + if found.max_shield.is_nan() { 0.0 } else { found.max_shield };
        let track = found.damage_track.as_mut()?;
        track.catch_up(time, || most * step);
        Some(track)
    }

    /// Damage taken, by an attacker or none (`trackDamage`): kept where the unit's type tracks damage
    /// (`DAMAGE_TRACKING`), its first period ending within a second, at a frame drawn from the stream; an attacker
    /// that is another unit, not dead, of a type, is remembered by its squad, or itself where it has none.
    pub fn track_damage(
        &mut self,
        database: &Database,
        random: &mut Random,
        unit: u32,
        damage: f64,
        from: Option<u32>,
    ) {
        let Some(found) = self.unit(unit) else { return };
        if damage.is_nan() || damage <= 0.0 || !behaves(database, found.object_type, "DAMAGE_TRACKING") {
            return;
        }
        let attacker = from.and_then(|from| self.unit(from)).filter(|attacker| {
            attacker.id != unit && database.types.at(attacker.object_type).is_some() && !attacker.dead
        });
        let attacker = attacker.map(|attacker| attacker.squad.map_or(Attacker::Unit(attacker.id), Attacker::Squad));
        if self.catch_up(database, unit).is_none() {
            let next = self.time + libm::floor(random.draw() * FRAMES) / FRAMES;
            if let Some(found) = self.unit_mut(unit) {
                found.damage_track = Some(DamageTrack { taken: 0.0, rate: 0.0, next, by: BTreeMap::new() });
            }
        }
        let Some(track) = self.unit_mut(unit).and_then(|found| found.damage_track.as_mut()) else { return };
        track.taken += damage;
        if let Some(attacker) = attacker {
            let done = track.by.get(&attacker).copied().unwrap_or(0.0);
            track.by.insert(attacker, if done == 0.0 || done.is_nan() { damage } else { done + damage });
        }
    }

    /// Whether an attacker has done a unit damage it still remembers (`attackedBy`).
    pub fn attacked_by(&mut self, database: &Database, unit: u32, attacker: Attacker) -> bool {
        self.catch_up(database, unit).and_then(|track| track.by.get(&attacker)).is_some_and(|&done| done > 0.0)
    }

    /// How long a unit has left at the rate it is being hurt (`timeToKill`): its health and shields over the rate;
    /// 1e18 where it is not being hurt.
    pub fn time_to_kill(&mut self, database: &Database, unit: u32) -> f64 {
        let Some(rate) = self.catch_up(database, unit).map(|track| track.rate).filter(|&rate| rate > 0.0) else {
            return 1e18;
        };
        let Some(found) = self.unit(unit) else { return 1e18 };
        let shield = if found.shield.is_nan() { 0.0 } else { found.shield };
        (max(0.0, found.health) + shield) / rate
    }

    /// Whether a unit keeps its target as near death (`sticky`): the time its squad's live members that track damage,
    /// or the target alone, have left, at most the unit's stickiness, else its squad's type's or its own
    /// `Targeting_Stickiness_Time_Threshold` (0); never where none tracks damage.
    pub fn sticky(&mut self, database: &Database, unit: u32, target: u32) -> bool {
        let Some(found) = self.unit(target) else { return false };
        let squad = found.squad.and_then(|id| self.squads.iter().find(|squad| squad.id == id));
        let list =
            squad.filter(|squad| squad.members.len() > 1).map_or_else(|| vec![target], |squad| squad.members.clone());
        let (mut left, mut any) = (0.0, false);
        for member in list {
            if self.unit(member).is_some_and(|member| !member.dead && member.damage_track.is_some()) {
                any = true;
                left += self.time_to_kill(database, member);
            }
        }
        if !any {
            return false;
        }
        let Some(shooter) = self.unit(unit) else { return false };
        let threshold = match shooter.stickiness {
            Some(stickiness) if stickiness >= 0.0 => stickiness,
            _ => {
                let squad = shooter.squad.and_then(|id| self.squads.iter().find(|squad| squad.id == id));
                let squad_type = squad.map(|squad| squad.object_type).filter(|&kind| database.types.at(kind).is_some());
                let owner = squad_type.filter(|&kind| kind != shooter.object_type).unwrap_or(shooter.object_type);
                database.types.at(owner).and_then(|kind| kind.num("Targeting_Stickiness_Time_Threshold")).unwrap_or(0.0)
            }
        };
        left <= threshold
    }

    /// A unit's target, looked at again now and then (`rethink`): the first time, and until a second and a half
    /// drawn from the stream has passed, kept; then, a new time drawn, kept where it is of the first rank or near
    /// death, else the foe nearest now where that is another it would sooner shoot.
    pub fn rethink(
        &mut self,
        database: &Database,
        random: &mut Random,
        unit: u32,
        target: u32,
        reach: f64,
        gun: Option<&GunAim>,
    ) -> u32 {
        let time = self.time;
        let Some(found) = self.unit_mut(unit) else { return target };
        let next = |random: &mut Random| time + (30.0 + libm::floor(random.draw() * 16.0)) / FRAMES;
        match found.rethink_at {
            None => {
                found.rethink_at = Some(next(random));
                return target;
            }
            Some(at) if time < at => return target,
            Some(_) => found.rethink_at = Some(next(random)),
        }
        let (Some(shooter), Some(current)) = (self.unit(unit), self.unit(target)) else { return target };
        if Self::priority_for(database, self.set_of(database, shooter), current) == 1.0
            || self.sticky(database, unit, target)
        {
            return target;
        }
        let Some(nearest) = self.nearest_foe(database, unit, Among::All, reach, gun) else { return target };
        let (Some(shooter), Some(new), Some(current)) = (self.unit(unit), self.unit(nearest), self.unit(target)) else {
            return target;
        };
        if nearest != target && self.beats(database, shooter, new, current, gun) { nearest } else { target }
    }
}
