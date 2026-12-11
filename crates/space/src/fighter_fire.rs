//! A fighter's firing once it has flown (`sim.js`'s `fireFighterWeapons`, `pulseDone`, `updateFighterHardpoints`,
//! `fireFighter` and `nearestOf`): its own weapon's pulses at what it was set to fire at as it decided, or, with no
//! weapon of its own, its hardpoints'. A fighter breaking off (Space Battlefront's), a target that is a free point
//! (direct control) and its model's muzzles come with their slices; its sounds are the client's.

use tactical::{ModeAbility, mode_allows, mode_delay, recharge_delay};
use xml::Database;

use crate::fighter_flight::wrap_angle;
use crate::hardpoint_aim::restricted;
use crate::launch::{Firing, Gun, Launched, Shooter};
use crate::numbers::{STEPS_PER_SECOND, or_zero, rand};
use crate::squad_pick::fire_cone;
use crate::status::definitions;
use crate::weapons::{can_shoot, own_weapon_mut};
use crate::world::World;

/// Where a fighter fires its own weapon from, ahead, to the left and up of it, until muzzles come with models.
const MUZZLE: [f64; 3] = [8.0, 0.0, 0.0];

/// The squared distance between two points.
fn apart(one: [f64; 3], other: [f64; 3]) -> f64 {
    (one[0] - other[0]) * (one[0] - other[0])
        + (one[1] - other[1]) * (one[1] - other[1])
        + (one[2] - other[2]) * (one[2] - other[2])
}

impl World {
    /// Each fighter that flew fires where it is still live, in the order they flew (the end of `moveFighters`).
    pub(crate) fn fire_fighters(&mut self, database: &Database, flown: &[usize], dt: f64) {
        for &place in flown {
            if !self.units[place].dead {
                self.fire_fighter_weapons(database, place, dt);
            }
        }
    }

    /// The live fighter of a squadron nearest a point (`nearestOf`), the first of those as near.
    fn nearest_of(&self, squad: u32, from: [f64; 3]) -> Option<usize> {
        let fighters = self.squad(squad).map_or(&[][..], |squad| &squad.fighters);
        let mut nearest = (None, f64::INFINITY);
        for place in fighters.iter().filter_map(|&id| self.place_of(id)) {
            let fighter = &self.units[place];
            let distance = apart([fighter.x, fighter.y, fighter.z], from);
            if !fighter.dead && distance < nearest.1 {
                nearest = (Some(place), distance);
            }
        }
        nearest.0
    }

    /// What a fighter set on a unit or squadron fires at: the unit, or the squadron's live fighter nearest it.
    fn near_of(&self, at: u32, place: usize) -> Option<usize> {
        let unit = &self.units[place];
        if self.squad(at).is_some() { self.nearest_of(at, [unit.x, unit.y, unit.z]) } else { self.place_of(at) }
    }

    /// Whether what a fighter was set to fire at is no longer there to fire at: a dead unit, or a squadron dead or
    /// with no fighters.
    fn spent(&self, at: u32) -> bool {
        match (self.unit(at), self.squad(at)) {
            (Some(unit), _) => unit.dead,
            (None, Some(squad)) => squad.dead || squad.fighters.is_empty(),
            (None, None) => true,
        }
    }

    /// A fighter fires (`fireFighterWeapons`) at what it was set to fire at as it decided, which it then forgets;
    /// nothing while cloaked. With no weapon of its own, its hardpoints fire. Its own weapon fires its pulses a
    /// delay apart: between volleys it recharges, then, with the energy, fires where the unit, or the squadron's live
    /// fighter nearest it, is within the weapon's reach to that one's edge; the volley ends there where the first
    /// pulse does not launch. A later pulse at a unit now dead or a squadron now dead or empty ends the volley, and
    /// one the fighter has not the energy for, or that does not launch, waits for its next turn.
    fn fire_fighter_weapons(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &mut self.units[place];
        let Some(wing) = &mut unit.wing else { return };
        let fire_at = wing.flight.fire_at.take();
        if unit.cloaked {
            return;
        }
        let Some(weapon) = own_weapon_mut(unit) else {
            if self.units[place].has_weapons {
                let target = fire_at.and_then(|at| self.near_of(at, place));
                self.fire_fighter_hardpoints(database, place, dt, target);
            }
            return;
        };
        if weapon.pulses_left > 0.0 {
            weapon.pulse_timer -= dt;
            if weapon.pulse_timer > 0.0 {
                return;
            }
            let Some(at) = fire_at.filter(|&at| !self.spent(at)) else {
                if let Some(weapon) = own_weapon_mut(&mut self.units[place]) {
                    weapon.pulses_left = 0.0;
                }
                return;
            };
            let unit = &self.units[place];
            if unit.own_weapon().is_some_and(|weapon| can_shoot(unit, weapon)) && self.fire_fighter(database, place, at)
            {
                self.pulse_done(place);
            }
            return;
        }
        weapon.cooldown -= dt;
        let Some(at) = fire_at.filter(|_| weapon.cooldown <= 0.0 || weapon.cooldown.is_nan()) else { return };
        let Some(near) = self.near_of(at, place) else { return };
        let (unit, other) = (&self.units[place], &self.units[near]);
        let Some(weapon) = unit.own_weapon() else { return };
        let (dx, dy) = (other.x - unit.x, other.y - unit.y);
        let reach = weapon.range + other.hit_radius;
        if dx * dx + dy * dy > reach * reach || !can_shoot(unit, weapon) {
            return;
        }
        if let Some(weapon) = own_weapon_mut(&mut self.units[place]) {
            weapon.pulses_left = weapon.pulses;
        }
        if self.fire_fighter(database, place, at) {
            self.pulse_done(place);
        } else if let Some(weapon) = own_weapon_mut(&mut self.units[place]) {
            weapon.pulses_left = 0.0;
        }
    }

    /// A pulse of a fighter's own weapon fired (`pulseDone`): the next one a delay on, or, the volley over, the
    /// weapon recharges, a whole number of steps up to ten more, the longer for its mods and the shorter for its
    /// fire rate bonus.
    fn pulse_done(&mut self, place: usize) {
        let Some(weapon) = own_weapon_mut(&mut self.units[place]) else { return };
        weapon.pulses_left -= 1.0;
        if weapon.pulses_left > 0.0 {
            weapon.pulse_timer = weapon.pulse_delay;
            return;
        }
        let steps = (self.random.draw() * 11.0).floor();
        let unit = &mut self.units[place];
        let (mods, bonus) = (unit.mods, unit.bonus);
        let Some(weapon) = own_weapon_mut(unit) else { return };
        weapon.cooldown = (weapon.recharge + steps / STEPS_PER_SECOND) * mods.weapon_delay / bonus.fire_rate;
    }

    /// One pulse of a fighter's own weapon (`fireFighter`) from its muzzle at a unit, or at the squadron's live
    /// fighter nearest the muzzle: at the hardpoint its squadron aims at where the unit is the squadron's target and
    /// that hardpoint lives; straight ahead where its type fires so, else only where its aim is within its turret's
    /// cone. Launched, it pays the shot's energy (`spendShot`). Whether it launched.
    fn fire_fighter(&mut self, database: &Database, place: usize, at: u32) -> bool {
        let unit = &self.units[place];
        let (cos, sin) = (libm::cos(unit.heading), libm::sin(unit.heading));
        let pitch = or_zero(unit.pitch);
        let [ahead, left, up] = MUZZLE;
        let forward = ahead * libm::cos(pitch) - up * libm::sin(pitch);
        let rise = ahead * libm::sin(pitch) + up * libm::cos(pitch);
        let from = [unit.x + cos * forward - sin * left, unit.y + sin * forward + cos * left, unit.z + rise];
        let target = if self.squad(at).is_some() { self.nearest_of(at, from) } else { self.place_of(at) };
        let Some(target) = target else { return false };
        let target_id = self.units[target].id;
        let squad = unit.wing.and_then(|wing| self.squad(wing.squad));
        let aimed = squad.and_then(|squad| squad.plan.aim_hp.filter(|_| squad.target == Some(target_id)));
        let target_hardpoint = aimed
            .filter(|&(of, which)| {
                of == target_id && self.units[target].hardpoints.get(which).is_some_and(|hp| hp.alive)
            })
            .map(|(_, which)| which);
        let (Some(weapon), Some(kind)) = (unit.own_weapon(), database.types.at(unit.kind)) else { return false };
        let Some(projectile) = database.types.at(weapon.projectile) else { return false };
        let ahead = kind.bool("Fires_Forward").unwrap_or(false);
        let firing = Firing {
            target_hardpoint,
            range: weapon.range,
            forward: ahead.then_some(unit.heading),
            damage: weapon.damage,
            fire_cone: (!ahead).then(|| fire_cone(&kind)),
            ..Firing::new(Gun::Weapon, from)
        };
        let cost = weapon.energy;
        if self.launch(database, &projectile, Shooter::Unit(place), target, firing) != Launched::Made {
            return false;
        }
        if cost > 0.0
            && let Some(energy) = &mut self.units[place].energy
        {
            energy.value = js::min(energy.cap, js::max(0.0, energy.value - cost));
        }
        true
    }

    /// A fighter's hardpoints fire (`updateFighterHardpoints`), none while it holds its fire, each live one that
    /// fires in the modes its squadron's abilities allow (its first fighter's; a fighter in none, its own). A volley
    /// fires its pulses a delay apart at the target taken, where that lives; the last over, it recharges, but only
    /// where its pulses come to exactly none. Between volleys, recharged, it takes the target where it may fire at
    /// it and that lives within its reach to its edge, past its least range and within its half-arc (0.4 at the
    /// least) of the fighter's heading on the plane; the first pulse fires in its next turn.
    fn fire_fighter_hardpoints(&mut self, database: &Database, place: usize, dt: f64, target: Option<usize>) {
        if self.units[place].hold_fire {
            return;
        }
        let holder = match self.units[place].wing.and_then(|wing| self.squad(wing.squad)) {
            Some(squad) => squad.fighters.first().and_then(|&id| self.place_of(id)),
            None => Some(place),
        };
        let definitions = holder.map(|holder| definitions(database, &self.units[holder])).unwrap_or_default();
        let states = holder.map_or(&[][..], |holder| &self.units[holder].abilities);
        let modes: Vec<ModeAbility<'_>> = states
            .iter()
            .zip(&definitions)
            .map(|(state, definition)| ModeAbility { active: state.active, kind: &definition.kind })
            .collect();
        for which in 0..self.units[place].hardpoints.len() {
            let hardpoint = &mut self.units[place].hardpoints[which];
            if !hardpoint.is_weapon() || !hardpoint.alive || !mode_allows(hardpoint.modes, &modes) {
                continue;
            }
            if hardpoint.pulses_left > 0.0 {
                hardpoint.pulse_timer -= dt;
                if hardpoint.pulse_timer <= 0.0 {
                    self.pulse_fighter_hardpoint(database, place, which, &modes);
                }
                continue;
            }
            hardpoint.cooldown -= dt;
            let Some(target) = target.filter(|_| hardpoint.cooldown <= 0.0 || hardpoint.cooldown.is_nan()) else {
                continue;
            };
            let (unit, other) = (&self.units[place], &self.units[target]);
            let hardpoint = &unit.hardpoints[which];
            if other.dead || restricted(database, hardpoint, other) {
                continue;
            }
            let (dx, dy) = (other.x - unit.x, other.y - unit.y);
            let (distance, reach) = (dx * dx + dy * dy, hardpoint.range + other.hit_radius);
            let close = hardpoint.min_range > 0.0 && distance < hardpoint.min_range * hardpoint.min_range;
            let off = wrap_angle(libm::atan2(dy, dx) - unit.heading).abs();
            if distance > reach * reach || close || off > js::max(hardpoint.cone_half, 0.4) {
                continue;
            }
            let id = other.id;
            let hardpoint = &mut self.units[place].hardpoints[which];
            (hardpoint.target, hardpoint.target_hardpoint) = (Some(id), None);
            (hardpoint.pulses_left, hardpoint.pulse_timer) = (hardpoint.pulses, 0.0);
        }
    }

    /// A pulse of a fighter's hardpoint due: it fires at its target where that lives, whether or not it launches,
    /// and the next waits its delay; the volley over, it recharges.
    fn pulse_fighter_hardpoint(&mut self, database: &Database, place: usize, which: usize, modes: &[ModeAbility<'_>]) {
        let target = self.units[place].hardpoints[which].target.and_then(|id| self.place_of(id));
        if target.is_some_and(|target| !self.units[target].dead) {
            self.fire_hardpoint(database, place, which, false);
        }
        let hardpoint = &mut self.units[place].hardpoints[which];
        hardpoint.pulses_left -= 1.0;
        hardpoint.pulse_timer = hardpoint.pulse_delay * mode_delay(hardpoint.delays.as_ref(), modes);
        if hardpoint.pulses_left == 0.0 {
            let (min, max) = (hardpoint.recharge_min, hardpoint.recharge_max);
            let recharge = rand(&mut self.random, min, max);
            let unit = &mut self.units[place];
            let (mods, bonus) = (unit.mods, unit.bonus);
            let hardpoint = &mut unit.hardpoints[which];
            let delay = recharge_delay(hardpoint.delays.as_ref(), modes);
            hardpoint.cooldown = recharge * mods.weapon_delay * delay / bonus.fire_rate;
        }
    }
}
