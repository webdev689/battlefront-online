//! A step of the battle's tactical superweapons (`TacticalSuperweapons`' `update`, `initialize`, `move`, `face` and
//! `distance`): the players' orders carried out, then each standing superweapon's turn through its states, placed
//! first by its first turn; and a firing cut short let go of the battle's victory, as one finished does (see The
//! world: tactical superweapons).

use xml::{Database, Object};

use crate::events::Event;
use crate::numbers::truthy;
use crate::tactical_superweapon::{Transform, frames, fround};
use crate::unit_type::number_or;
use crate::world::World;

/// The seconds from range at which a superweapon closing at full speed is told of, from the furthest.
const WARNINGS: [f64; 4] = [5.0, 15.0, 30.0, 60.0];

impl World {
    /// The battle's tactical superweapons' step (`update`), where it has any: the orders given since the last are
    /// carried out for those still standing and their players', then each standing superweapon takes its turn.
    pub fn update_tactical_superweapons(&mut self, database: &Database) {
        let Some(manager) = self.tactical_superweapons.as_mut() else { return };
        if manager.records.is_empty() {
            return;
        }
        manager.frame += 1;
        for command in std::mem::take(&mut manager.commands) {
            if self.unit(command.unit).is_some_and(|unit| !unit.dead && unit.player == command.player) {
                if command.approach {
                    self.approach_superweapon(database, command.unit);
                } else {
                    self.fire_superweapon(database, command.unit);
                }
            }
        }
        let count = self.tactical_superweapons.as_ref().map_or(0, |manager| manager.records.len());
        for at in 0..count {
            self.superweapon_turn(database, at);
        }
        self.release_cut_short();
    }

    /// A firing whose superweapon is gone or whose target fell before it fired ends as a finished one does: its
    /// controls show afresh, its music stops and it no longer holds the battle's victory back.
    fn release_cut_short(&mut self) {
        let Some(manager) = self.tactical_superweapons.as_ref() else { return };
        let cut: Vec<usize> = (0..manager.records.len())
            .filter(|&at| {
                let record = &manager.records[at];
                record.holding && (record.state == 0 || self.unit(record.unit).is_none_or(|unit| unit.dead))
            })
            .collect();
        for at in cut {
            let manager = self.tactical_superweapons.as_mut().expect("the manager is there");
            manager.records[at].holding = false;
            manager.disable_depth = manager.disable_depth.saturating_sub(1);
            self.events.push(Event::SuperweaponReset);
            self.events.push(Event::SuperweaponMusic { name: String::new() });
        }
    }

    /// A superweapon's turn, by its record's place, where its unit stands.
    fn superweapon_turn(&mut self, database: &Database, at: usize) {
        let manager = self.tactical_superweapons.as_ref().expect("the manager is there");
        let record = manager.records[at];
        let Some(place) = self.place_of(record.unit).filter(|&place| !self.units[place].dead) else { return };
        let Some(kind) = database.types.at(self.units[place].kind) else { return };
        if !record.initialized {
            self.initialize_superweapon(database, &kind, at, place);
        }
        let manager = self.tactical_superweapons.as_mut().expect("the manager is there");
        let record = &mut manager.records[at];
        if record.target.is_some_and(|target| manager.targets[target].dead) && record.state < 9 {
            (record.target, record.state) = (None, 0);
        }
        match record.state {
            1 => {
                let unit = record.unit;
                if let Some(target) = self.nearest_superweapon_target(unit) {
                    let manager = self.tactical_superweapons.as_mut().expect("the manager is there");
                    let kind = manager.targets[target].kind;
                    let record = &mut manager.records[at];
                    (record.target, record.target_kind, record.state) = (Some(target), Some(kind), 2);
                }
            }
            2 => {
                self.face_superweapon(at, place);
                let attack = number_or(&kind, "TSW_Attack_Distance_From_Target", 0.0);
                let distance = self.superweapon_distance(at, place);
                let record = self.superweapon_record(at);
                (record.state, record.speed) = (3, 0.0);
                record.acceleration = number_or(&kind, "Max_Thrust", 0.0);
                record.previous_distance = js::max(0.0, distance - attack);
            }
            3 => {
                if self.move_superweapon(&kind, at, place) {
                    let record = self.superweapon_record(at);
                    record.state = 4;
                    record.acceleration = -number_or(&kind, "Max_Thrust", 0.0);
                    self.events.push(Event::SuperweaponVoice { unit: self.units[place].id, threshold: 0.0 });
                }
            }
            4 => {
                self.move_superweapon(&kind, at, place);
            }
            state @ (5 | 8 | 12) => {
                record.left -= 1.0;
                if record.left <= 0.0 {
                    record.left = 0.0;
                    record.state = match state {
                        5 => 6,
                        8 => 9,
                        _ => 13,
                    };
                }
            }
            6 => record.state = 7,
            7 => {
                self.face_superweapon(at, place);
                let record = self.superweapon_record(at);
                record.state = 8;
                record.left = frames(number_or(&kind, "TSW_Attack_Anim_Duration_Seconds", 0.0));
            }
            9 => self.destroy_superweapon_target(database, &kind, at, place),
            10 => {
                record.left -= 1.0;
                if record.left <= 0.0 {
                    let (leaves, transform) = (record.target_kind, record.transform);
                    record.state = 12;
                    record.left = number_or(&kind, "TSW_Post_Destruction_Wait_Frames", 0.0).trunc();
                    self.leave_replacements(database, leaves, transform);
                }
            }
            13 => {
                (record.state, record.target, record.target_kind, record.holding) = (0, None, None, false);
                manager.disable_depth = manager.disable_depth.saturating_sub(1);
                self.events.push(Event::SuperweaponReset);
                self.events.push(Event::SuperweaponMusic { name: String::new() });
            }
            _ => {}
        }
    }

    /// What a destroyed target's type leaves in its place, put down where it stood (`Death_By_TSW_Replacements`).
    fn leave_replacements(&mut self, database: &Database, leaves: Option<usize>, transform: Option<Transform>) {
        let leaves = leaves.and_then(|kind| database.types.at(kind));
        for name in leaves.map(|kind| kind.list("Death_By_TSW_Replacements")).unwrap_or_default() {
            if let (Some(replacement), Some(at)) = (database.object_type(name), transform) {
                self.events.push(Event::SuperweaponReplacement { kind: replacement.place(), at, explosion: false });
            }
        }
    }

    fn superweapon_record(&mut self, at: usize) -> &mut crate::tactical_superweapon::SuperweaponRecord {
        &mut self.tactical_superweapons.as_mut().expect("the manager is there").records[at]
    }

    /// Where a superweapon's target stands, where it has one.
    fn superweapon_aim(&self, at: usize) -> Option<Transform> {
        let manager = self.tactical_superweapons.as_ref()?;
        Some(manager.targets[manager.records[at].target?].at)
    }

    /// Turns a superweapon to its target (`face`).
    fn face_superweapon(&mut self, at: usize, place: usize) {
        if let Some(aim) = self.superweapon_aim(at) {
            let unit = &mut self.units[place];
            unit.heading = libm::atan2(aim.y - unit.y, aim.x - unit.x);
        }
    }

    /// How far a superweapon stands from its target, 0 where it has none (`distance`).
    fn superweapon_distance(&self, at: usize, place: usize) -> f64 {
        let unit = &self.units[place];
        self.superweapon_aim(at).map_or(0.0, |aim| js::hypot(&[aim.x - unit.x, aim.y - unit.y, aim.z - unit.z]))
    }

    /// Its first turn (`initialize`): with a target, set at its distance from it along the line it stands on, turned
    /// to 0 and in range at once where it defends, else set closing; with none, turned to the map's centre.
    fn initialize_superweapon(&mut self, database: &Database, kind: &Object<'_>, at: usize, place: usize) {
        self.superweapon_record(at).initialized = true;
        let id = self.units[place].id;
        let Some(target) = self.nearest_superweapon_target(id) else {
            let unit = &mut self.units[place];
            unit.heading = libm::atan2(-unit.y, -unit.x);
            return;
        };
        let manager = self.tactical_superweapons.as_ref().expect("the manager is there");
        let (aim, aim_kind) = (manager.targets[target].at, manager.targets[target].kind);
        let team = self.player(self.units[place].player).map(|player| player.team);
        let defends = team.is_some() && team == manager.defender;
        let key = if defends { "TSW_Attack_Distance_From_Target" } else { "TSW_Start_Distance_From_Target" };
        let distance = number_or(kind, key, 0.0);
        let unit = &mut self.units[place];
        unit.heading = 0.0;
        let length = js::hypot(&[unit.x - aim.x, unit.y - aim.y, unit.z - aim.z]);
        if distance > 0.0 {
            let scale = if truthy(length) { distance / length } else { 0.0 };
            unit.x = fround(aim.x + fround((unit.x - aim.x) * scale));
            unit.y = fround(aim.y + fround((unit.y - aim.y) * scale));
            let matched = kind.bool("TSW_Start_Pos_Match_Targets_Z") == Some(true);
            unit.z = if matched { aim.z } else { fround(aim.z + fround((unit.z - aim.z) * scale)) };
            unit.z = fround(unit.z + number_or(kind, "TSW_Z_Adjust_Relative_To_Target_Pos", 0.0));
        }
        if defends {
            let record = self.superweapon_record(at);
            (record.state, record.target, record.target_kind) = (4, Some(target), Some(aim_kind));
        } else {
            self.approach_superweapon(database, id);
        }
    }

    /// A step closing on its target at a speed that its thrust changes, held between 0 and its fastest (`move`):
    /// warns at each mark of seconds from range it passes at full speed, and whether it stood in range at the start.
    fn move_superweapon(&mut self, kind: &Object<'_>, at: usize, place: usize) -> bool {
        let Some(aim) = self.superweapon_aim(at) else { return false };
        let distance = self.superweapon_distance(at, place);
        let unit = &self.units[place];
        let fastest = fround(number_or(kind, "Max_Speed", 0.0) * unit.bonus.speed * unit.mods.speed);
        let record = self.superweapon_record(at);
        record.speed = fround(js::max(0.0, js::min(fastest, fround(record.speed + record.acceleration))));
        let speed = record.speed;
        if speed > 0.0 && distance > 0.0 {
            let scale = speed / distance;
            let unit = &mut self.units[place];
            unit.x = fround(unit.x + fround((aim.x - unit.x) * scale));
            unit.y = fround(unit.y + fround((aim.y - unit.y) * scale));
            unit.z = fround(unit.z + fround((aim.z - unit.z) * scale));
        }
        let attack = number_or(kind, "TSW_Attack_Distance_From_Target", 0.0);
        let now = js::max(0.0, self.superweapon_distance(at, place) - attack);
        let record = self.superweapon_record(at);
        let before = std::mem::replace(&mut record.previous_distance, now);
        if speed == fastest && fastest > 0.0 {
            let id = self.units[place].id;
            for threshold in WARNINGS {
                if before / fastest / 30.0 - 2.0 > threshold && now / fastest / 30.0 - 2.0 <= threshold {
                    self.events.push(Event::SuperweaponVoice { unit: id, threshold });
                }
            }
        }
        distance <= attack
    }

    /// Its shot lands: the target is destroyed where it stood, an explosion picked from its type's put down there,
    /// and the planet with it, where it stands yet.
    fn destroy_superweapon_target(&mut self, database: &Database, kind: &Object<'_>, at: usize, place: usize) {
        let manager = self.tactical_superweapons.as_ref().expect("the manager is there");
        let Some(target) = manager.records[at].target else {
            self.superweapon_record(at).state = 0;
            return;
        };
        let (transform, target_kind) = (manager.targets[target].at, manager.targets[target].kind);
        let record = self.superweapon_record(at);
        record.state = 10;
        record.left = number_or(kind, "TSW_Explosion_Debris_Creation_Frame_Delay", 0.0).trunc();
        record.transform = Some(transform);
        let id = self.units[place].id;
        self.units[place].target = None;
        let clones = database.types.at(target_kind).map(|kind| kind.list("Death_Explosions")).unwrap_or_default();
        if !clones.is_empty() {
            #[expect(clippy::cast_precision_loss, reason = "a list's length, far below 2^52")]
            let drawn = (self.random.draw() * clones.len() as f64).floor();
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "whole, below the length")]
            let picked = drawn as usize;
            if let Some(clone) = database.object_type(clones[picked]) {
                self.events.push(Event::SuperweaponReplacement { kind: clone.place(), at: transform, explosion: true });
            }
        }
        let manager = self.tactical_superweapons.as_mut().expect("the manager is there");
        manager.targets[target].dead = true;
        self.events.push(Event::SuperweaponTargetGone { target });
        let manager = self.tactical_superweapons.as_mut().expect("the manager is there");
        if let Some(planet) = manager.planet.as_mut().filter(|planet| !planet.destroyed) {
            planet.destroyed = true;
            self.events.push(Event::PlanetDestroyed { by: id });
        }
        let manager = self.tactical_superweapons.as_mut().expect("the manager is there");
        (manager.destroyed, manager.destroyer) = (true, Some(id));
    }
}
