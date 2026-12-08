//! A route read back from the space search's nodes, from the reference's `routeOf` in `pathcore.js`.

use crate::geometry::{Arrival, arrival_centre, arrival_tangent, length};
use core::f64::consts::{FRAC_PI_2, PI};
use libm::{atan2, cos, sin};

/// The arc arriving on a facing is drawn as points this far apart round its circle.
const ARC_STEP: f64 = PI / 6.0;

/// How the search reached a node, with the reference's number for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i8)]
pub enum Step {
    /// Where the ship stands as the search begins.
    #[default]
    Start = -1,
    /// Straight on at full speed.
    Ahead = 0,
    /// Round onto the bearing of the goal.
    TurnToGoal = 1,
    /// One rotation's arc to the left, and to the right.
    ArcLeft = 2,
    ArcRight = 3,
    /// Straight to the goal.
    ToGoal = 4,
    /// Up to full speed.
    SpeedUp = 5,
    /// Down to the waiting speed.
    SlowDown = 6,
    /// On at the waiting speed, letting others pass.
    Wait = 7,
    /// Turning where the ship stands, before it moves, to the first and second clear heading found.
    FirstTurnInPlace = 8,
    SecondTurnInPlace = 9,
    /// Toward where the run meets the circle the ship arrives on, turning left and right.
    TowardLeftTangent = 11,
    TowardRightTangent = 12,
    /// To that meeting point, slowing to the arriving speed.
    ToLeftTangent = 15,
    ToRightTangent = 16,
    /// Round the circle onto the goal and its facing.
    ArcToFacing = 17,
}

/// One state the search reached: where, which way, how fast, its time from the search's start, and the node it came
/// from (the start's own is unused).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Node {
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub time: f64,
    pub speed: f64,
    pub step: Step,
    pub parent: usize,
}

/// A point the ship steers through. `close` is how near it must come to count as there, not a number where the
/// mover's own nearness serves; `turn` marks a turn in place and `arc` a point on the arrival's arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutePoint {
    pub x: f64,
    pub y: f64,
    pub speed: f64,
    pub time: f64,
    pub heading: f64,
    pub turn: bool,
    pub close: f64,
    pub arc: bool,
}

/// The route from the start to the node found, timed from `now`. Arriving on a facing adds where the ship begins
/// to slow before the circle, and points round the arc onto the goal (`routeOf`).
pub fn route_of(nodes: &[Node], end: usize, now: f64, arrival: Option<&Arrival>) -> Vec<RoutePoint> {
    let mut route = Vec::new();
    let mut index = end;
    while index > 0 {
        let node = &nodes[index];
        route.push(RoutePoint {
            x: node.x,
            y: node.y,
            speed: node.speed,
            time: now + node.time,
            heading: node.heading,
            turn: matches!(node.step, Step::FirstTurnInPlace | Step::SecondTurnInPlace),
            close: f64::NAN,
            arc: false,
        });
        if let Some(arrival) = arrival {
            match node.step {
                Step::ToLeftTangent | Step::ToRightTangent => slow_before_circle(&mut route, nodes, node, now, arrival),
                Step::ArcToFacing => arc_onto_facing(&mut route, nodes, node, now, arrival),
                _ => {}
            }
        }
        index = node.parent;
    }
    route.reverse();
    route
}

/// The meeting point is reached slowed; where the step was long enough, the point the ship begins to slow at.
fn slow_before_circle(route: &mut Vec<RoutePoint>, nodes: &[Node], node: &Node, now: f64, arrival: &Arrival) {
    if let Some(meeting) = route.last_mut() {
        meeting.close = js::max(15.0, arrival.turn_radius * 0.5);
    }
    let before = &nodes[node.parent];
    let start_speed = before.speed;
    let way_x = node.x - before.x;
    let way_y = node.y - before.y;
    let distance = length(way_x, way_y);
    let slowing = (start_speed * start_speed - node.speed * node.speed) / (2.0 * arrival.deceleration);
    if start_speed > node.speed && distance > slowing && start_speed > 0.0 {
        let share = (distance - slowing) / distance;
        route.push(RoutePoint {
            x: before.x + way_x * share,
            y: before.y + way_y * share,
            speed: start_speed,
            time: now + before.time + (distance - slowing) / start_speed,
            heading: node.heading,
            turn: false,
            close: 15.0,
            arc: false,
        });
    }
}

/// Points every twelfth of a turn round the arrival's circle, from the meeting point to the goal.
fn arc_onto_facing(route: &mut Vec<RoutePoint>, nodes: &[Node], node: &Node, now: f64, arrival: &Arrival) {
    let meeting = &nodes[node.parent];
    let turning_left = meeting.step == Step::ToLeftTangent;
    let [centre_x, centre_y] = arrival_centre(arrival, turning_left);
    let first_angle = atan2(meeting.y - centre_y, meeting.x - centre_x);
    let tangent = arrival_tangent([meeting.x, meeting.y], meeting.heading, arrival, turning_left);
    let sweep = if turning_left { tangent.turn } else { -tangent.turn };
    let mut step_number = (sweep.abs() / ARC_STEP).floor();
    while step_number >= 1.0 {
        let share = (step_number * ARC_STEP) / sweep.abs();
        if share < 1.0 {
            let angle = first_angle + sweep * share;
            route.push(RoutePoint {
                x: centre_x + cos(angle) * arrival.turn_radius,
                y: centre_y + sin(angle) * arrival.turn_radius,
                speed: node.speed,
                time: now + meeting.time + (node.time - meeting.time) * share,
                heading: angle + if turning_left { FRAC_PI_2 } else { -FRAC_PI_2 },
                turn: false,
                close: f64::NAN,
                arc: true,
            });
        }
        step_number -= 1.0;
    }
}
