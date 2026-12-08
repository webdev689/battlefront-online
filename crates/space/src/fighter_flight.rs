//! A fighter's flight for one step (`fighterflight.js`): first a look ahead for obstacles to steer round, then the
//! turn, climb and speed toward where it is going. The reference packs fighters and obstacles into columns of
//! numbers to share them with job threads; a room has none, so they are records here, and every obstacle's
//! collision mesh is at hand. Where a number may be none it is NaN, as the reference keeps it.

use crate::numbers::{STEPS_PER_SECOND, clamp, or_zero, sign, truthy};
use libm::{atan2, cos, sin};
use models::Collision;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The size of the probe grid's square cells, in map units (`PROBE_CELL`).
pub const PROBE_CELL: f64 = 1024.0;

/// How far a fighter must turn before it loops over instead, and how near its bearing a loop ends.
const LOOP_OVER: f64 = 170.0 * PI / 180.0;
const LOOP_KEEP: f64 = PI / 2.0;

/// How long a fighter goes on steering clear once it last saw an obstacle ahead, in seconds.
const AVOID_TIME: f64 = 15.0 / STEPS_PER_SECOND;

/// An angle brought into -π to π, as the reference brings it (`wrapAngle`).
pub fn wrap_angle(angle: f64) -> f64 {
    let angle = angle % TAU;
    if angle > PI {
        angle - TAU
    } else if angle < -PI {
        angle + TAU
    } else {
        angle
    }
}

/// A fighter in flight (a row of `F`): where it is and how it is turned, its speed, and its type's handling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// Its unit's id: an obstacle of the same id is itself.
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    /// NaN where none is set.
    pub pitch: f64,
    pub roll: f64,
    pub speed: f64,
    pub turn_rate: f64,
    /// Its own acceleration, NaN where it has none, and its type's thrust, which comes first where it has one.
    pub acceleration: f64,
    pub thrust: f64,
    /// How fast it climbs and rolls, and how far it banks into a turn, as `World.flight` reckons them.
    pub lift: f64,
    pub roll_rate: f64,
    pub bank: f64,
    /// The way it is looping: 1 up, -1 down; NaN where it is not.
    pub looping: f64,
    /// How long it goes on steering clear of an obstacle; NaN where it has not met one.
    pub avoiding: f64,
    /// Set where a loop has turned it over.
    pub flipped: bool,
    /// The time its turn takes to build to full (Space Battlefront's weighted turns; 0 turns at once), and how fast
    /// it is turning.
    pub spin: f64,
    pub yaw_rate: f64,
}

/// Where a fighter asked to fly this step (`FighterMoves.request`): its goal, whose height is NaN where it set
/// none and the height to fly at then; the speed it wants, and once an obstacle is ahead (NaN for no change); how
/// much harder than its type it may turn; whether it may loop; and whether it leads its squadron.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Course {
    pub goal: [f64; 3],
    pub goal_height: f64,
    pub want: f64,
    pub want_if_hit: f64,
    pub turn_factor: f64,
    pub loop_allowed: bool,
    pub leader: bool,
}

/// Something a fighter steers round (a row of `O`), posed as the step began.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle<'a> {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub pitch: f64,
    pub roll: f64,
    pub scale: f64,
    /// Its box on the map, centre then half sizes (`World.cullOf`): a fighter farther than a step off it passes.
    pub cull: Option<[f64; 6]>,
    /// Its model's COLLISIONBOX, lowest corner then highest; where it has none, its collision mesh, if any.
    pub look_box: Option<[f64; 6]>,
    pub mesh: Option<&'a Collision>,
}

/// The obstacles near each map cell (`World.obstacleGrid`), filed by the world each step; a fighter looks only at
/// those filed in the cell it is in, in the order they were filed.
#[derive(Debug, Clone, Default)]
pub struct ProbeGrid {
    cells: HashMap<[u64; 2], Vec<usize>>,
}

impl ProbeGrid {
    pub fn new() -> Self {
        Self::default()
    }

    /// The cell a coordinate falls in.
    pub fn cell(coordinate: f64) -> f64 {
        (coordinate / PROBE_CELL).floor()
    }

    /// Forgets every obstacle filed.
    pub fn clear(&mut self) {
        self.cells.values_mut().for_each(Vec::clear);
    }

    /// Files the obstacle at `obstacle` in the world's list in a cell; a cell not finite holds nothing.
    pub fn file(&mut self, cell_x: f64, cell_y: f64, obstacle: usize) {
        if let Some(key) = key(cell_x, cell_y) {
            self.cells.entry(key).or_default().push(obstacle);
        }
    }

    /// The obstacles filed in a cell, in the order they were filed.
    pub fn filed(&self, cell_x: f64, cell_y: f64) -> &[usize] {
        key(cell_x, cell_y).and_then(|key| self.cells.get(&key)).map_or(&[], Vec::as_slice)
    }
}

/// A cell's key: its coordinates' bits, -0 as 0.
fn key(cell_x: f64, cell_y: f64) -> Option<[u64; 2]> {
    (cell_x.is_finite() && cell_y.is_finite()).then(|| [(cell_x + 0.0).to_bits(), (cell_y + 0.0).to_bits()])
}

/// The space fighters fly in for a step: the map's bounds, the step's length in seconds, and the obstacles.
#[derive(Debug, Clone, Copy)]
pub struct Airspace<'a> {
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub step: f64,
    pub obstacles: &'a [Obstacle<'a>],
    pub grid: &'a ProbeGrid,
}

/// Moves a fighter a step on its course, steering round what is ahead (`moveFighter`).
pub fn move_fighter(airspace: &Airspace, flight: &mut Flight, course: &Course) {
    let [mut goal_x, mut goal_y, mut goal_z] = course.goal;
    let mut want = course.want;
    if goal_z.is_nan() {
        goal_z = course.goal_height;
    }
    if let Some(away) = probe(airspace, flight, course.leader) {
        [goal_x, goal_y, goal_z] = away.goal;
        if away.hit && !course.want_if_hit.is_nan() {
            want = course.want_if_hit;
        }
    }
    fly_toward(airspace, flight, [goal_x, goal_y, goal_z], want, course.turn_factor, course.loop_allowed);
}

/// Where to steer instead of the goal: away from an obstacle just seen ahead, or on as it heads while still
/// steering clear.
struct Away {
    goal: [f64; 3],
    hit: bool,
}

/// What a look along a segment found of an obstacle.
enum Look {
    Miss,
    /// The segment starts inside its look box.
    Inside,
    /// It is ahead, within the segment.
    Ahead,
}

/// A point on the map in an obstacle's model (`toModel`, `meshTransform`): moved to it, turned back by its heading,
/// pitch and roll, and scaled.
fn to_model(obstacle: &Obstacle, x: f64, y: f64, z: f64) -> [f64; 3] {
    let shrink = 1.0 / if truthy(obstacle.scale) { obstacle.scale } else { 1.0 };
    let angle = -(or_zero(obstacle.heading) + FRAC_PI_2);
    let (cosine, sine) = (cos(angle), sin(angle));
    let (pitch, roll) = (or_zero(obstacle.pitch), or_zero(obstacle.roll));
    let (x, y, z) = (x - obstacle.x, y - obstacle.y, z - obstacle.z);
    let (mut along, mut across, mut up) = (x * cosine - y * sine, x * sine + y * cosine, z);
    if pitch != 0.0 {
        let (cosine, sine) = (cos(pitch), sin(pitch));
        (across, up) = (across * cosine - up * sine, across * sine + up * cosine);
    }
    if roll != 0.0 {
        let (cosine, sine) = (cos(-roll), sin(-roll));
        (along, up) = (along * cosine + up * sine, -along * sine + up * cosine);
    }
    [along * shrink, across * shrink, up * shrink]
}

/// Where the segment from `from` to `to` meets an obstacle (`lookStep`).
fn look(obstacle: &Obstacle, from: [f64; 3], to: [f64; 3]) -> Look {
    let start = to_model(obstacle, from[0], from[1], from[2]);
    let end = to_model(obstacle, to[0], to[1], to[2]);
    let Some(look_box) = obstacle.look_box else {
        let Some(mesh) = obstacle.mesh else {
            return Look::Miss;
        };
        let way = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
        return mesh.hit(start, way).map_or(Look::Miss, |_| Look::Ahead);
    };
    if (0..3).all(|axis| start[axis] >= look_box[axis] && start[axis] <= look_box[axis + 3]) {
        return Look::Inside;
    }
    let (mut enter, mut leave) = (0.0, 1.0);
    for axis in 0..3 {
        let (place, way) = (start[axis], end[axis] - start[axis]);
        if way.abs() < 1e-12 {
            if place < look_box[axis] || place > look_box[axis + 3] {
                return Look::Miss;
            }
            continue;
        }
        let mut near = (look_box[axis] - place) / way;
        let mut far = (look_box[axis + 3] - place) / way;
        if near > far {
            (near, far) = (far, near);
        }
        if near > enter {
            enter = near;
        }
        if far < leave {
            leave = far;
        }
        if enter > leave {
            return Look::Miss;
        }
    }
    if enter < 1.0 { Look::Ahead } else { Look::Miss }
}

/// The look ahead (`probe`): along the way it heads, as far as it turns in two seconds, twice that for a leader,
/// at the first obstacle filed in its cell, not itself, whose map box it is within a step of.
fn probe(airspace: &Airspace, flight: &mut Flight, leader: bool) -> Option<Away> {
    let pitch = or_zero(flight.pitch);
    let flat = cos(pitch);
    let ahead = [cos(flight.heading) * flat, sin(flight.heading) * flat, sin(pitch)];
    let (speed, x, y, z) = (flight.speed, flight.x, flight.y, flight.z);
    let reach = speed * (2.0 / js::max(0.05, flight.turn_rate)) * if leader { 2.0 } else { 1.0 };
    let mut hit = None;
    if reach >= 1.0 {
        let step = speed / STEPS_PER_SECOND;
        let to = [x + ahead[0] * reach, y + ahead[1] * reach, z + ahead[2] * reach];
        for &index in airspace.grid.filed(ProbeGrid::cell(x), ProbeGrid::cell(y)) {
            let obstacle = &airspace.obstacles[index];
            if obstacle.id == flight.id {
                continue;
            }
            let Some(cull) = obstacle.cull else {
                continue;
            };
            if (x - cull[0]).abs() > cull[3] + step
                || (y - cull[1]).abs() > cull[4] + step
                || (z - cull[2]).abs() > cull[5] + step
            {
                continue;
            }
            match look(obstacle, [x, y, z], to) {
                Look::Miss => {}
                Look::Inside => break,
                Look::Ahead => {
                    hit = Some(obstacle);
                    break;
                }
            }
        }
    }
    if let Some(obstacle) = hit {
        flight.avoiding = AVOID_TIME;
        let away = [x - obstacle.x, y - obstacle.y, z - obstacle.z];
        let goal = if away.iter().any(|&part| truthy(part)) {
            [x + away[0], y + away[1], z + away[2]]
        } else {
            [x + 1.0, y, z]
        };
        return Some(Away { goal, hit: true });
    }
    if flight.avoiding > 0.0 {
        flight.avoiding -= airspace.step;
        let on = speed * 10.0 / STEPS_PER_SECOND;
        return Some(Away { goal: [x + ahead[0] * on, y + ahead[1] * on, z + ahead[2] * on], hit: false });
    }
    None
}

/// Flies a fighter a step toward a point with no look for obstacles (`flyRow`, as `FighterMoves.flyOne` uses it):
/// a turn, or a loop over where the point is behind; the climb, the speed, and the move, kept within the map.
pub fn fly_toward(
    airspace: &Airspace,
    flight: &mut Flight,
    goal: [f64; 3],
    want: f64,
    turn_factor: f64,
    loop_allowed: bool,
) {
    let step = airspace.step;
    let (lift, roll_rate, turn_rate) = (flight.lift, flight.roll_rate, flight.turn_rate);
    let (mut x, mut y, mut z) = (flight.x, flight.y, flight.z);
    let (mut heading, mut pitch, mut roll) = (flight.heading, flight.pitch, or_zero(flight.roll));
    let (mut speed, mut looping) = (flight.speed, flight.looping);
    let goal_x = clamp(goal[0], airspace.min[0], airspace.max[0]);
    let goal_y = clamp(goal[1], airspace.min[1], airspace.max[1]);
    let goal_z = goal[2];
    let mut bearing = wrap_angle(atan2(goal_y - y, goal_x - x) - heading);
    if !looping.is_nan() && bearing.abs() < LOOP_KEEP {
        looping = f64::NAN;
    }
    if looping.is_nan() && loop_allowed && lift > 0.0 && bearing.abs() > LOOP_OVER {
        let climb = atan2(goal_z - z, js::hypot(&[goal_x - x, goal_y - y])) - or_zero(pitch);
        looping = if climb > 0.0 { 1.0 } else { -1.0 };
    }
    let roll_step = roll_rate * step;
    if !looping.is_nan() {
        pitch = or_zero(pitch) + looping * lift * step * turn_factor;
        roll += clamp(-roll, -roll_step, roll_step);
        if pitch.abs() >= FRAC_PI_2 {
            pitch = (PI - pitch.abs() - lift / STEPS_PER_SECOND) * sign(pitch);
            heading = wrap_angle(heading + PI);
            roll = wrap_angle(roll + PI);
            looping = f64::NAN;
            flight.flipped = true;
        }
    } else if flight.spin > 0.0 {
        // The turn builds over its spin time and is held below what still stops on the bearing, and the bank
        // follows it, so the fighter swings into and out of a turn.
        let top = turn_rate * turn_factor;
        let building = top / flight.spin;
        let mut rate = or_zero(flight.yaw_rate);
        let turning = js::min(js::min(top, bearing.abs() * 2.5), (2.0 * building * bearing.abs()).sqrt());
        let wanted = sign(bearing) * turning;
        rate += clamp(wanted - rate, -building * step, building * step);
        heading = wrap_angle(heading + rate * step);
        flight.yaw_rate = rate;
        let bank = flight.bank * rate / js::max(1e-6, top);
        roll += clamp(bank - roll, -roll_step, roll_step);
    } else {
        // The short way round, reckoning the roll it must first undo.
        if (bearing - turn_rate * wrap_angle(roll) / roll_rate).abs() > PI {
            bearing -= sign(bearing) * 2.0 * PI;
        }
        let bank = clamp(bearing, -flight.bank, flight.bank);
        roll += clamp(bank - roll, -roll_step, roll_step);
        // It turns once it has rolled the way of the turn, or is all but level; not a number turns, as there.
        let against = roll * bank;
        if against >= 0.0 || against.is_nan() || roll.abs() < 0.02 {
            let most = turn_rate * step * turn_factor;
            heading = wrap_angle(heading + clamp(bearing, -most, most));
        }
    }
    let push = if truthy(flight.thrust) { flight.thrust } else { flight.acceleration };
    let change = push * step * turn_factor;
    speed += clamp(want - speed, -change, change);
    if looping.is_nan() && lift > 0.0 {
        let across = js::max(js::hypot(&[goal_x - x, goal_y - y]), speed / js::max(0.1, turn_rate));
        let now = or_zero(pitch);
        let level = now.abs() / lift * speed;
        let rise = (goal_z - z) * if across < level { across / level } else { 1.0 };
        let most = lift * step * turn_factor;
        pitch = now + clamp(atan2(rise, across) - now, -most, most);
    }
    let flat = cos(or_zero(pitch));
    x = clamp(x + cos(heading) * speed * flat * step, airspace.min[0], airspace.max[0]);
    y = clamp(y + sin(heading) * speed * flat * step, airspace.min[1], airspace.max[1]);
    if !looping.is_nan() || lift > 0.0 {
        z += sin(or_zero(pitch)) * speed * step;
    } else {
        z += (goal_z - z) * js::min(1.0, step * 0.8);
    }
    (flight.x, flight.y, flight.z) = (x, y, z);
    (flight.heading, flight.pitch, flight.roll) = (heading, pitch, roll);
    (flight.speed, flight.looping) = (speed, looping);
}
