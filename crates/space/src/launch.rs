//! The shots units fire (`sim.js`'s `launch`, `launchPoint`, `fireHardpoint`, `firePoint` and `addShot`): where a
//! shot sets off, where it leads its target or the point it flies to, how far it strays and what it carries. How
//! shots fly and hit is in `shot_flight`; what only draws them (their colour, size and effects) and hiding them under
//! a viewer's fog are the client's.

use tactical::{
    Category, Path, Point, Track, aims_off, category_of, inaccuracy, intercept, lead_circle, priority_set, rocket_path,
};
use xml::{Database, Object};

use crate::hardpoint_aim::{Arc, hardpoint_place, nearest_hardpoint, pick_hardpoint, place_on_unit};
use crate::numbers::{STEPS_PER_SECOND, or_zero, truthy};
use crate::shots::{Launch, ShotKind};
use crate::squad_pick::in_cone_from;
use crate::status::definitions;
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// A shot in flight (`Shot`), short of what its row in the world's store holds (where it is, where it is going, how
/// long and how far it has flown).
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// Its row in the world's store of shots.
    pub row: usize,
    /// Its projectile type, by its place in the database's types (`def`), and that type's category (`cat`): none for
    /// a shot fired at a point (the reference's -1).
    pub projectile: usize,
    pub category: Option<Category>,
    /// The unit it is fired at, by number, and the hardpoint of that unit it is aimed at, by place (`targetHp`): none
    /// for a shot fired at a point, nor for a homing one whose target is gone until it finds another.
    pub target: Option<u32>,
    pub target_hardpoint: Option<usize>,
    /// The point a shot fired at one flies to and goes off at (`point`), the seconds it waits before it sets off
    /// (`wait`), and whether it has struck a unit (`hitDone`).
    pub point: Option<Point>,
    pub wait: f64,
    pub hit_done: bool,
    /// How far a homing shot aims off its target's centre, in the target's own frame (`ox`, `oy`, `oz`); where it set
    /// off from (`sx`, `sy`, `sz`), and the point it was aimed at; not numbers for a shot fired at a point.
    pub offset: Point,
    pub start: Point,
    pub aim: Point,
    pub fall: f64,
    /// The team of the player who fired it, that player, and the unit that fired it, by number (`from`).
    pub team: i32,
    pub owner: i32,
    pub from: Option<u32>,
    /// A rocket's path.
    pub path: Option<Path>,
    /// What it does where it hits, and to what about it (`damage`, `mult`, `blastRange`, `blastDamage`,
    /// `damageType`), and whether it hurts shields and hull.
    pub damage: f64,
    pub mult: f64,
    pub blast_range: f64,
    pub blast_damage: f64,
    pub damage_type: String,
    pub shields: bool,
    pub hull: bool,
    /// Whether it homes, how fast it turns (radians a second) and how far it looks for a target (`turn`, `scan`); and
    /// whether defences take it for a missile (`missile`).
    pub homing: bool,
    pub turn: f64,
    pub scan: f64,
    pub missile: bool,
}

/// What fires a shot, for how far it strays and the damage type it does: a unit's hardpoint by place, the weapon of
/// its own in use, or an ability (which strays only by the unit's fixed scatter).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gun {
    Hardpoint(usize),
    Weapon,
    Ability,
}

/// A shot to launch, past its projectile and its target (`launch`'s arguments and options).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Firing {
    pub gun: Gun,
    /// The hardpoint of the target it is aimed at, by place, where one is chosen.
    pub target_hardpoint: Option<usize>,
    pub from: Point,
    /// How far it flies, where not 0; the way it fires straight ahead, where it does; the damage it does in place of
    /// its projectile's, where above 0; the shooter's hardpoint whose arc its aim must be in, where any; the cone,
    /// across and up from the shooter's heading, that its aim must be in where it fires neither ahead nor a bomb
    /// (`cone`), where any; and what its damage is multiplied by, where not 0.
    pub range: f64,
    pub forward: Option<f64>,
    pub damage: f64,
    pub cone: Option<usize>,
    pub fire_cone: Option<[f64; 2]>,
    pub mult: f64,
}

impl Firing {
    /// From a gun at a point, no option set.
    pub(crate) const fn new(gun: Gun, from: Point) -> Self {
        Self {
            gun,
            target_hardpoint: None,
            from,
            range: 0.0,
            forward: None,
            damage: 0.0,
            cone: None,
            fire_cone: None,
            mult: 0.0,
        }
    }
}

/// What fires a shot: a unit, by its place among the world's, or a special weapon, by its place among the world's
/// (`isSpecialWeapon`), which has no abilities, guns that stray, bonuses or unit of its own to name as the shot's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shooter {
    Unit(usize),
    Special(usize),
}

/// What came of a launch: none where its projectile has no speed (the reference's `undefined`), none where its aim
/// fell out of the arc it had to be in (`false`), else made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Launched {
    NoSpeed,
    OutOfArc,
    Made,
}

/// The damage a shot does (`shotDamage`): what it is given where above 0, else its projectile's; where that is 0, its
/// blast's where it has a blast.
fn shot_damage(projectile: &Object<'_>, given: f64) -> f64 {
    let damage = if given > 0.0 { given } else { number_or(projectile, "Projectile_Damage", 5.0) };
    if damage != 0.0 {
        return damage;
    }
    let blast = number_or(projectile, "Projectile_Blast_Area_Damage", 0.0);
    if blast > 0.0 && number_or(projectile, "Projectile_Blast_Area_Range", 0.0) > 0.0 { blast } else { 0.0 }
}

/// How a unit moves now (`velocityOf`): along its heading at its speed, and up or down at its pitch where it is a
/// fighter.
fn velocity_of(unit: &Unit) -> Point {
    let (speed, pitch, heading) = (or_zero(unit.speed), or_zero(unit.pitch), or_zero(unit.heading));
    let ahead = libm::cos(pitch) * speed;
    let up = if unit.is_fighter { libm::sin(pitch) * speed } else { 0.0 };
    [libm::cos(heading) * ahead, libm::sin(heading) * ahead, up]
}

/// Where a shot of a speed from a point meets a target aimed at a point on it (`leadOf`): round the circle of its last
/// positions where it has any, else straight on as it moves now.
pub(crate) fn lead_of(from: Point, target: &Unit, at: Point, speed: f64) -> Option<Point> {
    let Some([last, before]) = target.history else {
        return Some(intercept(from, at, velocity_of(target), speed));
    };
    let track = Track { now: [target.x, target.y, target.z], last, before };
    lead_circle(from, &track, [at[0] - target.x, at[1] - target.y, at[2] - or_zero(target.z)], speed)
}

/// How far a unit's shots stray at the least (`fixedScatter`): what the first of its first two abilities in play to
/// override it gives, else twice its type's fixed radius.
fn fixed_scatter(database: &Database, unit: &Unit) -> f64 {
    let definitions = definitions(database, unit);
    for (state, definition) in unit.abilities.iter().zip(&definitions).take(2) {
        let fixed = definition.node.num("Targeting_Fire_Inaccuracy_Fixed_Radius_Override").unwrap_or(0.0);
        if state.active && fixed > 0.0 {
            return fixed;
        }
    }
    type_scatter(database, unit.kind)
}

/// Twice a type's fixed radius of scatter, by its place among the database's types: how far a shooter with no
/// abilities strays at the least.
fn type_scatter(database: &Database, kind: usize) -> f64 {
    let kind = database.types.at(kind);
    or_zero(kind.map_or(0.0, |kind| number_or(&kind, "Targeting_Fire_Inaccuracy_Fixed_Radius", 0.0))) * 2.0
}

/// How far a gun's shots stray at a target of some categories: the first that names one of them, of each of its
/// tables, the widest of those.
fn spread(unit: &Unit, gun: Gun, categories: &[String]) -> f64 {
    let pick = |table: &[(String, f64)]| {
        let named = table.iter().find(|(category, _)| categories.contains(category));
        named.map_or(0.0, |&(_, distance)| distance)
    };
    match gun {
        Gun::Hardpoint(which) => js::max(0.0, pick(&unit.hardpoints[which].inaccuracy)),
        Gun::Weapon => unit
            .own_weapon()
            .map_or(0.0, |weapon| weapon.inaccuracy.iter().fold(0.0, |widest, table| js::max(widest, pick(table)))),
        Gun::Ability => 0.0,
    }
}

impl World {
    /// Where a unit's hardpoint fires from (`firePoint`): its place on the unit. Fire bones come with models.
    #[must_use]
    pub fn fire_point(&self, place: usize, which: usize) -> Point {
        let unit = &self.units[place];
        place_on_unit(unit, unit.hardpoints[which].local, unit.heading)
    }

    /// Fires a unit's hardpoint at its target (`fireHardpoint`), at the hardpoint of it set, else, where `cone` and
    /// the target has hardpoints that carry its health, at its nearest: straight ahead where it fires so, else, where
    /// `cone`, only within its arc. Whether it fired: not where its aim fell out of its arc.
    pub(crate) fn fire_hardpoint(&mut self, database: &Database, place: usize, which: usize, cone: bool) -> bool {
        let from = self.fire_point(place, which);
        let unit = &self.units[place];
        let hardpoint = &unit.hardpoints[which];
        let Some(target) = hardpoint.target.and_then(|id| self.place_of(id)) else { return false };
        let other = &self.units[target];
        let aimed = hardpoint.target_hardpoint.map(|(_, aimed)| aimed);
        let near = || nearest_hardpoint(other, [unit.x, unit.y, or_zero(unit.z)]);
        let target_hardpoint = aimed.or_else(|| if cone && other.hardpoints_driven { near() } else { None });
        let forward = hardpoint.forward.then_some(unit.heading + hardpoint.facing);
        let firing = Firing {
            target_hardpoint,
            range: hardpoint.range,
            forward,
            damage: hardpoint.projectile_damage,
            cone: (forward.is_none() && cone).then_some(which),
            ..Firing::new(Gun::Hardpoint(which), from)
        };
        let Some(projectile) = hardpoint.projectile.and_then(|projectile| database.types.at(projectile)) else {
            return false;
        };
        self.launch(database, &projectile, Shooter::Unit(place), target, firing) != Launched::OutOfArc
    }

    /// Launches a shot of a projectile from a unit at another (`launch`). It is aimed at the hardpoint given, else,
    /// where the target's hardpoints carry its health, the one the shooter's priority set picks; it leads the target
    /// where that is within the projectile's flight and the target's size, else aims at it; one that must stay within
    /// a hardpoint's arc does not fire where its aim is out of it. It strays as its gun and the shooter's fixed
    /// scatter say, where its category strays; a bomb sets off along the shooter's heading and one that fires ahead
    /// along that way, straying none. It flies its range, else its projectile's, and the target's size and the height
    /// between them; it carries the shooter's damage bonus and the multiplier given. A unit that shows itself firing
    /// is shown to the target's team. A special weapon fires as a unit with none of these would, heading nowhere, and
    /// the shot names no unit as the one that fired it.
    pub(crate) fn launch(
        &mut self,
        database: &Database,
        projectile: &Object<'_>,
        shooter: Shooter,
        target: usize,
        firing: Firing,
    ) -> Launched {
        let speed = number_or(projectile, "Max_Speed", 20.0) * STEPS_PER_SECOND;
        let flies = speed > 0.0;
        if !flies {
            return Launched::NoSpeed;
        }
        let other = &self.units[target];
        let (kind, player, heading, damage_bonus) = match shooter {
            Shooter::Unit(place) => {
                let unit = &self.units[place];
                (unit.kind, unit.player, or_zero(unit.heading), unit.bonus.damage * unit.mods.damage_dealt)
            }
            Shooter::Special(at) => {
                let weapon = &self.special_weapons[at];
                (weapon.kind, weapon.player, or_zero(weapon.heading), 1.0)
            }
        };
        let from = firing.from;
        let target_hardpoint = firing.target_hardpoint.or_else(|| {
            let set = match shooter {
                Shooter::Unit(place) => self.set_of(database, &self.units[place]),
                Shooter::Special(_) => {
                    database.types.at(kind).and_then(|kind| priority_set(&self.priority_sets, &kind))
                }
            };
            pick_hardpoint(other, [from[0], from[1]], set).filter(|_| other.hardpoints_driven)
        });
        let category = category_of(projectile);
        let at = target_hardpoint
            .map_or([other.x, other.y, other.z], |which| hardpoint_place(other, &other.hardpoints[which]));
        let flight = number_or(projectile, "Projectile_Max_Flight_Distance", 2000.0);
        let lead = lead_of(from, other, at, speed).filter(|lead| {
            js::hypot(&[lead[0] - at[0], lead[1] - at[1], lead[2] - at[2]]) <= flight + or_zero(other.hit_radius)
        });
        let lead = lead.unwrap_or(at);
        let unit = match shooter {
            Shooter::Unit(place) => Some(&self.units[place]),
            Shooter::Special(_) => None,
        };
        if let (Some(which), Some(unit)) = (firing.cone, unit)
            && !Arc::of(unit, &unit.hardpoints[which]).holds(lead)
        {
            return Launched::OutOfArc;
        }
        let distance = js::hypot(&[lead[0] - from[0], lead[1] - from[1], lead[2] - from[2]]);
        let categories = database.types.at(other.kind).map(|kind| database.categories(&kind)).unwrap_or_default();
        let spread = unit.map_or(0.0, |unit| spread(unit, firing.gun, &categories));
        let reach = match unit {
            Some(unit) if firing.gun == Gun::Weapon => {
                let kind = database.types.at(unit.kind);
                let own = kind.map_or(0.0, |kind| number_or(&kind, "Targeting_Max_Attack_Distance", 0.0));
                [own, unit.attack_range, firing.range].into_iter().find(|&reach| truthy(reach)).unwrap_or(distance)
            }
            _ if truthy(firing.range) => firing.range,
            _ => distance,
        };
        let scatter = unit.map_or_else(|| type_scatter(database, kind), |unit| fixed_scatter(database, unit));
        let mut off = inaccuracy(&mut self.random, distance, spread * 2.0, reach, scatter, true);
        let aim = if aims_off(category) { [0, 1, 2].map(|axis| lead[axis] + off[axis]) } else { lead };
        if let (Some([yaw, pitch]), Shooter::Unit(place)) = (firing.fire_cone, shooter)
            && firing.forward.is_none()
            && category != Category::Bomb
            && !in_cone_from(&self.units[place], from, aim, yaw, pitch, f64::INFINITY)
        {
            return Launched::OutOfArc;
        }
        let mut direction = [aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]];
        if category == Category::Bomb {
            direction = [libm::cos(heading), libm::sin(heading), 0.0];
        }
        if let Some(forward) = firing.forward {
            direction = [libm::cos(forward), libm::sin(forward), 0.0];
            off = [0.0; 3];
        }
        let length = js::hypot(&direction);
        let length = if truthy(length) { length } else { 1.0 };
        let heading = direction.map(|axis| axis / length);
        let homing = category == Category::Missile;
        let range = if truthy(firing.range) { firing.range } else { flight };
        let reach = range + or_zero(other.hit_radius) + (at[2] - from[2]).abs();
        let mult = damage_bonus * if truthy(firing.mult) { firing.mult } else { 1.0 };
        let turned = -or_zero(other.heading);
        let (cos, sin) = (libm::cos(turned), libm::sin(turned));
        let offset = if homing { [off[0] * cos - off[1] * sin, off[0] * sin + off[1] * cos, off[2]] } else { [0.0; 3] };
        let rocket = matches!(category, Category::Rocket | Category::MptlRocket);
        let path = rocket.then(|| rocket_path(projectile, from, heading, aim, None, &mut self.random));
        let other = &self.units[target];
        let unit = match shooter {
            Shooter::Unit(place) => Some(&self.units[place]),
            Shooter::Special(_) => None,
        };
        let team = self.player(player).map_or(-1, |player| player.team);
        let own_type = match (firing.gun, unit) {
            (Gun::Hardpoint(which), Some(unit)) => unit.hardpoints[which].damage_type.as_str(),
            (Gun::Weapon, Some(unit)) => unit.own_weapon().map_or("", |weapon| weapon.damage_type.as_str()),
            _ => "",
        };
        let damage_type = if own_type.is_empty() { projectile.str("Damage_Type") } else { own_type }.to_owned();
        let plain = !homing
            && path.is_none()
            && !matches!(category, Category::Bomb | Category::ClusterBomb)
            && !(category == Category::Default
                && projectile.bool("Explode_When_Reached_Target_Radius").unwrap_or(false));
        let id = self.next_shot;
        self.next_shot += 1;
        let row = self.shots.take(Launch {
            id,
            x: from[0],
            y: from[1],
            z: from[2],
            vx: heading[0] * speed,
            vy: heading[1] * speed,
            vz: heading[2] * speed,
            speed,
            reach,
            life: number_or(projectile, "Projectile_Max_Lifetime", 0.0),
            kind: if plain { ShotKind::Plain } else { ShotKind::General },
            team: Some(team),
            homing,
        });
        let shot = Shot {
            row,
            projectile: projectile.place(),
            category: Some(category),
            target: Some(other.id),
            target_hardpoint,
            point: None,
            wait: 0.0,
            hit_done: false,
            offset,
            start: from,
            aim,
            fall: 0.0,
            team,
            owner: player,
            from: unit.map(|unit| unit.id),
            path,
            damage: shot_damage(projectile, firing.damage) * mult,
            mult,
            blast_range: number_or(projectile, "Projectile_Blast_Area_Range", 0.0),
            blast_damage: number_or(projectile, "Projectile_Blast_Area_Damage", 0.0),
            damage_type,
            shields: projectile.bool("Projectile_Does_Shield_Damage").unwrap_or(true),
            hull: projectile.bool("Projectile_Does_Hitpoint_Damage").unwrap_or(true),
            homing,
            turn: number_or(projectile, "Max_Rate_Of_Turn", 0.0) * STEPS_PER_SECOND * DEGREE,
            scan: number_or(projectile, "Projectile_Max_Scan_Range", 0.0),
            missile: homing || {
                let named = projectile.str("Projectile_Category").to_uppercase();
                ["MISSILE", "TORPEDO", "ROCKET", "BOMB"].iter().any(|kind| named.contains(kind))
            },
        };
        self.projectiles.push(shot);
        if let Shooter::Unit(place) = shooter
            && self.units[place].reveals_firing
        {
            self.fired_on(database, place, target);
        }
        Launched::Made
    }

    /// Fires a shot of a projectile from a unit at a point (`launchPoint`), setting off from `from` after `wait`
    /// seconds: it flies straight to the point at its projectile's speed, but no slower than 60 a second, homes on
    /// nothing and hits nothing on its way, and goes off there; it carries the unit's damage bonus.
    pub fn launch_point(&mut self, projectile: &Object<'_>, shooter: usize, from: Point, to: Point, wait: f64) {
        let speed = js::max(60.0, number_or(projectile, "Max_Speed", 12.0) * STEPS_PER_SECOND);
        let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length = js::hypot(&way);
        let length = if truthy(length) { length } else { 1.0 };
        let unit = &self.units[shooter];
        let team = self.team_of(unit).unwrap_or(-1);
        let mult = unit.bonus.damage * unit.mods.damage_dealt;
        let id = self.next_shot;
        self.next_shot += 1;
        let row = self.shots.take(Launch {
            id,
            x: from[0],
            y: from[1],
            z: from[2],
            vx: way[0] / length * speed,
            vy: way[1] / length * speed,
            vz: way[2] / length * speed,
            speed,
            reach: length + 50.0,
            life: 0.0,
            kind: ShotKind::General,
            team: Some(team),
            homing: false,
        });
        let unset = [f64::NAN; 3];
        self.projectiles.push(Shot {
            row,
            projectile: projectile.place(),
            category: None,
            target: None,
            target_hardpoint: None,
            point: Some(to),
            wait,
            hit_done: false,
            offset: [0.0; 3],
            start: unset,
            aim: unset,
            fall: f64::NAN,
            team,
            owner: unit.player,
            from: None,
            path: None,
            damage: number_or(projectile, "Projectile_Damage", 20.0) * mult,
            mult,
            blast_range: number_or(projectile, "Projectile_Blast_Area_Range", 0.0),
            blast_damage: number_or(projectile, "Projectile_Blast_Area_Damage", 0.0),
            damage_type: projectile.str("Damage_Type").to_owned(),
            shields: projectile.bool("Projectile_Does_Shield_Damage").unwrap_or(true),
            hull: projectile.bool("Projectile_Does_Hitpoint_Damage").unwrap_or(true),
            homing: false,
            turn: 0.0,
            scan: f64::NAN,
            missile: true,
        });
    }
}
