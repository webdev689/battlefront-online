//! A space unit's abilities and statuses taking their turn (`abilities.js`'s `tickAbilities`): statuses ending,
//! draining shields and dealing damage; abilities waiting to start doing so; and each ability in play doing what its
//! kind does each step until it ends, a unit that destroys itself setting off its blast as it dies. An energy weapon's
//! fire and a super laser's turn and burn are beams, which come with models, as does where a laser defence's beam
//! sets off: until then those kinds do nothing in play but count their time. A jump's hold on abilities waiting
//! comes with hyperspace.

use std::f64::consts::TAU;

use xml::Database;

use crate::abilities::{Ability, automatic_abilities};
use crate::ability_use::{in_range, spec_number, state_mut};
use crate::damage::Hit;
use crate::events::Interdictor;
use crate::hardpoint_aim::hardpoint_place;
use crate::numbers::{or_zero, truthy};
use crate::orders::OrderKind;
use crate::status::{Status, StatusSource, definitions};
use crate::unit::Unit;
use crate::unit_parts::{AbilityData, AbilityTarget};
use crate::world::World;

/// How often, by the second, a status's sparks fly.
const SPARKS_PER_SECOND: f64 = 6.0;

impl World {
    /// A unit's statuses, then its abilities and automatic abilities in their order, take their turn of `dt` seconds
    /// (`tickAbilities`), until it dies.
    pub fn tick_abilities(&mut self, database: &Database, place: usize, dt: f64) {
        if !self.tick_statuses(database, place, dt) {
            return;
        }
        let Some(kind) = database.types.at(self.units[place].kind) else { return };
        let mut ticked = definitions(database, &self.units[place]);
        ticked.extend(automatic_abilities(&kind));
        for index in 0..ticked.len() {
            if !self.tick_ability(database, place, index, &ticked, dt) {
                return;
            }
        }
    }

    /// A unit's statuses take their turn, the last first: one ends when its time is up or the unit or squadron that
    /// put it on is dead (or let go, as only the dead are); else it drains the unit's shields and deals its damage
    /// past them, and its sparks may fly, which draws where they land. Whether the unit lives.
    fn tick_statuses(&mut self, database: &Database, place: usize, dt: f64) -> bool {
        let mut changed = false;
        let mut which = self.units[place].statuses.len();
        while which > 0 {
            which -= 1;
            let status = self.units[place].statuses[which];
            let source_dead = match status.source {
                StatusSource::Unit(source) => self
                    .unit(source)
                    .map_or_else(|| self.squad(source).is_none_or(|squad| squad.dead), |source| source.dead),
                StatusSource::None | StatusSource::Team(_) => false,
            };
            if self.time >= status.until || source_dead {
                self.units[place].statuses.remove(which);
                changed = true;
                continue;
            }
            let unit = &mut self.units[place];
            if truthy(status.shield_drain) && unit.shield > 0.0 {
                unit.shield = js::max(0.0, unit.shield - status.shield_drain * dt);
            }
            if truthy(status.damage_per_second) {
                let id = unit.id;
                let hit = Hit {
                    damage_type: "Damage_Default".to_owned(),
                    attacker: status.owner,
                    shields: false,
                    ..Hit::default()
                };
                self.damage(database, id, status.damage_per_second * dt, &hit);
            }
            if self.units[place].dead {
                return false;
            }
            if status.sparks && self.random.draw() < dt * SPARKS_PER_SECOND {
                self.random.draw();
                self.random.draw();
            }
        }
        if changed {
            self.refresh_mods(database, place);
        }
        true
    }

    /// One of a unit's abilities, by its place among `ticked`, takes its turn. One waiting starts: an automatic one
    /// comes into play, any other is used. One not in play recharges. One in play counts its time and acts by its
    /// kind; then one that runs for a time runs out, and ends, but a self-destruction, which kills the unit. Whether
    /// the unit's other abilities take their turn.
    fn tick_ability(
        &mut self,
        database: &Database,
        place: usize,
        index: usize,
        ticked: &[Ability<'_>],
        dt: f64,
    ) -> bool {
        let definition = &ticked[index];
        let id = self.units[place].id;
        let state = state_mut(&mut self.units[place], index);
        if state.pending {
            state.pending = false;
            if definition.passive {
                state.active = true;
                state.timer = definition.duration;
                state.accumulated = 0.0;
                state.data = Some(AbilityData { target: None, time: 0.0, fired: false });
            } else {
                // What it answers goes nowhere: nobody asked.
                let _ = self.use_ability(database, id, &definition.kind, true, None);
            }
        }
        let state = state_mut(&mut self.units[place], index);
        if !state.active {
            if state.cooldown > 0.0 {
                state.cooldown -= dt;
            }
            return true;
        }
        let data = state.data.get_or_insert(AbilityData { target: None, time: 0.0, fired: false });
        data.time += dt;
        let target = data.target;
        let held = match target {
            Some(AbilityTarget::Unit(held)) => self.place_of(held),
            _ => None,
        };
        if !self.act_in_play(database, place, index, ticked, held, dt) {
            return true;
        }
        let state = state_mut(&mut self.units[place], index);
        let counts_down = definition.duration > 0.0 && !definition.passive && definition.kind != "SUPER_LASER";
        if !state.active || !counts_down {
            return true;
        }
        state.timer -= dt;
        if state.timer > 0.0 {
            return true;
        }
        if definition.kind == "SELF_DESTRUCT" {
            let blast = database.object_type(definition.node.val("Spawned_Object_Type").unwrap_or(""));
            let unit = &self.units[place];
            let (owner, at) = (unit.player, [unit.x, unit.y, unit.z]);
            self.kill(database, id, None);
            if let Some(blast) = blast {
                self.detonate(database, &blast, Some(owner), at, 1.0);
            }
            return false;
        }
        self.stop(database, place, index, ticked);
        true
    }

    /// What an ability in play does this step by its kind, `held` the place of the unit it is set on: a barrage fires
    /// at its point; a blast fires once charged, readying the unit's guns; a tractor beam holds its target and a
    /// shield leech drains it while in reach, and end once not; a laser defence shoots a shot down each time it is
    /// ready; a squadron's leader's lure draws the enemy squadrons about it each second; a sensor jammer jams the
    /// moving enemies about it; an interdiction holds them. Whether it goes on to run out.
    fn act_in_play(
        &mut self,
        database: &Database,
        place: usize,
        index: usize,
        ticked: &[Ability<'_>],
        held: Option<usize>,
        dt: f64,
    ) -> bool {
        let definition = &ticked[index];
        let unit = &self.units[place];
        let (id, x, y, z) = (unit.id, unit.x, unit.y, or_zero(unit.z));
        let in_reach = |share: f64| {
            let reach = definition.range * share;
            held.filter(|&held| !self.units[held].dead && in_range(unit, &self.units[held], reach))
        };
        match definition.kind.as_str() {
            "BARRAGE" => self.barrage(database, place, index, ticked, dt),
            "BLAST" => {
                let charged = spec_number(definition, "Charge_Up_Seconds", 5.0);
                let unit = &mut self.units[place];
                let data = state_mut(unit, index).data.as_mut();
                let Some(data) = data.filter(|data| !data.fired && data.time >= charged) else { return true };
                data.fired = true;
                unit.refresh_mods(ticked);
                for hardpoint in self.units[place].hardpoints.iter_mut().filter(|hardpoint| hardpoint.is_weapon()) {
                    hardpoint.cooldown = 0.0;
                }
            }
            "TRACTOR_BEAM" => {
                let Some(held) = in_reach(1.15) else {
                    self.stop(database, place, index, ticked);
                    return false;
                };
                let tractor = |status: &Status| status.kind == "TRACTOR" && status.source == StatusSource::Unit(id);
                if !self.units[held].statuses.iter().any(tractor) {
                    let mut status = Status::new("TRACTOR", StatusSource::Unit(id), 999.0);
                    status.speed = 1.0 - spec_number(definition, "Target_Speed_Decrease_Percent", 0.75);
                    let held = self.units[held].id;
                    self.add_status(database, held, status);
                }
            }
            "LEECH_SHIELDS" => {
                let Some(held) = in_reach(1.1) else {
                    self.stop(database, place, index, ticked);
                    return false;
                };
                let taken =
                    js::min(self.units[held].shield, spec_number(definition, "Shield_Damage_Per_Second", 100.0) * dt);
                self.units[held].shield -= taken;
                let unit = &mut self.units[place];
                unit.shield = js::min(unit.max_shield, unit.shield + taken);
            }
            "LASER_DEFENSE" => {
                let every = spec_number(definition, "Recharge_Time_In_Secs", 0.5);
                let state = state_mut(&mut self.units[place], index);
                state.accumulated += dt;
                if state.accumulated >= every {
                    state.accumulated = 0.0;
                    self.shoot_down(database, place, definition);
                }
            }
            "LURE" => {
                let state = state_mut(&mut self.units[place], index);
                state.accumulated += dt;
                if state.accumulated >= 1.0 && self.units[place].wing.is_some() && self.leads(place) {
                    state_mut(&mut self.units[place], index).accumulated = 0.0;
                    self.lure(place);
                }
            }
            "SENSOR_JAMMING" => {
                let reach = definition.node.num("Effective_Radius").unwrap_or(0.0);
                if reach <= 0.0 {
                    return true;
                }
                let team = self.team_of(unit);
                let jams = |other: &Unit| {
                    let (dx, dy, dz) = (other.x - x, other.y - y, or_zero(other.z) - z);
                    !other.dead
                        && other.is_mobile
                        && self.team_of(other) != team
                        && dx * dx + dy * dy + dz * dz <= reach * reach
                };
                let units = self.units.iter().enumerate();
                let jammed: Vec<usize> = units.filter(|(_, other)| jams(other)).map(|(at, _)| at).collect();
                for other in jammed {
                    self.units[other].jammed_at = self.time;
                }
            }
            "INTERDICT" => {
                let team = self.team_of(unit).unwrap_or(-1);
                self.interdictors.push(Interdictor { team, x, y });
            }
            _ => {}
        }
        true
    }
}

impl World {
    /// A barrage in play fires (`tickAbilities`' BARRAGE): from a weapon hardpoint standing, picked at random, at a
    /// point scattered about its target within its fixed scatter override (320 where none), its projectile override
    /// else the hardpoint's, as many a second as one and a half times its guns, two at the least. A gun that sounds as
    /// it fires draws whether it is heard.
    fn barrage(&mut self, database: &Database, place: usize, index: usize, ticked: &[Ability<'_>], dt: f64) {
        let definition = &ticked[index];
        let projectile = database.object_type(definition.node.val("Projectile_Types_Override").unwrap_or(""));
        let radius = definition.node.num("Targeting_Fire_Inaccuracy_Fixed_Radius_Override").unwrap_or(320.0);
        let unit = &self.units[place];
        let guns: Vec<usize> = (0..unit.hardpoints.len())
            .filter(|&which| unit.hardpoints[which].is_weapon() && unit.hardpoints[which].alive)
            .collect();
        let state = state_mut(&mut self.units[place], index);
        state.accumulated += dt * js::max(2.0, guns.len() as f64 * 1.5);
        let Some(AbilityTarget::Point { x, y }) = state.data.and_then(|data| data.target) else { return };
        while state_mut(&mut self.units[place], index).accumulated >= 1.0 && !guns.is_empty() {
            state_mut(&mut self.units[place], index).accumulated -= 1.0;
            let gun = guns[(self.random.draw() * guns.len() as f64) as usize];
            let unit = &self.units[place];
            let hardpoint = &unit.hardpoints[gun];
            let from = hardpoint_place(unit, hardpoint);
            let own = hardpoint.projectile.and_then(|own| database.types.at(own));
            let sounds =
                database.hardpoints.at(hardpoint.definition).is_some_and(|kind| !kind.str("Fire_SFXEvent").is_empty());
            let angle = self.random.draw() * TAU;
            let reach = self.random.draw().sqrt() * radius;
            let to = [x + libm::cos(angle) * reach, y + libm::sin(angle) * reach, 0.0];
            if let Some(fired) = projectile.or(own) {
                self.launch_point(&fired, place, from, to, 0.0);
            }
            if sounds {
                // Whether the shot is heard is the client's; the draw is the battle's.
                self.random.draw();
            }
        }
    }

    /// A laser defence shoots down the first enemy shot in flight within its protection radius (500 where none) of the
    /// kinds it targets, else a missile, that has flown past its least distance.
    fn shoot_down(&mut self, database: &Database, place: usize, definition: &Ability<'_>) {
        let reach = spec_number(definition, "Protection_Radius", 500.0);
        let named = definition.spec.and_then(|spec| spec.val("Projectile_Types_Targeted")).unwrap_or("");
        let kinds: Vec<String> = named
            .split(|character: char| character == ',' || character == '|' || character.is_whitespace())
            .filter(|kind| !kind.is_empty())
            .map(str::to_uppercase)
            .collect();
        let least = spec_number(definition, "Projectile_Dist_Travelled", 0.0);
        let unit = &self.units[place];
        let (team, at) = (self.team_of(unit), [unit.x, unit.y, or_zero(unit.z)]);
        let shot = self.projectiles.iter().find(|shot| {
            let row = &self.shots[shot.row];
            let away = [row.x - at[0], row.y - at[1], or_zero(row.z) - at[2]];
            // A shot whose place is NaN is not out of reach: the reference passes over only one farther away.
            let distance = away[0] * away[0] + away[1] * away[1] + away[2] * away[2];
            let projectile = database.types.at(shot.projectile);
            let category =
                || projectile.map(|kind| kind.str("Projectile_Category").trim().to_uppercase()).unwrap_or_default();
            !row.dead
                && (distance.is_nan() || distance <= reach * reach)
                && self.player(shot.owner).is_some_and(|owner| Some(owner.team) != team)
                && (if kinds.is_empty() { shot.missile } else { kinds.contains(&category()) })
                && or_zero(row.flown) > least
        });
        if let Some(row) = shot.map(|shot| shot.row) {
            self.shots[row].dead = true;
        }
    }

    /// A squadron's lure draws the squadrons of other teams within 900 of its leader, but those moving, to attack
    /// the lure's squadron.
    fn lure(&mut self, place: usize) {
        let unit = &self.units[place];
        let (Some(wing), team, at) = (unit.wing, self.team_of(unit), [unit.x, unit.y]) else { return };
        for other in 0..self.squads.len() {
            let squad = &self.squads[other];
            let theirs = self.player(squad.player).map(|player| player.team);
            if squad.dead || theirs == team || squad.order.kind == OrderKind::Move {
                continue;
            }
            let (dx, dy) = (squad.x - at[0], squad.y - at[1]);
            if dx * dx + dy * dy < 900.0 * 900.0 {
                self.squads[other].target = Some(wing.squad);
            }
        }
    }
}
