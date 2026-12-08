//! One try of the space search, from the reference's `search` and `faceJump` in `pathcore.js`: best first through
//! time, from where a ship is toward a goal, each state a place, heading, speed and time reached by a step (`Step`),
//! costed by the time it takes and estimated by the time left.

use crate::gather::Gathered;
use crate::geometry::{Arrival, arrival_tangent, length, speed_time, wrap};
use crate::path_core::PathCore;
use crate::route::{Node, RoutePoint, Step, route_of};
use crate::scene::{Ship, or};
use crate::sweep::{FIELD, Leg, STILL, Scope};
use core::f64::consts::{PI, TAU};
use libm::{atan2, cos, sin};
use std::collections::HashMap;

/// The shortest step the search takes: a frame of the game (`FRAME`).
const FRAME: f64 = 1.0 / 30.0;
/// The most states a try may be given; the reference sizes its store by a 32-bit shift, which overflows beyond.
const MOST_TRY_STATES: f64 = 1_073_741_744.0;
/// Turns tried in place at the start, each side, a tenth of a half turn apart.
const START_TURNS: u32 = 18;

/// What one try of the search is given (`findOnce`'s `o`): how much coarser its rotations and steps are, the states
/// it may push, whether fields are soft, its speed, how far its estimate is weighted and by how much, and the facing
/// to arrive on, if any.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Try {
    pub(crate) rotation_scale: f64,
    pub(crate) forward_scale: f64,
    pub(crate) states: f64,
    pub(crate) soft: bool,
    pub(crate) speed: f64,
    pub(crate) cutoff: f64,
    pub(crate) weight: f64,
    pub(crate) face: Option<f64>,
}

/// What a try came to: its route, if it found one, the states it pushed, and the farthest any travelled.
pub(crate) struct Tried {
    pub(crate) route: Option<Vec<RoutePoint>>,
    pub(crate) states: f64,
    pub(crate) farthest: f64,
}

/// The best cost found for a cell and heading, and whether a state there has been expanded (`HVAL`, `HSHUT`).
struct Seen {
    cost: f64,
    shut: bool,
}

/// A number as the reference's 32-bit arrays keep it: whole, modulo 2^32, with not a number and the infinities as 0.
fn to_int32(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}

/// One try's search: what it was given, worked into steps, and the states it has reached.
struct Search<'a> {
    core: &'a PathCore,
    ship: &'a Ship,
    gathered: &'a Gathered,
    start: [f64; 2],
    goal: [f64; 2],
    speed: f64,
    turn_rate: f64,
    acceleration: f64,
    deceleration: f64,
    rotations: f64,
    rotation: f64,
    step: f64,
    cell: f64,
    turn_radius: f64,
    arc_ahead: f64,
    arc_beside: f64,
    arc_time: f64,
    slow: f64,
    near: f64,
    near_off_map: f64,
    face: Option<f64>,
    arrival: Arrival,
    mapped: bool,
    goal_cell: [f64; 2],
    states: f64,
    hard: u8,
    weight: f64,
    cutoff: f64,
    nodes: Vec<Node>,
    costs: Vec<f64>,
    estimates: Vec<f64>,
    keys: Vec<i32>,
    open: Vec<usize>,
    seen: HashMap<i32, Seen>,
    capacity: usize,
    pushed: f64,
    farthest: f64,
}

impl PathCore {
    /// One try of the search for a ship toward a goal, through what was gathered for it (`search`).
    pub(crate) fn search(&self, ship: &Ship, goal: [f64; 2], gathered: &Gathered, given: &Try) -> Tried {
        let mut search = Search::new(self, ship, goal, gathered, given);
        let found = search.run();
        let arrival = search.face.map(|_| search.arrival);
        let route = found.map(|end| route_of(&search.nodes, end, self.scene.time, arrival.as_ref()));
        Tried { route, states: search.pushed, farthest: search.farthest }
    }
}

impl<'a> Search<'a> {
    fn new(core: &'a PathCore, ship: &'a Ship, goal: [f64; 2], gathered: &'a Gathered, given: &Try) -> Self {
        let constants = &core.constants;
        let speed = given.speed;
        let turn_rate = js::max(0.05, or(ship.turn_rate, 0.5));
        let acceleration = js::max(1.0, or(ship.acceleration, 20.0));
        let deceleration = acceleration * 1.5;
        let rotations = js::max(4.0, js::round(constants.rotations / given.rotation_scale));
        let rotation = TAU / rotations;
        let start = [ship.x, ship.y];
        let distance = length(goal[0] - ship.x, goal[1] - ship.y);
        let mut forward = constants.expansion_distance * given.forward_scale;
        if distance < 2.0 * forward {
            forward = js::max(50.0, distance / 2.0);
        }
        let step = speed * js::max(FRAME, forward / speed);
        let cell = step / 1.5;
        let turn_radius = speed / turn_rate;
        let chord = 2.0 * turn_radius * sin(rotation / 2.0);
        let slow = speed * constants.slow;
        let near = constants.occupation * or(ship.radius, ship.extent.radius) + turn_radius;
        let start_speed = if ship.speed >= speed * 0.95 { speed } else { js::min(ship.speed, speed) };
        let [min, max] = [core.scene.min, core.scene.max];
        let inside = |[x, y]: [f64; 2]| x >= min[0] && x <= max[0] && y >= min[1] && y <= max[1];
        // Sized as the reference sizes its store; one it cannot size holds no more than the start.
        let capacity = if given.states <= MOST_TRY_STATES { usize::MAX } else { 1 };
        let face = given.face;
        Search {
            core,
            ship,
            gathered,
            start,
            goal,
            speed,
            turn_rate,
            acceleration,
            deceleration,
            rotations,
            rotation,
            step,
            cell,
            turn_radius,
            arc_ahead: cos(rotation / 2.0) * chord,
            arc_beside: sin(rotation / 2.0) * chord,
            arc_time: rotation / turn_rate,
            slow,
            near,
            near_off_map: near + (speed - start_speed) * (speed - start_speed) / (2.0 * deceleration) + 100.0,
            face,
            arrival: Arrival { goal, face: face.unwrap_or(0.0), turn_radius: slow / turn_rate, deceleration },
            mapped: inside(start) && inside(goal),
            goal_cell: [((goal[0] - start[0]) / cell).floor(), ((goal[1] - start[1]) / cell).floor()],
            states: given.states,
            hard: if given.soft { STILL } else { STILL | FIELD },
            weight: given.weight,
            cutoff: given.cutoff,
            nodes: vec![Node { x: ship.x, y: ship.y, heading: ship.heading, speed: start_speed, ..Node::default() }],
            costs: vec![0.0],
            estimates: Vec::new(),
            keys: vec![-1],
            open: Vec::new(),
            seen: HashMap::new(),
            capacity,
            pushed: 0.0,
            farthest: 0.0,
        }
    }

    /// The time still to go from a state, as the search guesses it: the straight way to the goal; arriving on a
    /// facing, a share of it, or for a state bound for the arrival circle, the way to its tangent and round it
    /// (`est`).
    fn estimate(&self, step: Step, x: f64, y: f64, heading: f64) -> f64 {
        let [goal_x, goal_y] = self.goal;
        if self.face.is_none() {
            return length(goal_x - x, goal_y - y);
        }
        let constants = &self.core.constants;
        let left = matches!(step, Step::TowardLeftTangent | Step::ToLeftTangent);
        if left || matches!(step, Step::TowardRightTangent | Step::ToRightTangent) {
            let tangent = arrival_tangent([x, y], heading, &self.arrival, left);
            let penalty = if tangent.turn > PI { constants.penalty_180 } else { 1.0 };
            let [point_x, point_y] = tangent.point;
            return tangent.turn * self.arrival.turn_radius * penalty
                + length(x - point_x, y - point_y) * constants.align;
        }
        constants.align * length(goal_x - x, goal_y - y)
    }

    /// Onto the open states, ordered by estimated cost, as the reference's binary heap orders them.
    fn open_push(&mut self, id: usize) {
        let estimate = self.estimates[id];
        let mut at = self.open.len();
        self.open.push(id);
        while at > 0 {
            let parent = (at - 1) >> 1;
            if self.estimates[self.open[parent]] <= estimate {
                break;
            }
            self.open[at] = self.open[parent];
            at = parent;
        }
        self.open[at] = id;
    }

    fn open_pop(&mut self) -> usize {
        let top = self.open[0];
        let Some(last) = self.open.pop() else { return top };
        if !self.open.is_empty() {
            let estimate = self.estimates[last];
            let mut at = 0;
            loop {
                let mut child = at * 2 + 1;
                if child >= self.open.len() {
                    break;
                }
                if child + 1 < self.open.len()
                    && self.estimates[self.open[child + 1]] < self.estimates[self.open[child]]
                {
                    child += 1;
                }
                if self.estimates[self.open[child]] >= estimate {
                    break;
                }
                self.open[at] = self.open[child];
                at = child;
            }
            self.open[at] = last;
        }
        top
    }

    /// A state reached from `from` by `step`, `time` seconds on at `speed`, its cost the time by `scale`: refused
    /// past the budget, where it leaves the map or runs into what it must not, or where its cell and heading were
    /// reached as cheaply (`add`).
    #[expect(clippy::too_many_arguments, reason = "the reference's add, a state's every part")]
    fn add(&mut self, from: usize, step: Step, x: f64, y: f64, heading: f64, time: f64, speed: f64, scale: f64) {
        if self.pushed > self.states || time < 0.0 {
            return;
        }
        let constants = &self.core.constants;
        let mut cost = time * scale;
        let parent = self.nodes[from];
        let out = length(parent.x - self.start[0], parent.y - self.start[1]);
        let jump = matches!(step, Step::ToGoal | Step::ToLeftTangent | Step::ToRightTangent);
        let [min, max] = [self.core.scene.min, self.core.scene.max];
        if x < min[0] || x > max[0] || y < min[1] || y > max[1] {
            if self.mapped && (jump || out > self.near_off_map) {
                return;
            }
            cost *= constants.off_map;
        }
        let leg = Leg { from: [parent.x, parent.y], to: [x, y], start: parent.time, end: parent.time + time };
        let bits = self.core.sweep(self.ship, &leg, false, Scope::Gathered(self.gathered));
        if bits & self.hard != 0 && (jump || out > self.near) {
            return;
        }
        if bits != 0 {
            cost *= constants.min_obstacle / js::max(0.01, constants.coefficient);
        }
        let total = self.costs[from] + cost;
        let mut key = -1;
        if matches!(step, Step::Ahead | Step::ArcLeft | Step::ArcRight | Step::ToGoal) {
            let bearing = ((((heading % TAU) + TAU) % TAU) / TAU * self.rotations).floor();
            let column = ((x - self.start[0]) / self.cell).floor() + 2048.0;
            let row = ((y - self.start[1]) / self.cell).floor() + 2048.0;
            let whole = (column * 4096.0 + row) * 64.0 + bearing;
            key = to_int32(whole);
            // A key past 32 bits is never found again, as the reference compares it whole with what it kept wrapped;
            // its entry stands only where none of the wrapped key stood before.
            if f64::from(key) == whole
                && let Some(seen) = self.seen.get_mut(&key)
            {
                if seen.shut || seen.cost <= total {
                    return;
                }
                seen.cost = total;
            } else {
                self.seen.entry(key).or_insert(Seen { cost: total, shut: false });
            }
        }
        if self.nodes.len() >= self.capacity {
            return;
        }
        self.pushed += 1.0;
        let id = self.nodes.len();
        let reached = parent.time + time;
        let travelled = reached * self.speed;
        let weight = if self.weight > 1.0 && travelled < self.cutoff { self.weight } else { 1.0 };
        if travelled > self.farthest {
            self.farthest = travelled;
        }
        self.nodes.push(Node { x, y, heading, time: reached, speed, step, parent: from });
        self.costs.push(total);
        self.keys.push(key);
        self.estimates.push(total + weight * self.estimate(step, x, y, heading) / self.speed);
        self.open_push(id);
    }

    /// Onto the arrival circle from a state: its tangent point, reached slowing to the waiting speed (`faceJump`).
    fn face_jump(&mut self, from: usize, step: Step) {
        let node = self.nodes[from];
        let tangent = arrival_tangent([node.x, node.y], node.heading, &self.arrival, step == Step::ToLeftTangent);
        let [x, y] = tangent.point;
        let distance = length(x - node.x, y - node.y);
        let time = speed_time(node.speed, self.slow, distance, self.acceleration, self.deceleration);
        self.add(from, step, x, y, node.heading, time, self.slow, self.core.constants.align);
    }

    /// The headings the ship may turn to in place at the start, the first each side clear of still ships and fields
    /// for the run it takes to stop.
    fn start_turns(&self) -> Vec<f64> {
        let run = js::max(self.ship.extent.radius, self.speed * self.speed / (2.0 * self.deceleration));
        let mut turns = Vec::new();
        for side in [1.0, -1.0] {
            for turn in 1..=START_TURNS {
                let heading = self.ship.heading + side * f64::from(turn) * 10.0 * PI / 180.0;
                let to = [self.start[0] + cos(heading) * run, self.start[1] + sin(heading) * run];
                let leg = Leg { from: self.start, to, start: 0.0, end: run / self.speed };
                if self.core.sweep(self.ship, &leg, true, Scope::Gathered(self.gathered)) & (STILL | FIELD) == 0 {
                    turns.push(heading);
                    break;
                }
            }
        }
        turns
    }

    /// Searches until a state arrives, the open states run out or the budget is spent; the state that arrived.
    fn run(&mut self) -> Option<usize> {
        self.estimates.push(self.estimate(Step::Start, self.start[0], self.start[1], self.ship.heading) / self.speed);
        self.open_push(0);
        let turns = self.start_turns();
        while !self.open.is_empty() && self.pushed <= self.states {
            let id = self.open_pop();
            let node = self.nodes[id];
            if self.arrives(id) {
                return Some(id);
            }
            if self.keys[id] >= 0
                && let Some(seen) = self.seen.get_mut(&self.keys[id])
            {
                if seen.shut {
                    continue;
                }
                seen.shut = true;
            }
            self.expand(id, &node);
            if id == 0 {
                for (index, &heading) in turns.iter().enumerate() {
                    let step = if index == 0 { Step::FirstTurnInPlace } else { Step::SecondTurnInPlace };
                    let time = wrap(heading - node.heading).abs() / self.turn_rate;
                    self.add(id, step, node.x, node.y, heading, time, 0.0, 1.0);
                }
            }
        }
        None
    }

    /// Whether a state is in the goal's cell having come straight to it, or, arriving on a facing, facing near
    /// enough to it.
    fn arrives(&self, id: usize) -> bool {
        let node = &self.nodes[id];
        let arrived = match self.face {
            Some(face) => id > 0 && wrap(node.heading - face).abs() < self.core.constants.match_face,
            None => node.step == Step::ToGoal,
        };
        arrived
            && ((node.x - self.start[0]) / self.cell).floor() == self.goal_cell[0]
            && ((node.y - self.start[1]) / self.cell).floor() == self.goal_cell[1]
    }

    /// The states one step on from a state.
    fn expand(&mut self, id: usize, node: &Node) {
        let constants = self.core.constants;
        let [goal_x, goal_y] = self.goal;
        let to_goal = length(goal_x - node.x, goal_y - node.y);
        let full = (node.speed - self.speed).abs() < 1e-3;
        let slowed = (node.speed - self.slow).abs() < 1e-3;
        let (ahead_x, ahead_y) = (cos(node.heading), sin(node.heading));
        let along = |distance: f64| (node.x + ahead_x * distance, node.y + ahead_y * distance);
        let wait = constants.wait_distance;
        match node.step {
            Step::SlowDown => {
                if slowed {
                    let (x, y) = along(wait);
                    self.add(id, Step::Wait, x, y, node.heading, wait / self.slow, self.slow, constants.wait_cost);
                }
                return;
            }
            Step::Wait => {
                let (x, y) = along(wait);
                self.add(id, Step::Wait, x, y, node.heading, wait / self.slow, self.slow, constants.wait_cost);
                let distance = (self.speed * self.speed - node.speed * node.speed) / (2.0 * self.acceleration);
                let (x, y) = along(distance);
                let time = (self.speed - node.speed) / self.acceleration;
                self.add(id, Step::SpeedUp, x, y, node.heading, time, self.speed, 1.0);
                return;
            }
            Step::TowardLeftTangent | Step::TowardRightTangent if self.face.is_some() => {
                let left = node.step == Step::TowardLeftTangent;
                self.face_jump(id, if left { Step::ToLeftTangent } else { Step::ToRightTangent });
                return;
            }
            Step::ToLeftTangent | Step::ToRightTangent if self.face.is_some() => {
                let tangent =
                    arrival_tangent([node.x, node.y], node.heading, &self.arrival, node.step == Step::ToLeftTangent);
                let time = tangent.turn * self.arrival.turn_radius / self.slow;
                let face = self.arrival.face;
                self.add(id, Step::ArcToFacing, goal_x, goal_y, face, time, self.slow, self.slow / self.speed);
                return;
            }
            Step::ArcToFacing if self.face.is_some() => return,
            Step::TurnToGoal => {
                let bearing = atan2(goal_y - node.y, goal_x - node.x);
                self.add(id, Step::ToGoal, goal_x, goal_y, bearing, to_goal / self.speed, self.speed, 0.98);
            }
            _ => {}
        }
        if !full {
            let distance =
                js::max(0.0, (self.speed * self.speed - node.speed * node.speed) / (2.0 * self.acceleration));
            let (x, y) = along(distance);
            let time = js::max(FRAME, (self.speed - node.speed) / self.acceleration);
            self.add(id, Step::SpeedUp, x, y, node.heading, time, self.speed, 1.0);
            return;
        }
        let ahead = js::min(to_goal, self.step);
        if ahead > 1.0 {
            let (x, y) = along(ahead);
            self.add(id, Step::Ahead, x, y, node.heading, ahead / self.speed, self.speed, 1.0);
        }
        let off_bearing = wrap(atan2(goal_y - node.y, goal_x - node.x) - node.heading);
        if self.face.is_some() {
            self.toward_arrival(id, node);
        } else if off_bearing.abs() <= self.rotation && node.step != Step::TurnToGoal {
            let angle = off_bearing.abs();
            let side = if off_bearing < 0.0 { -1.0 } else { 1.0 };
            let forward = self.turn_radius * sin(angle);
            let beside = self.turn_radius * (1.0 - cos(angle)) * side;
            let x = node.x + ahead_x * forward - ahead_y * beside;
            let y = node.y + ahead_y * forward + ahead_x * beside;
            self.add(id, Step::TurnToGoal, x, y, node.heading + off_bearing, angle / self.turn_rate, self.speed, 0.99);
        }
        let scale = 1.0 + 0.5 / js::max(1.0, to_goal / 400.0);
        let (forward, beside) = (self.arc_ahead, self.arc_beside);
        let left = (node.x + ahead_x * forward - ahead_y * beside, node.y + ahead_y * forward + ahead_x * beside);
        let right = (node.x + ahead_x * forward + ahead_y * beside, node.y + ahead_y * forward - ahead_x * beside);
        let (rotation, arc_time) = (self.rotation, self.arc_time);
        self.add(id, Step::ArcLeft, left.0, left.1, node.heading + rotation, arc_time, self.speed, scale);
        self.add(id, Step::ArcRight, right.0, right.1, node.heading - rotation, arc_time, self.speed, scale);
        let distance = (self.speed * self.speed - self.slow * self.slow) / (2.0 * self.deceleration);
        let (x, y) = along(distance);
        let time = (self.speed - self.slow) / self.deceleration;
        self.add(id, Step::SlowDown, x, y, node.heading, time, self.slow, 1.0);
    }

    /// Arriving on a facing, toward each side's tangent point, where it is within a rotation of ahead, and onto it.
    fn toward_arrival(&mut self, id: usize, node: &Node) {
        for (left, toward, onto) in [
            (true, Step::TowardLeftTangent, Step::ToLeftTangent),
            (false, Step::TowardRightTangent, Step::ToRightTangent),
        ] {
            let tangent = arrival_tangent([node.x, node.y], node.heading, &self.arrival, left);
            let [point_x, point_y] = tangent.point;
            let bearing = atan2(point_y - node.y, point_x - node.x);
            let off = wrap(bearing - node.heading).abs();
            if off <= self.rotation && off >= 0.01 {
                let to_point = length(point_x - node.x, point_y - node.y);
                let distance = if to_point > self.step { self.step } else { to_point };
                let (x, y) = (node.x + cos(bearing) * distance, node.y + sin(bearing) * distance);
                self.add(id, toward, x, y, bearing, distance / self.speed, self.speed, self.core.constants.align);
            }
            self.face_jump(id, onto);
        }
    }
}
