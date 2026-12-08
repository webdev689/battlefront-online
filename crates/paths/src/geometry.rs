//! The space search's geometry, from the reference's `pathcore.js`: `touch` with `reachToward`, `arrivalTangent`,
//! `speedTime` and `searchBudget`, with its `len` and `wrap`.

use core::f64::consts::{PI, TAU};
use libm::{acos, cos, sin};

/// How far a ship reaches from its centre: along its heading, to its side, and at most (the reference's `ax`, `sd`
/// and `r`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extent {
    pub long: f64,
    pub wide: f64,
    pub radius: f64,
}

/// A ship's outline over one step: its extent, the way it faces as a unit vector, and where its centre goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sweep {
    pub extent: Extent,
    pub facing: [f64; 2],
    pub from: [f64; 2],
    pub to: [f64; 2],
}

/// A ship's arrival on a final facing: the goal, the facing it must end on, the radius it turns at there, and how
/// fast it slows onto that circle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arrival {
    pub goal: [f64; 2],
    pub face: f64,
    pub turn_radius: f64,
    pub deceleration: f64,
}

/// Where a ship meets the arrival circle, and the angle it then still turns through to reach the goal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tangent {
    pub point: [f64; 2],
    pub turn: f64,
}

pub(crate) fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// The reference's `len(...) || 1`, which divides by one where a length is zero or not a number.
fn length_or_one(x: f64, y: f64) -> f64 {
    let found = length(x, y);
    if found == 0.0 || found.is_nan() { 1.0 } else { found }
}

/// An angle brought into -π to π (`wrap`).
pub(crate) fn wrap(angle: f64) -> f64 {
    let turned = angle % TAU;
    if turned > PI {
        turned - TAU
    } else if turned < -PI {
        turned + TAU
    } else {
        turned
    }
}

/// How far an extent reaches toward a unit direction, between its length and its width by the angle to its facing
/// (`reachToward`).
fn reach_toward(extent: &Extent, facing: [f64; 2], unit_x: f64, unit_y: f64) -> f64 {
    let along = unit_x * facing[0] + unit_y * facing[1];
    let along_squared = along * along;
    along_squared * extent.long + (1.0 - along_squared) * extent.wide
}

/// Whether two outlines meet at any moment of a step, both moving straight at steady speed: the gap between their
/// centres against their reaches toward each other, taken at the step's ends and met in between (`touch`).
pub fn touch(mover: &Sweep, other: &Sweep) -> bool {
    let start_x = mover.from[0] - other.from[0];
    let start_y = mover.from[1] - other.from[1];
    let end_x = mover.to[0] - other.to[0];
    let end_y = mover.to[1] - other.to[1];
    let start_length = length_or_one(start_x, start_y);
    let end_length = length_or_one(end_x, end_y);
    let reach = |x: f64, y: f64, length: f64| {
        reach_toward(&other.extent, other.facing, x / length, y / length)
            + reach_toward(&mover.extent, mover.facing, x / length, y / length)
    };
    let start_reach = reach(start_x, start_y, start_length);
    let end_reach = reach(end_x, end_y, end_length);
    let start_gap = start_x * start_x + start_y * start_y - start_reach * start_reach;
    if start_gap <= 0.0 {
        return true;
    }
    let way_x = end_x - start_x;
    let way_y = end_y - start_y;
    let reach_change = end_reach - start_reach;
    let squared = way_x * way_x + way_y * way_y - reach_change * reach_change;
    let linear = 2.0 * (start_x * way_x + start_y * way_y - start_reach * reach_change);
    if squared + linear + start_gap <= 0.0 {
        return true;
    }
    if squared > 0.0 {
        let nearest = -linear / (2.0 * squared);
        if nearest > 0.0 && nearest < 1.0 && start_gap - (linear * linear) / (4.0 * squared) <= 0.0 {
            return true;
        }
    }
    false
}

/// The centre of the circle a ship arrives on, beside the goal to the turn's side.
pub(crate) fn arrival_centre(arrival: &Arrival, turning_left: bool) -> [f64; 2] {
    let face_x = cos(arrival.face);
    let face_y = sin(arrival.face);
    let [goal_x, goal_y] = arrival.goal;
    let radius = arrival.turn_radius;
    if turning_left {
        [goal_x - face_y * radius, goal_y + face_x * radius]
    } else {
        [goal_x + face_y * radius, goal_y - face_x * radius]
    }
}

/// Where a ship's straight run meets the circle it arrives on, and the angle round that circle to the goal
/// (`arrivalTangent`). At the goal itself, the turn still owed to face the right way.
pub fn arrival_tangent(position: [f64; 2], heading: f64, arrival: &Arrival, turning_left: bool) -> Tangent {
    let [x, y] = position;
    if x == arrival.goal[0] && y == arrival.goal[1] {
        return Tangent { point: position, turn: wrap(heading - arrival.face).abs() };
    }
    let radius = arrival.turn_radius;
    let [centre_x, centre_y] = arrival_centre(arrival, turning_left);
    let distance = length(x - centre_x, y - centre_y);
    let out = if radius > distance { radius } else { distance };
    let run = (out * out - radius * radius).sqrt();
    let mut beside = acos(if out > 0.0 { js::min(1.0, run / out) } else { 1.0 });
    if turning_left {
        beside = -beside;
    }
    let to_centre = length_or_one(centre_x - x, centre_y - y);
    let unit_x = (centre_x - x) / to_centre;
    let unit_y = (centre_y - y) / to_centre;
    let beside_cos = cos(beside);
    let beside_sin = sin(beside);
    let meet_x = x + (unit_x * beside_cos - unit_y * beside_sin) * run;
    let meet_y = y + (unit_x * beside_sin + unit_y * beside_cos) * run;
    let meet_length = length_or_one(meet_x - centre_x, meet_y - centre_y);
    let goal_length = length_or_one(arrival.goal[0] - centre_x, arrival.goal[1] - centre_y);
    let meet_unit_x = (meet_x - centre_x) / meet_length;
    let meet_unit_y = (meet_y - centre_y) / meet_length;
    let goal_unit_x = (arrival.goal[0] - centre_x) / goal_length;
    let goal_unit_y = (arrival.goal[1] - centre_y) / goal_length;
    let mut turn = acos(js::max(-1.0, js::min(1.0, goal_unit_x * meet_unit_x + goal_unit_y * meet_unit_y)));
    let cross = goal_unit_y * meet_unit_x - goal_unit_x * meet_unit_y;
    if (if turning_left { -cross } else { cross }) > 0.0 {
        turn = TAU - turn;
    }
    Tangent { point: [meet_x, meet_y], turn }
}

/// The time to cover a distance while changing speed: the change at its rate, then the rest at the faster of the
/// two speeds; or, where the distance is too short for the change, the time to cover it changing (`speedTime`).
pub fn speed_time(start_speed: f64, target_speed: f64, distance: f64, acceleration: f64, deceleration: f64) -> f64 {
    if start_speed == target_speed {
        return distance / js::max(1e-6, start_speed);
    }
    let rate = if target_speed < start_speed { deceleration } else { acceleration };
    let changing = (start_speed * start_speed - target_speed * target_speed).abs() / (2.0 * rate);
    if distance > changing {
        return (target_speed - start_speed).abs() / rate + (distance - changing) / js::max(target_speed, start_speed);
    }
    (2.0 * rate * distance).sqrt() / rate
}

/// The states a search may spend over all its tries: each try one state more than its own budget, which grows by
/// the failure coefficient from the third try on (`searchBudget` with `nextTryStates`).
pub fn search_budget(first_try_states: f64, tries: f64, growth: f64) -> f64 {
    let mut states = 0.0;
    let mut try_states = first_try_states;
    let mut try_number = 0.0;
    while try_number < tries {
        states += try_states + 1.0;
        if try_number >= 1.0 {
            try_states = (try_states * growth).floor();
        }
        try_number += 1.0;
    }
    states
}
