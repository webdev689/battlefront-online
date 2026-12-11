//! A unit's own turn in the step (`sim.js`'s `updateSome` and `updateUnit`): its abilities in play, its energy and
//! shields coming back, its hull drawn to its hardpoints, its heals, income and capture point, the sound it makes
//! flying by, its scan, a ship's movement and its firing; with the fading of who hurt it (`decayAttackers`), the last
//! places it was at (`shiftHistory`) and the end of projectiles' mods (`updateEnd`).

use xml::{Database, Object};

use crate::damage::shield_generators;
use crate::fields::ion_field_at;
use crate::numbers::rand;
use crate::unit_parts::ModSource;
use crate::unit_type::number_or;
use crate::world::World;

/// Seconds between the fadings of who hurt a unit (`ATTACKER_DECAY_FRAMES` of `LOGIC_FPS`).
const DECAY_SECONDS: f64 = 5.0;

/// The seconds until a unit that flies by may next be heard (`ambientDelay`): drawn between its type's least and
/// most, where the most is above the least.
fn ambient_delay(kind: &Object<'_>, random: &mut game::Random) -> f64 {
    let least = js::max(0.0, number_or(kind, "SFXEvent_Ambient_Moving_Min_Delay_Seconds", 0.0));
    let most = js::max(0.0, number_or(kind, "SFXEvent_Ambient_Moving_Max_Delay_Seconds", 0.0));
    if most > least { rand(random, least, most) } else { least }
}

impl World {
    /// Every live unit's turn of a step of `dt` seconds, in order (`updateSome`): who hurt it fades where due, all but
    /// a fighter out of hyperspace keep where they were at their last two turns; one jumping in goes on with its jump
    /// ([`World::update_hyper`]), a ship of a player that shows firing as it would on arrival
    /// ([`World::arrival_fire`]); any other but one flying out in a retreat takes [`World::update_unit`].
    pub fn update_units(&mut self, database: &Database, dt: f64) {
        let mut place = 0;
        while place < self.units.len() {
            let unit = &self.units[place];
            if !unit.dead {
                if unit.hurt_by_next.is_some_and(|next| self.time >= next) {
                    self.decay_attackers(database, place);
                }
                // `shiftHistory`: a fighter's is shifted as the fighters fly (`World::move_fighters`).
                let unit = &mut self.units[place];
                let now = [unit.x, unit.y, unit.z];
                let [last, _] = *unit.history.get_or_insert([now, [f64::NAN; 3]]);
                if !unit.is_fighter || unit.hyper.is_some() {
                    unit.history = Some([now, last]);
                }
                if self.units[place].hyper.is_some() {
                    self.update_hyper(place, dt);
                    let unit = &self.units[place];
                    if unit.hyper.is_some_and(|jump| jump.shown) && !unit.is_fighter && !unit.dead && unit.player >= 0 {
                        self.arrival_fire(database, place, dt);
                    }
                } else if !self.units[place].retreat_flight {
                    self.update_unit(database, place, dt);
                }
            }
            place += 1;
        }
    }

    /// A unit's turn (`updateUnit`): its abilities and statuses tick ([`World::tick_abilities`]); then, while it lives,
    /// its energy refills and its shields recharge, paying in energy, by their intervals; its hull is held to its
    /// hardpoints; it builds, or rises on a pad and no more; its heals, income, capture point and what it keeps take
    /// their turns ([`World::update_garrison`]); it takes its turn among the fields ([`World::field_turn`]), where it
    /// may die; one that flies by draws when it may next be heard; one of a player that fires or is in a squadron
    /// counts down to its scan ([`World::scan`]); and a player's fighter waits to fly ([`World::move_fighters`]), ship
    /// moves ([`World::update_ship`]) and unit, a fighter aside, fires ([`World::update_weapons`],
    /// [`World::update_turret`]).
    pub fn update_unit(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &self.units[place];
        if !unit.abilities.is_empty() || !unit.statuses.is_empty() || !unit.passives.is_empty() {
            self.tick_abilities(database, place, dt);
            if self.units[place].dead {
                return;
            }
        }
        if self.units[place].swarm.is_some() {
            self.update_swarm(database, place, dt);
            if self.units[place].dead {
                return;
            }
        }
        self.recharge(database, place, dt);
        if self.units[place].hardpoints_driven {
            self.pull_pools(database, place);
        }
        if self.update_building(database, place, dt) {
            return;
        }
        if self.units[place].player >= 0 {
            for which in 0..self.units[place].heals.len() {
                self.heal(database, place, which, dt);
            }
        }
        self.earn(database, place, dt);
        self.capture(database, place, dt);
        let unit = &self.units[place];
        if !unit.garrison.is_empty() && !(unit.is_station && self.skirmish) {
            self.update_garrison(database, place, dt, false);
        }
        if self.field_turn(database, place, dt) && self.units[place].dead {
            return;
        }
        let Self { units, random, .. } = self;
        let unit = &mut units[place];
        if unit.flies_by
            && let Some(kind) = database.types.at(unit.kind)
        {
            let timer = unit.fly_timer.get_or_insert_with(|| ambient_delay(&kind, random));
            *timer -= dt;
            if *timer <= 0.0 {
                *timer = ambient_delay(&kind, random);
            }
        }
        if unit.player < 0 {
            return;
        }
        if unit.has_weapons || unit.wing.is_some() {
            unit.scan_timer -= dt;
            if unit.scan_timer <= 0.0 {
                let wait = if unit.is_fighter { 1.2 } else { 0.4 };
                unit.scan_timer = wait + random.draw() * 0.2;
                if !unit.is_fighter {
                    self.scan(database, place);
                }
            }
        }
        let unit = &self.units[place];
        if unit.is_fighter {
            self.deciding.push(place);
            return;
        }
        if unit.is_mobile {
            self.update_ship(database, place, dt);
        }
        self.update_weapons(database, place, dt);
        if self.units[place].weapon.is_some() {
            self.update_turret(database, place, dt);
        }
    }

    /// A unit's energy refills and its shields recharge, each by its interval, its shields only up to a cap while
    /// held down, by their share of shield generators standing, and not at all while ions stun it or where the energy
    /// they cost is lacking. As its shields come due, whether it stands in an ion storm is noted.
    fn recharge(&mut self, database: &Database, place: usize, dt: f64) {
        let constants = database.constants();
        let now = self.time;
        let Self { units, fields, .. } = self;
        let unit = &mut units[place];
        let mods = unit.mods;
        if let Some(energy) = &mut unit.energy {
            energy.tick += dt;
            if energy.tick >= energy.every {
                energy.tick -= energy.every;
                let interval = number_or(&constants, "EnergyRechargeIntervalInSecs", 5.0);
                energy.every = js::max(0.05, interval * mods.energy_interval);
                energy.value = js::min(energy.cap, js::max(0.0, energy.value + energy.refill * mods.energy_regen));
            }
        }
        if unit.max_shield.is_nan() || unit.max_shield <= 0.0 {
            return;
        }
        if unit.shield_down_timer > 0.0 {
            unit.shield_down_timer -= dt;
        }
        let base = js::max(0.05, number_or(&constants, "ShieldRechargeIntervalInSecs", 3.0));
        let every = js::max(0.05, base * mods.shield_interval);
        if unit.shield_tick + dt >= every {
            unit.fields.ion_storm_at = if ion_field_at(fields, unit) { now } else { -1.0 };
        }
        unit.shield_tick += dt;
        if unit.shield_tick < every {
            return;
        }
        unit.shield_tick -= every;
        if unit.ion_until > now {
            return;
        }
        let gained = unit.shield + unit.shield_rate * base * mods.shield_regen * shield_generators(unit);
        let mut next = js::max(0.0, js::min(unit.max_shield, gained));
        if unit.shield_down_timer > 0.0 {
            next = js::min(next, number_or(&constants, "Depleted_Shield_Regen_Cap", 0.25));
        }
        let gain = next - unit.shield;
        if gain > 0.0
            && let Some(energy) = &mut unit.energy
        {
            let cost = gain * number_or(&constants, "EnergyToShieldExchangeRate", 5.0);
            if cost > energy.value {
                next = unit.shield;
            } else {
                energy.value -= cost;
            }
        }
        unit.shield = next;
    }

    /// Holds a unit's hull and its destroyable hardpoints near one share of their health (`pullPools`): a hull that
    /// dies with its hardpoints is held to theirs and a little more; hardpoints above the hull's share and as much
    /// give up the excess, each by its share of their limit, and fall where none is left.
    fn pull_pools(&mut self, database: &Database, place: usize) {
        let unit = &mut self.units[place];
        let most = unit.max_health;
        if most.is_nan() || most <= 0.0 {
            return;
        }
        let gap = number_or(&database.constants(), "Hull_Vs_Hard_Points_Health_Constraint", 0.2);
        let (mut health, mut limit, mut live) = (0.0, 0.0, 0);
        for hardpoint in unit.hardpoints.iter().filter(|hardpoint| hardpoint.destroyable) {
            limit += hardpoint.max_health;
            if hardpoint.alive && hardpoint.health > 0.0 {
                health += hardpoint.health;
                live += 1;
            }
        }
        if limit.is_nan() || limit <= 0.0 {
            return;
        }
        let share = if live > 0 && health > 0.0 { health / limit } else { 0.0 };
        let cap = js::min(1.0, share + gap);
        if unit.hardpoints_kill && unit.health / most > cap {
            unit.health = js::min(most, js::max(0.0, most * cap));
        }
        let excess = js::max((share - js::min(unit.health / most + gap, 1.0)) * limit, 0.0);
        if excess.is_nan() || excess <= 0.0 {
            return;
        }
        for which in 0..self.units[place].hardpoints.len() {
            let hardpoint = &mut self.units[place].hardpoints[which];
            if !(hardpoint.destroyable && hardpoint.alive && hardpoint.health > 0.0) {
                continue;
            }
            let given = hardpoint.health / limit * excess;
            if given > 0.0 {
                hardpoint.health -= given;
                if hardpoint.health <= 0.0 {
                    self.destroy_hardpoint(database, place, which);
                }
            }
        }
    }

    /// Who hurt a unit fades (`decayAttackers`): each record by a share of its health and shields, those left with
    /// none forgotten; while any is left the next fading is due 5 seconds on, else none is.
    fn decay_attackers(&mut self, database: &Database, place: usize) {
        let step = number_or(&database.constants(), "AI_SpaceThreatDecayStep", 0.05);
        let unit = &mut self.units[place];
        let fade = (unit.max_health + unit.max_shield) * step;
        unit.hurt_by.retain_mut(|record| {
            record.tracked -= fade;
            record.tracked > 0.0
        });
        if unit.hurt_by.is_empty() {
            unit.hurt_by_next = None;
        } else if let Some(next) = &mut unit.hurt_by_next {
            *next += DECAY_SECONDS;
        }
    }

    /// Takes off the projectiles' mods whose time is up (`updateEnd`), each unit losing what its projectile gave and
    /// taking its modifiers again where that changed them. Those on dead units, or units let go, go unseen.
    pub fn expire_projectile_mods(&mut self, database: &Database) {
        let units = &self.units;
        let ended: Vec<(u32, usize)> = self
            .projectile_mods
            .tick(self.time, |id| !units.iter().any(|unit| unit.id == id && !unit.dead))
            .into_iter()
            .map(|(id, made)| (id, made.projectile))
            .collect();
        for (id, projectile) in ended {
            let Some(place) = self.place_of(id) else { continue };
            let adjust = self.player(self.units[place].player).and_then(|player| player.adjust);
            let unit = &mut self.units[place];
            if unit.combat_mods.drop(ModSource::Projectile(projectile))
                && let Some(kind) = database.types.at(unit.kind)
            {
                unit.apply_bonuses(&kind, adjust);
            }
        }
    }
}
