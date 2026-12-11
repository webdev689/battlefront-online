//! What a unit's hardpoints aim at (`sim.js`'s `hardpointTarget`, `aimHardpoint`, `canBear` and the firing arc), and
//! the hardpoints of a target a shot is aimed at (`pickHardpoint`, `nearestHp`, `orderHp`). Without models a
//! hardpoint sits at its unit's centre and fires from there; turrets that turn, frames and fire bones come with
//! models. Direct control, gunners, pilots and a captained ship firing over its deck come with their modes.

use tactical::{Point, priority_of, priority_set};
use xml::{Database, PrioritySet};

use crate::hardpoint::{FireRules, Hardpoint};
use crate::numbers::{or_zero, truthy};
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// A point on a unit from its own forward, left and up: turned by its bank, then its pitch, then a heading
/// (`placeOnUnit`).
#[must_use]
pub fn place_on_unit(unit: &Unit, local: Point, heading: f64) -> Point {
    let [mut forward, mut left, mut up] = local;
    if truthy(unit.roll) {
        let (cos_roll, sin_roll) = (libm::cos(unit.roll), libm::sin(unit.roll));
        let leaned = left * cos_roll + up * sin_roll;
        up = up * cos_roll - left * sin_roll;
        left = leaned;
    }
    if truthy(unit.pitch) {
        let (cos_pitch, sin_pitch) = (libm::cos(unit.pitch), libm::sin(unit.pitch));
        let tilted = forward * cos_pitch - up * sin_pitch;
        up = forward * sin_pitch + up * cos_pitch;
        forward = tilted;
    }
    let (cos, sin) = (libm::cos(heading), libm::sin(heading));
    [unit.x + cos * forward - sin * left, unit.y + sin * forward + cos * left, or_zero(unit.z) + up]
}

/// Where a hardpoint is now (`worldPos`).
#[must_use]
pub fn hardpoint_place(unit: &Unit, hardpoint: &Hardpoint) -> Point {
    place_on_unit(unit, hardpoint.local, unit.heading)
}

/// A hardpoint's firing arc as it stands now (`arcOf`): where it fires from, and which ways, from its unit's pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    cos: f64,
    sin: f64,
    pitch: f64,
    roll: f64,
    place: Point,
    cos_facing: f64,
    sin_facing: f64,
    turret: bool,
    turret_limit: f64,
    cone_half: f64,
    cone_up: f64,
}

impl Arc {
    /// A hardpoint's (`arcOf`).
    #[must_use]
    pub fn of(unit: &Unit, hardpoint: &Hardpoint) -> Self {
        let heading = unit.heading;
        Self {
            cos: libm::cos(heading),
            sin: libm::sin(heading),
            pitch: or_zero(unit.pitch),
            roll: or_zero(unit.roll),
            place: place_on_unit(unit, hardpoint.local, heading),
            cos_facing: libm::cos(hardpoint.facing),
            sin_facing: libm::sin(hardpoint.facing),
            turret: hardpoint.turret >= 0.0,
            turret_limit: hardpoint.turret,
            cone_half: hardpoint.cone_half,
            cone_up: hardpoint.cone_up,
        }
    }

    /// Whether a point is in it (`inArc`): brought into the unit's own frame, its pitch then its bank undone, then
    /// the hardpoint's; a turret's within the way it turns either way, else within the cone across and up.
    #[must_use]
    pub fn holds(&self, point: Point) -> bool {
        let (dx, dy) = (point[0] - self.place[0], point[1] - self.place[1]);
        let (mut ahead, mut aside, mut up) =
            (self.cos * dx + self.sin * dy, self.cos * dy - self.sin * dx, point[2] - self.place[2]);
        if truthy(self.pitch) {
            let (cos_pitch, sin_pitch) = (libm::cos(self.pitch), libm::sin(self.pitch));
            let forward = ahead * cos_pitch + up * sin_pitch;
            up = up * cos_pitch - ahead * sin_pitch;
            ahead = forward;
        }
        if truthy(self.roll) {
            let (cos_roll, sin_roll) = (libm::cos(self.roll), libm::sin(self.roll));
            let left = aside * cos_roll - up * sin_roll;
            up = aside * sin_roll + up * cos_roll;
            aside = left;
        }
        let x = ahead * self.cos_facing + aside * self.sin_facing;
        let y = aside * self.cos_facing - ahead * self.sin_facing;
        let yaw = if truthy(x) || truthy(y) { libm::atan2(y, x) } else { 0.0 };
        if self.turret {
            return yaw.abs() <= self.turret_limit;
        }
        if yaw.abs() > self.cone_half {
            return false;
        }
        libm::atan2(up, js::hypot(&[x, y])).abs() <= self.cone_up
    }
}

/// Whether a hardpoint may not fire at a unit (`restricted`): it names the unit's size class or one of its type's
/// categories among those it fires at only.
pub(crate) fn restricted(database: &Database, hardpoint: &Hardpoint, target: &Unit) -> bool {
    if hardpoint.restrict.is_empty() {
        return false;
    }
    if hardpoint.restrict.iter().any(|category| category == target.size_class) {
        return true;
    }
    let categories = database.types.at(target.kind).map(|kind| database.categories(&kind)).unwrap_or_default();
    categories.iter().any(|category| hardpoint.restrict.contains(category))
}

/// Whether a hardpoint at a place on the plane, with its arc, bears on a unit (`bearsFrom`): not restricted from it,
/// within its reach to the unit's edge and not within its least reach, and the unit or one of its live hardpoints in
/// its arc.
#[must_use]
pub fn bears_from(database: &Database, hardpoint: &Hardpoint, target: &Unit, place: [f64; 2], arc: &Arc) -> bool {
    if restricted(database, hardpoint, target) {
        return false;
    }
    let (dx, dy) = (target.x - place[0], target.y - place[1]);
    let reach = hardpoint.range + target.hit_radius;
    if dx * dx + dy * dy > reach * reach {
        return false;
    }
    if hardpoint.min_range > 0.0 && dx * dx + dy * dy < hardpoint.min_range * hardpoint.min_range {
        return false;
    }
    if arc.holds([target.x, target.y, or_zero(target.z)]) {
        return true;
    }
    let live = target.hardpoints.iter().filter(|other| other.alive);
    live.map(|other| hardpoint_place(target, other)).any(|place| arc.holds(place))
}

/// Whether a unit's hardpoint bears on another unit now (`canBear`).
#[must_use]
pub fn can_bear(database: &Database, unit: &Unit, hardpoint: &Hardpoint, target: &Unit) -> bool {
    let [x, y, _] = hardpoint_place(unit, hardpoint);
    bears_from(database, hardpoint, target, [x, y], &Arc::of(unit, hardpoint))
}

/// The hardpoint of a unit nearest a point, of those live and targetable (`nearestHp`), by its place.
#[must_use]
pub fn nearest_hardpoint(target: &Unit, from: Point) -> Option<usize> {
    let (mut best, mut best_distance) = (None, f64::INFINITY);
    for (which, hardpoint) in target.hardpoints.iter().enumerate() {
        if !hardpoint.alive || !hardpoint.targetable {
            continue;
        }
        let [x, y, z] = hardpoint_place(target, hardpoint);
        let distance = (x - from[0]) * (x - from[0]) + (y - from[1]) * (y - from[1]) + (z - from[2]) * (z - from[2]);
        if distance < best_distance {
            (best, best_distance) = (Some(which), distance);
        }
    }
    best
}

/// The hardpoint of a unit a shot from a point is aimed at (`pickHardpoint`), by its place: of those live and
/// destroyable and not excluded by the shooter's priority set, first by the place of its kind among those the set
/// aims at first (after them those it names not, where it names any), then the nearest on the plane.
#[must_use]
pub fn pick_hardpoint(target: &Unit, from: [f64; 2], set: Option<&PrioritySet>) -> Option<usize> {
    let order = set.map(|set| &set.hard_points).filter(|order| !order.is_empty());
    let (mut best, mut best_distance, mut best_rank) = (None, f64::INFINITY, f64::INFINITY);
    for (which, hardpoint) in target.hardpoints.iter().enumerate() {
        if !hardpoint.alive || !hardpoint.destroyable {
            continue;
        }
        let kind = hardpoint.kind.strip_prefix("HARD_POINT_").unwrap_or(&hardpoint.kind);
        if set.is_some_and(|set| set.no_hard_points.contains(kind)) {
            continue;
        }
        let rank = order.map_or(0.0, |order| {
            #[expect(clippy::cast_precision_loss, reason = "a list's place, far below 2^52")]
            order.iter().position(|named| named == kind).map_or(1e18, |place| (place + 1) as f64)
        });
        let [x, y, _] = hardpoint_place(target, hardpoint);
        let distance = (x - from[0]) * (x - from[0]) + (y - from[1]) * (y - from[1]);
        if rank < best_rank || (rank == best_rank && distance < best_distance) {
            (best, best_distance, best_rank) = (Some(which), distance, rank);
        }
    }
    best
}

impl World {
    /// The priority set a unit picks targets by (`setOf`): its type's. Sets the AI's plans give come with them.
    pub(crate) fn set_of<'s>(&'s self, database: &Database, unit: &Unit) -> Option<&'s PrioritySet> {
        priority_set(&self.priority_sets, &database.types.at(unit.kind)?)
    }

    /// The hardpoint of a unit another's attack aims at (`orderHp`): the one it aimed at while that lives, else the
    /// one picked from where it stands.
    pub(crate) fn order_hardpoint(&mut self, database: &Database, place: usize, target: usize) -> Option<usize> {
        let (unit, other) = (&self.units[place], &self.units[target]);
        if let Some((id, which)) = unit.order_hardpoint
            && id == other.id
            && other.hardpoints.get(which).is_some_and(|hardpoint| hardpoint.alive)
        {
            return Some(which);
        }
        let picked = pick_hardpoint(other, [unit.x, unit.y], self.set_of(database, unit));
        self.units[place].order_hardpoint = picked.map(|which| (other.id, which));
        picked
    }

    /// Sets a unit's hardpoint on a target (`aimHardpoint`), and on a hardpoint of it, while that is within the
    /// hardpoint's reach and 40 more on the plane: the one the unit's attack was ordered at while that lives and is of
    /// the target; else, where the target is the attack's and has hardpoints that carry its health, the one the
    /// attack aims at.
    pub(crate) fn aim_hardpoint(&mut self, database: &Database, place: usize, which: usize, target: usize) {
        let ordered = self.ordered_target(place).is_some_and(|(ordered, _)| ordered == target);
        let other = &self.units[target];
        let kept = self.units[place].target_hp.filter(|&(id, picked)| {
            id == other.id && other.hardpoints.get(picked).is_some_and(|hardpoint| hardpoint.alive)
        });
        let picked = match kept {
            Some((_, picked)) => Some(picked),
            None if ordered && self.units[target].hardpoints_driven => self.order_hardpoint(database, place, target),
            None => None,
        };
        let (unit, other) = (&self.units[place], &self.units[target]);
        let hardpoint = &unit.hardpoints[which];
        let picked = picked.filter(|&picked| {
            let ([x, y, _], [to_x, to_y, _]) =
                (hardpoint_place(unit, hardpoint), hardpoint_place(other, &other.hardpoints[picked]));
            let reach = hardpoint.range + 40.0;
            let far = (to_x - x) * (to_x - x) + (to_y - y) * (to_y - y) > reach * reach;
            !far
        });
        let id = other.id;
        let hardpoint = &mut self.units[place].hardpoints[which];
        hardpoint.target = Some(id);
        hardpoint.target_hardpoint = picked.map(|picked| (id, picked));
    }

    /// The unit a hardpoint fires at (`hardpointTarget`), by its place. One fired only where a player sets it bears on
    /// the unit set, while that lives. Otherwise the unit's attack's target, where it is the unit's live target and the
    /// hardpoint bears on it; else, where the unit may open fire and the hardpoint may now (as its rules say, or an
    /// AI's that recharges within the cutoff), the unit it held while that bears on it and ranks first or it is not
    /// yet time to look again; else, once each half second, the best of the enemies the unit lists that it bears on.
    pub(crate) fn hardpoint_target(&mut self, database: &Database, place: usize, which: usize) -> Option<usize> {
        let live =
            |world: &Self, id: Option<u32>| id.and_then(|id| world.place_of(id)).filter(|&at| !world.units[at].dead);
        let bears = |world: &Self, target: usize| {
            let unit = &world.units[place];
            can_bear(database, unit, &unit.hardpoints[which], &world.units[target])
        };
        let hardpoint = &self.units[place].hardpoints[which];
        if hardpoint.rules.is_some_and(|rules| rules.manual) {
            let manual = live(self, hardpoint.manual);
            if manual.is_none() && hardpoint.manual.is_some() {
                let hardpoint = &mut self.units[place].hardpoints[which];
                (hardpoint.manual, hardpoint.manual_by) = (None, None);
            }
            return manual.filter(|&manual| bears(self, manual));
        }
        let unit = &self.units[place];
        let ordered = self.ordered_target(place).map(|(ordered, _)| ordered);
        let ordered =
            ordered.filter(|&ordered| unit.target == Some(self.units[ordered].id) && !self.units[ordered].dead);
        if let Some(ordered) = ordered.filter(|&ordered| bears(self, ordered)) {
            return Some(ordered);
        }
        if unit.no_opportunity {
            return None;
        }
        let rules = match hardpoint.rules {
            Some(rules) => rules,
            None => {
                let definition = database.hardpoints.at(hardpoint.definition)?;
                *self.units[place].hardpoints[which].rules.insert(FireRules::of(&definition))
            }
        };
        if rules.manual {
            return self.hardpoint_target(database, place, which);
        }
        let (unit, hardpoint) = (&self.units[place], &self.units[place].hardpoints[which]);
        let human = self.player(unit.player).is_some_and(|player| player.human);
        let cutoff = number_or(&database.constants(), "Hardpoint_Recharge_Cutoff_For_Opportunity_Fire", 3.0);
        let slow = hardpoint.recharge_max > cutoff;
        let allowed = if ordered.is_some() { rules.busy } else { rules.idle };
        if !allowed && (human || slow) {
            return None;
        }
        self.best_target(database, place, which, ordered)
    }

    /// The target a hardpoint picks for itself (`hardpointTarget`'s search), by place: the unit it held where that
    /// still bears on it and ranks first, or until it is time to look again; then the enemy ranked best, the nearest
    /// among the best, that is within its reach to its edge and that it bears on, a held target staying unless one
    /// ranks above it.
    fn best_target(
        &mut self,
        database: &Database,
        place: usize,
        which: usize,
        ordered: Option<usize>,
    ) -> Option<usize> {
        let (unit, hardpoint) = (&self.units[place], &self.units[place].hardpoints[which]);
        let set = self.set_of(database, unit);
        let rank = |other: &Unit| {
            set.map_or(1.0, |set| {
                database.types.at(other.kind).map_or(f64::INFINITY, |of| priority_of(database, set, &of))
            })
        };
        let held = hardpoint.target.and_then(|id| self.place_of(id)).filter(|&held| {
            let other = &self.units[held];
            !other.dead && Some(held) != ordered && can_bear(database, unit, hardpoint, other)
        });
        let look_at = or_zero(hardpoint.look_at.unwrap_or(0.0));
        if let Some(held) = held
            && (rank(&self.units[held]) == 1.0 || self.time < look_at)
        {
            return Some(held);
        }
        if self.time < look_at {
            return None;
        }
        let [x, y, _] = hardpoint_place(unit, hardpoint);
        let arc = Arc::of(unit, hardpoint);
        let distance = |other: &Unit| (other.x - x) * (other.x - x) + (other.y - y) * (other.y - y);
        let (mut best, mut best_rank, mut best_distance) = match held {
            Some(held) => (Some(held), rank(&self.units[held]), distance(&self.units[held])),
            None => (None, f64::INFINITY, f64::INFINITY),
        };
        for &id in &unit.enemies {
            let Some(enemy) = self.place_of(id).filter(|&enemy| Some(enemy) != held) else { continue };
            let other = &self.units[enemy];
            let reach = hardpoint.range + other.hit_radius;
            if other.dead || distance(other) > reach * reach {
                continue;
            }
            let other_rank = rank(other);
            let worse = other_rank > best_rank
                || (other_rank == best_rank && (best == held || distance(other) >= best_distance));
            if other_rank < 0.0 || (best.is_some() && worse) {
                continue;
            }
            if bears_from(database, hardpoint, other, [x, y], &arc) {
                (best, best_rank, best_distance) = (Some(enemy), other_rank, distance(other));
            }
        }
        self.units[place].hardpoints[which].look_at = Some(self.time + 0.5);
        best
    }
}
