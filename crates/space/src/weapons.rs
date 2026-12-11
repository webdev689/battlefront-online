//! A unit's firing in its turn (`sim.js`'s `updateWeapons` and `updateTurret`): its hardpoints' volleys at the targets
//! they pick, and its own weapon's, and the wait a hardpoint a player set leaves them once it has fired. Turrets that
//! turn come with models.

use tactical::{ModeAbility, mode_allows, mode_delay, recharge_delay};
use xml::Database;

use crate::hardpoint_aim::can_bear;
use crate::launch::{Firing, Gun, Launched, Shooter};
use crate::numbers::{rand, truthy};
use crate::status::definitions;
use crate::unit::Unit;
use crate::unit_parts::Weapon;
use crate::unit_type::number_or;
use crate::world::World;

/// Whether a unit has the energy its weapon's shot costs (`canShoot`).
pub(crate) fn can_shoot(unit: &Unit, weapon: &Weapon) -> bool {
    let costs = weapon.energy > 0.0;
    !costs || unit.energy.as_ref().is_some_and(|energy| energy.value >= weapon.energy)
}

/// The weapon of its own a unit fires now, to change.
pub(crate) fn own_weapon_mut(unit: &mut Unit) -> Option<&mut Weapon> {
    unit.weapons.as_mut()?.get_mut(unit.weapon?)?.as_mut()
}

impl World {
    /// A unit's hardpoints fire (`updateWeapons`), none while it is cloaked or holds its fire. Each live one that
    /// fires, in the modes its unit's abilities allow, fires its pulses a delay apart; between volleys it recharges,
    /// then picks a target ([`World::hardpoint_target`]), waiting a quarter to half a second where it finds none, and
    /// aims at it. A pulse fires at its target where that lives and it bears on it, else at the target it would pick
    /// now where that is another; a pulse that fires at neither waits for the next turn. A volley over lets go of the
    /// target a player set the hardpoint on.
    pub fn update_weapons(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &self.units[place];
        if unit.cloaked || unit.hold_fire {
            return;
        }
        let definitions = definitions(database, unit);
        let states = unit.abilities.iter().zip(&definitions);
        let modes: Vec<ModeAbility<'_>> =
            states.map(|(state, definition)| ModeAbility { active: state.active, kind: &definition.kind }).collect();
        for which in 0..self.units[place].hardpoints.len() {
            let hardpoint = &mut self.units[place].hardpoints[which];
            if !hardpoint.is_weapon() || !hardpoint.alive || !mode_allows(hardpoint.modes, &modes) {
                continue;
            }
            if hardpoint.pulses_left > 0.0 {
                if hardpoint.pulse_timer > 0.0 {
                    hardpoint.pulse_timer -= dt;
                    if hardpoint.pulse_timer > 0.0 {
                        continue;
                    }
                }
            } else {
                hardpoint.cooldown -= dt;
                if hardpoint.cooldown > 0.0 {
                    continue;
                }
                let Some(target) = self.hardpoint_target(database, place, which) else {
                    let wait = 0.25 + self.random.draw() * 0.25;
                    self.units[place].hardpoints[which].cooldown = wait;
                    continue;
                };
                self.aim_hardpoint(database, place, which, target);
                let hardpoint = &mut self.units[place].hardpoints[which];
                hardpoint.pulses_left = hardpoint.pulses;
                hardpoint.pulse_timer = 0.0;
            }
            let unit = &self.units[place];
            let hardpoint = &unit.hardpoints[which];
            let held = hardpoint.target.and_then(|id| self.place_of(id)).filter(|&held| !self.units[held].dead);
            let mut fired = held.is_some_and(|held| can_bear(database, unit, hardpoint, &self.units[held]))
                && self.fire_hardpoint(database, place, which, true);
            if !fired
                && let Some(other) = self.hardpoint_target(database, place, which)
                && self.units[place].hardpoints[which].target != Some(self.units[other].id)
            {
                self.aim_hardpoint(database, place, which, other);
                fired = self.fire_hardpoint(database, place, which, true);
            }
            if !fired {
                continue;
            }
            let unit = &mut self.units[place];
            let (mods, bonus) = (unit.mods, unit.bonus);
            let hardpoint = &mut unit.hardpoints[which];
            hardpoint.pulses_left -= 1.0;
            if hardpoint.pulses_left > 0.0 {
                hardpoint.pulse_timer = hardpoint.pulse_delay * mode_delay(hardpoint.delays.as_ref(), &modes);
            } else {
                let recharge = rand(&mut self.random, hardpoint.recharge_min, hardpoint.recharge_max);
                let delay = recharge_delay(hardpoint.delays.as_ref(), &modes);
                hardpoint.cooldown = recharge * mods.weapon_delay * delay / bonus.fire_rate;
                if let Some(by) = hardpoint.manual_by.take() {
                    hardpoint.manual = None;
                    let definition = database.hardpoints.at(hardpoint.definition);
                    let wait =
                        definition.map_or(0.0, |it| number_or(&it, "Manual_Hardpoint_Firing_Cooldown_Secs", 0.0));
                    let time = self.time;
                    if let Some(owner) = self.player_mut(by) {
                        (owner.manual_start, owner.manual_span) = (time, js::round(wait * 30.0) / 30.0);
                    }
                }
            }
        }
    }

    /// A unit's own weapon fires (`updateTurret`) at its target, where that lives and is within the weapon's reach to
    /// its edge, else, where it may open fire, at the nearest enemy it lists so; it turns its aim to it. Once
    /// recharged, with a target and the energy, it fires its pulses a delay apart from its centre, half its height
    /// up, each paying its energy where launched; a pulse finding the energy short waits. Muzzles come with models.
    pub fn update_turret(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &self.units[place];
        let Some(weapon) = unit.own_weapon() else { return };
        let reach = |other: &Unit| (weapon.range + other.hit_radius) * (weapon.range + other.hit_radius);
        let distance = |other: &Unit| (unit.x - other.x) * (unit.x - other.x) + (unit.y - other.y) * (unit.y - other.y);
        let mut target = unit.target.and_then(|id| self.place_of(id)).filter(|&target| !self.units[target].dead);
        if target.is_some_and(|target| distance(&self.units[target]) > reach(&self.units[target])) {
            target = None;
        }
        if target.is_none() && !unit.no_opportunity {
            let mut best = f64::INFINITY;
            for enemy in unit.enemies.iter().filter_map(|&id| self.place_of(id)) {
                let other = &self.units[enemy];
                if !other.dead && distance(other) < best && distance(other) <= reach(other) {
                    (best, target) = (distance(other), Some(enemy));
                }
            }
        }
        if let Some(target) = target {
            let other = &self.units[target];
            self.units[place].aim = Some(libm::atan2(other.y - unit.y, other.x - unit.x));
        }
        let unit = &self.units[place];
        let Some(weapon) = unit.own_weapon() else { return };
        if weapon.pulses_left > 0.0 {
            let timer = weapon.pulse_timer - dt;
            if timer <= 0.0 && target.is_some_and(|_| !can_shoot(unit, weapon)) {
                if let Some(weapon) = own_weapon_mut(&mut self.units[place]) {
                    weapon.pulse_timer = timer;
                }
                return;
            }
            if timer <= 0.0
                && let Some(target) = target
            {
                self.fire_own_weapon(database, place, target);
            }
            let unit = &mut self.units[place];
            let (mods, bonus) = (unit.mods, unit.bonus);
            let Some(weapon) = own_weapon_mut(unit) else { return };
            weapon.pulse_timer = timer;
            if timer <= 0.0 {
                weapon.pulses_left -= 1.0;
                weapon.pulse_timer = weapon.pulse_delay;
                if !truthy(weapon.pulses_left) {
                    weapon.cooldown = weapon.recharge * mods.weapon_delay / bonus.fire_rate;
                }
            }
            return;
        }
        let ready = target.is_some_and(|_| can_shoot(unit, weapon));
        let Some(weapon) = own_weapon_mut(&mut self.units[place]) else { return };
        weapon.cooldown -= dt;
        if weapon.cooldown <= 0.0 && ready {
            weapon.pulses_left = weapon.pulses;
            weapon.pulse_timer = 0.0;
        }
    }

    /// One pulse of a unit's own weapon at a target, from half its height up along its aim, straight ahead where its
    /// type fires so; launched, it pays the shot's energy (`spendShot`).
    fn fire_own_weapon(&mut self, database: &Database, place: usize, target: usize) {
        let unit = &self.units[place];
        let Some(weapon) = unit.own_weapon() else { return };
        let Some(kind) = database.types.at(unit.kind) else { return };
        let Some(projectile) = database.types.at(weapon.projectile) else { return };
        let muzzle = [0.0, 0.0, unit.height * 0.5];
        let aim = unit.aim.unwrap_or(f64::NAN);
        let (cos, sin) = (libm::cos(aim), libm::sin(aim));
        let x = unit.x + cos * muzzle[0] - sin * muzzle[1];
        let from = [x, unit.y + sin * muzzle[0] + cos * muzzle[1], unit.z + muzzle[2]];
        let forward = kind.bool("Fires_Forward").unwrap_or(false).then_some(unit.heading);
        let firing = Firing { range: weapon.range, forward, damage: weapon.damage, ..Firing::new(Gun::Weapon, from) };
        let cost = weapon.energy;
        if self.launch(database, &projectile, Shooter::Unit(place), target, firing) == Launched::Made
            && cost > 0.0
            && let Some(energy) = &mut self.units[place].energy
        {
            energy.value = js::min(energy.cap, js::max(0.0, energy.value - cost));
        }
    }
}
