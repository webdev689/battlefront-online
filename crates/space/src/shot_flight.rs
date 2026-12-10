//! Shots in flight (`sim.js`'s `updateProjectiles`, `shotFliesOn` and `shotEnded`). Each step the units shots can hit
//! are filed ([`World::make_hit_grid`]), then each shot flies in the order fired: a plain bolt straight from its row;
//! one waiting counts down; one fired at a point goes off there on reaching it, hitting nothing on its way; a homing one
//! whose target is gone looks for another, and turns toward its target, or away from the missile shields and jammers
//! of the enemies it is within; a rocket flies its path; a bomb falls. One that strikes a unit hits it
//! ([`World::shot_struck`]) and ends; so does one that has flown its reach or lived its life, or passed the point it
//! was aimed at where it goes off there, setting off its blast where it hit nothing. Every shot that ends but at a point
//! leaves its projectile's survivors. Units in hyperspace come with their slice; shots' looks and sounds are the client's.

use tactical::{Category, Point, survivor_picks, turn_toward};
use xml::Database;

use crate::blast::Blast;
use crate::hardpoint_aim::hardpoint_place;
use crate::numbers::{STEPS_PER_SECOND, or_zero, truthy};
use crate::shots::ShotKind;
use crate::status::definitions;
use crate::unit_type::number_or;
use crate::world::World;

/// A unit that turns enemy homing shots away, by its place, and how near they must come.
type Deflector = (usize, f64);

impl World {
    /// The shots in flight take a step of `dt` seconds (`updateProjectiles`), each in the order fired; those that end
    /// leave the world's list, and their rows are given again some steps later. A shot already ended, by a defence
    /// shooting it down, leaves at once.
    pub fn update_projectiles(&mut self, database: &Database, dt: f64) {
        self.shots.next_step();
        if !self.projectiles.is_empty() {
            self.make_hit_grid(database);
        }
        let deflectors = if self.shots.homing() > 0 { self.deflectors(database) } else { Vec::new() };
        let (mut kept, mut index) = (0, 0);
        while index < self.projectiles.len() {
            let row = self.projectiles[index].row;
            let keep = if self.shots[row].dead {
                self.shots.release(row);
                false
            } else if self.shots[row].kind == ShotKind::Plain {
                self.fly_plain(database, index, dt)
            } else {
                self.fly(database, index, &deflectors, dt)
            };
            if keep {
                self.projectiles.swap(kept, index);
                kept += 1;
            }
            index += 1;
        }
        self.projectiles.truncate(kept);
    }

    /// The live units that turn enemy homing shots away, and how near: each the effective radius of its first sensor
    /// jammer where that is on, else of its first missile shield where that is on, else its type's passive missile
    /// shield; none where that is not above 0.
    fn deflectors(&self, database: &Database) -> Vec<Deflector> {
        let mut found = Vec::new();
        for (place, unit) in self.units.iter().enumerate() {
            if unit.dead {
                continue;
            }
            let kind = database.types.at(unit.kind);
            let mut reach = kind.map_or(0.0, |kind| number_or(&kind, "Passive_Missile_Shield_Radius", 0.0));
            if !unit.abilities.is_empty() {
                let definitions = definitions(database, unit);
                for wanted in ["MISSILE_SHIELD", "SENSOR_JAMMING"] {
                    let first = definitions.iter().position(|definition| definition.kind == wanted);
                    if let Some(first) = first.filter(|&first| unit.abilities[first].active) {
                        reach = definitions[first].node.num("Effective_Radius").unwrap_or(reach);
                    }
                }
            }
            if reach > 0.0 {
                found.push((place, reach));
            }
        }
        found
    }

    /// A plain bolt of the world's, by its place among them, flies its step straight, from its row alone unless it
    /// strikes or ends. Whether it flies on.
    fn fly_plain(&mut self, database: &Database, index: usize, dt: f64) -> bool {
        let row = &mut self.shots[self.projectiles[index].row];
        let step = row.speed * dt;
        row.age += dt;
        let from = [row.x, row.y, row.z];
        row.x = from[0] + row.vx * dt;
        row.y = from[1] + row.vy * dt;
        row.z = from[2] + row.vz * dt;
        row.flown += step;
        let ran_out = if row.reach > 0.0 { row.flown >= row.reach } else { row.life > 0.0 && row.age >= row.life };
        let (to, team) = ([row.x, row.y, row.z], row.team);
        let struck = self.shot_strike(team, from, to, step);
        if struck.is_none() && !ran_out {
            return true;
        }
        if let Some(struck) = struck {
            self.shot_struck(database, index, struck, from);
        }
        self.flies_on_or_ends(database, index, struck.is_none())
    }

    /// Any other shot of the world's, by its place among them, takes its step. Whether it flies on.
    fn fly(&mut self, database: &Database, index: usize, deflectors: &[Deflector], dt: f64) -> bool {
        let shot = &mut self.projectiles[index];
        if shot.wait > 0.0 {
            shot.wait -= dt;
            return true;
        }
        let row = &mut self.shots[shot.row];
        let step = row.speed * dt;
        row.age += dt;
        let at = [row.x, row.y, row.z];
        if let Some(point) = shot.point
            && js::hypot(&[point[0] - at[0], point[1] - at[1], point[2] - at[2]]) <= step + 4.0
        {
            self.go_off_at(database, index, point);
            return false;
        }
        if shot.category.is_none() {
            row.x += row.vx * dt;
            row.y += row.vy * dt;
            row.z += row.vz * dt;
            row.flown += step;
            if row.flown >= row.reach {
                self.shots.release(shot.row);
                return false;
            }
            return true;
        }
        let (homing, target, scan, team) = (shot.homing, shot.target, shot.scan, shot.team);
        let gone = target.and_then(|target| self.place_of(target)).is_none_or(|target| {
            let unit = &self.units[target];
            unit.dead || unit.in_jump()
        });
        if homing && gone {
            let found = if scan > 0.0 { self.seek_target(database, at, scan, Some(team)) } else { None };
            let found = found.map(|found| self.units[found].id);
            let shot = &mut self.projectiles[index];
            (shot.target, shot.target_hardpoint) = (found, None);
        }
        let mut keep = true;
        if self.projectiles[index].path.is_some() {
            keep = self.follow_path(index, step);
        } else {
            let shot = &self.projectiles[index];
            if shot.homing && (shot.target.is_some() || !deflectors.is_empty()) {
                let velocity = self.home(database, index, deflectors, dt);
                let row = &mut self.shots[self.projectiles[index].row];
                [row.vx, row.vy, row.vz] = velocity;
            }
            let shot = &mut self.projectiles[index];
            let row = &mut self.shots[shot.row];
            row.x += row.vx * dt;
            row.y += row.vy * dt;
            row.z += row.vz * dt;
            if matches!(shot.category, Some(Category::Bomb | Category::ClusterBomb)) {
                let projectile = database.types.at(shot.projectile);
                let rate = projectile.map_or(0.0, |kind| number_or(&kind, "Projectile_Bomb_Fall_Accel_Rate", 0.0));
                shot.fall += rate * STEPS_PER_SECOND * STEPS_PER_SECOND * dt;
                row.z -= shot.fall * dt;
            }
            row.flown += step;
        }
        if keep {
            let shot = &self.projectiles[index];
            let row = &self.shots[shot.row];
            if let Some(struck) = self.shot_strike(Some(shot.team), at, [row.x, row.y, row.z], step) {
                self.shot_struck(database, index, struck, at);
                keep = false;
            }
        }
        self.flies_on_or_ends(database, index, keep)
    }

    /// A rocket of the world's, by its place among them, flies a step along its path. Whether it has more to fly.
    fn follow_path(&mut self, index: usize, step: f64) -> bool {
        let shot = &self.projectiles[index];
        let Some(path) = &shot.path else { return true };
        let row = &mut self.shots[shot.row];
        row.flown += step;
        let (at, way) = path.at(row.flown);
        [row.x, row.y, row.z] = at;
        [row.vx, row.vy, row.vz] = way.map(|axis| axis * row.speed);
        let flown = row.flown >= path.total();
        !flown
    }

    /// The way a homing shot of the world's, by its place among them, flies on this step: turned by at most its turn
    /// toward its target where that is not jammed, at the hardpoint it was aimed at where that stands, off its centre
    /// as it was aimed in the target's frame where it was aimed off on every axis; but straight away from the first
    /// enemy deflector it is within.
    fn home(&self, database: &Database, index: usize, deflectors: &[Deflector], dt: f64) -> Point {
        let shot = &self.projectiles[index];
        let row = &self.shots[shot.row];
        let (at, velocity) = ([row.x, row.y, row.z], [row.vx, row.vy, row.vz]);
        let mut wanted = velocity;
        let target = shot.target.and_then(|target| self.place_of(target));
        if let Some(target) = target.filter(|&target| !self.jammed(database, &self.units[target])) {
            let unit = &self.units[target];
            let standing = shot
                .target_hardpoint
                .filter(|&which| unit.hardpoints.get(which).is_some_and(|hardpoint| hardpoint.alive));
            let mut goal =
                standing.map_or([unit.x, unit.y, unit.z], |which| hardpoint_place(unit, &unit.hardpoints[which]));
            let [off_x, off_y, off_z] = shot.offset;
            if truthy(off_x) && truthy(off_y) && truthy(off_z) {
                let heading = or_zero(unit.heading);
                let (cos, sin) = (libm::cos(heading), libm::sin(heading));
                goal[0] += off_x * cos - off_y * sin;
                goal[1] += off_x * sin + off_y * cos;
                goal[2] += off_z;
            }
            wanted = [goal[0] - at[0], goal[1] - at[1], goal[2] - at[2]];
        }
        let owner_team = self.player(shot.owner).map(|owner| owner.team);
        for &(place, reach) in deflectors {
            let unit = &self.units[place];
            if self.team_of(unit) == owner_team {
                continue;
            }
            let away = [at[0] - unit.x, at[1] - unit.y, at[2] - or_zero(unit.z)];
            if away[0] * away[0] + away[1] * away[1] + away[2] * away[2] < reach * reach {
                wanted = [if truthy(away[0]) { away[0] } else { 1.0 }, away[1], away[2]];
                break;
            }
        }
        let length = js::hypot(&wanted);
        let length = if truthy(length) { length } else { 1.0 };
        let inverse = 1.0 / row.speed;
        let turned = turn_toward(velocity.map(|axis| axis * inverse), wanted.map(|axis| axis / length), shot.turn * dt);
        turned.map(|axis| axis * row.speed)
    }

    /// A shot of the world's fired at a point, by its place among them, goes off there: a blast of its blast's reach
    /// (60 where none) and its blast damage, else its damage, as its owner's; then it ends.
    fn go_off_at(&mut self, database: &Database, index: usize, point: Point) {
        let shot = &self.projectiles[index];
        let blast = Blast {
            at: point,
            radius: if truthy(shot.blast_range) { shot.blast_range } else { 60.0 },
            amount: if truthy(shot.blast_damage) { shot.blast_damage * shot.mult } else { shot.damage },
            damage_type: shot.damage_type.clone(),
            owner: Some(shot.owner),
            shields: shot.shields,
            hull: shot.hull,
            projectile: Some(shot.projectile),
            from: None,
            spared: None,
        };
        self.area_damage(database, &blast);
        self.shot_ended(database, index);
        self.shots.release(self.projectiles[index].row);
    }

    /// Whether a shot that may fly on does, ending it where it does not: [`World::shot_flies_on`], else
    /// [`World::shot_ended`] and its row let go.
    fn flies_on_or_ends(&mut self, database: &Database, index: usize, keep: bool) -> bool {
        if self.shot_flies_on(database, index, keep) {
            return true;
        }
        self.shot_ended(database, index);
        self.shots.release(self.projectiles[index].row);
        false
    }

    /// Whether a shot of the world's, by its place among them, that may fly on does after its step (`shotFliesOn`):
    /// not once it has flown its reach, or, without one, lived its life; nor where it goes off at the target's radius
    /// and is as far from where it set off as the point it was aimed at. One that ends without having hit sets off its
    /// blast where it is.
    fn shot_flies_on(&mut self, database: &Database, index: usize, keep: bool) -> bool {
        let shot = &self.projectiles[index];
        let row = &self.shots[shot.row];
        let mut keep = keep;
        let ran_out = if row.reach > 0.0 { row.flown >= row.reach } else { row.life > 0.0 && row.age >= row.life };
        if keep && ran_out {
            keep = false;
        }
        let projectile = database.types.at(shot.projectile);
        let explodes =
            || projectile.is_some_and(|kind| kind.bool("Explode_When_Reached_Target_Radius").unwrap_or(false));
        if keep && shot.category == Some(Category::Default) && explodes() {
            let [start_x, start_y, start_z] = shot.start;
            let [aim_x, aim_y, aim_z] = shot.aim;
            let flown = (row.x - start_x) * (row.x - start_x)
                + (row.y - start_y) * (row.y - start_y)
                + (row.z - start_z) * (row.z - start_z);
            let aimed = (aim_x - start_x) * (aim_x - start_x)
                + (aim_y - start_y) * (aim_y - start_y)
                + (aim_z - start_z) * (aim_z - start_z);
            if flown >= aimed {
                keep = false;
            }
        }
        if !keep && !shot.hit_done && shot.blast_range > 0.0 && shot.blast_damage > 0.0 {
            let blast = Blast {
                at: [row.x, row.y, row.z],
                radius: shot.blast_range,
                amount: shot.blast_damage * shot.mult,
                damage_type: shot.damage_type.clone(),
                owner: Some(shot.owner),
                shields: shot.shields,
                hull: shot.hull,
                projectile: Some(shot.projectile),
                from: shot.from,
                spared: None,
            };
            self.area_damage(database, &blast);
        }
        keep
    }

    /// A shot of the world's, by its place among them, ends (`shotEnded`): its projectile's survivors are made for its
    /// owner where it is, facing the way it flew.
    fn shot_ended(&mut self, database: &Database, index: usize) {
        let shot = &self.projectiles[index];
        let row = &self.shots[shot.row];
        let (owner, at) = (shot.owner, [row.x, row.y, row.z]);
        let vx = if truthy(row.vx) { row.vx } else { 1.0 };
        let heading = libm::atan2(or_zero(row.vy), vx);
        let Some(projectile) = database.types.at(shot.projectile) else { return };
        for pick in survivor_picks(database, &projectile, &mut self.random) {
            self.spawn(database, &pick, owner, [at[0], at[1], heading]);
        }
    }
}
