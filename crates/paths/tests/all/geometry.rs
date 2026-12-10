//! The search's geometry as the reference's `pathcore.js` works it; every number to the bit, worked out by the
//! reference itself with libm's sine, cosine and arc cosine.

use core::f64::consts::{FRAC_PI_2, PI, TAU};
use paths::{Arrival, Extent, Sweep, arrival_tangent, search_budget, speed_time, touch};

/// A round outline of `reach` facing along x, moving from `from` to `to`.
fn round(reach: f64, from: [f64; 2], to: [f64; 2]) -> Sweep {
    Sweep { extent: Extent { long: reach, wide: reach, radius: reach }, facing: [1.0, 0.0], from, to }
}

/// An outline of `reach` standing still at the origin.
fn still(reach: f64) -> Sweep {
    round(reach, [0.0; 2], [0.0; 2])
}

fn assert_bits(port: f64, reference: f64) {
    assert_eq!(format!("{port:?}"), format!("{reference:?}"));
}

#[test]
fn outlines_that_just_meet_as_the_step_begins_touch() {
    assert!(touch(&round(32.0, [96.0, 0.0], [200.0, 0.0]), &still(64.0)));
    assert!(!touch(&round(32.0, [97.0, 0.0], [200.0, 0.0]), &still(64.0)));
}

#[test]
fn outlines_that_just_meet_as_the_step_ends_touch() {
    assert!(touch(&round(32.0, [200.0, 0.0], [96.0, 0.0]), &still(64.0)));
    assert!(!touch(&round(32.0, [200.0, 0.0], [97.0, 0.0]), &still(64.0)));
}

#[test]
fn outlines_that_graze_midway_touch() {
    assert!(touch(&round(32.0, [-128.0, 96.0], [128.0, 96.0]), &still(64.0)));
    assert!(!touch(&round(32.0, [-128.0, 97.0], [128.0, 97.0]), &still(64.0)));
}

#[test]
fn a_ship_reaches_its_length_ahead_and_its_width_beside() {
    let long = |facing: [f64; 2]| Sweep {
        extent: Extent { long: 100.0, wide: 10.0, radius: 100.0 },
        facing,
        from: [0.0; 2],
        to: [0.0; 2],
    };
    let point = |x: f64, y: f64| round(0.0, [x, y], [x, y]);
    assert!(touch(&long([1.0, 0.0]), &point(90.0, 0.0)));
    assert!(!touch(&long([1.0, 0.0]), &point(0.0, 90.0)));
    assert!(touch(&long([1.0, 0.0]), &point(0.0, 9.0)));
    assert!(touch(&long([0.0, 1.0]), &point(0.0, 90.0)));
}

#[test]
fn a_long_ship_running_on_touches_what_is_ahead_and_misses_what_is_beside() {
    let running = Sweep {
        extent: Extent { long: 100.0, wide: 10.0, radius: 100.0 },
        facing: [1.0, 0.0],
        from: [-300.0, 0.0],
        to: [0.0; 2],
    };
    assert!(touch(&running, &round(0.0, [50.0, 0.0], [50.0, 0.0])));
    assert!(!touch(&running, &round(0.0, [0.0, 50.0], [0.0, 50.0])));
}

#[test]
fn ships_crossing_touch_only_where_they_are_there_together() {
    let crossing = |from: [f64; 2], to: [f64; 2]| Sweep { facing: [0.0, 1.0], ..round(20.0, from, to) };
    let mover = round(20.0, [-500.0, 0.0], [500.0, 0.0]);
    assert!(touch(&mover, &crossing([0.0, -500.0], [0.0, 500.0])));
    assert!(!touch(&mover, &crossing([0.0, 100.0], [0.0, 1100.0])));
}

#[test]
fn a_run_meets_the_arrival_circle_at_its_tangent() {
    let north = Arrival { goal: [0.0; 2], face: FRAC_PI_2, turn_radius: 100.0, deceleration: 30.0 };
    let left = arrival_tangent([-1000.0, -100.0], 0.0, &north, true);
    assert_bits(left.point[0], -99.99999999999989);
    assert_bits(left.point[1], -99.99999999999908);
    assert_bits(left.turn, 1.5707963267948954);
    let right = arrival_tangent([-1000.0, -100.0], 0.0, &north, false);
    assert_bits(right.point[0], 81.96721311475403);
    assert_bits(right.point[1], 98.3606557377048);
    assert_bits(right.turn, 4.89370875478618);
    let up = Arrival { goal: [0.0; 2], face: FRAC_PI_2, turn_radius: 150.0, deceleration: 0.0 };
    let beside = arrival_tangent([500.0, 300.0], 2.0, &up, true);
    assert_bits(beside.point[0], -182.92682926829264);
    assert_bits(beside.point[1], 146.34146341463438);
    assert_bits(beside.turn, 4.491074538036899);
}

/// The run meets the circle at the goal itself, and the turn left is none or, by the last bits, a whole one: the
/// reference's own, listed in the note.
#[test]
fn a_ship_on_the_facing_line_meets_the_circle_at_the_goal() {
    let east = Arrival { goal: [0.0; 2], face: 0.0, turn_radius: 50.0, deceleration: 30.0 };
    let behind = arrival_tangent([-300.0, 0.0], 0.0, &east, true);
    assert_bits(behind.point[0], 0.0);
    assert_bits(behind.point[1], 2.4980018054066022e-14);
    assert_bits(behind.turn, 0.0);
    let south_west = Arrival { face: -3.0 * PI / 4.0, ..east };
    let diagonal = arrival_tangent([100.0, 100.0], 0.0, &south_west, true);
    assert_bits(diagonal.point[0], 0.0);
    assert_bits(diagonal.point[1], -1.4210854715202004e-14);
    assert_bits(diagonal.turn, TAU);
}

#[test]
fn at_the_goal_the_turn_owed_is_to_the_facing() {
    let arrival = Arrival { goal: [0.0; 2], face: -2.0, turn_radius: 100.0, deceleration: 30.0 };
    let tangent = arrival_tangent([0.0, 0.0], 3.0, &arrival, true);
    assert_eq!(tangent.point, [0.0, 0.0]);
    assert_bits(tangent.turn, 1.2831853071795862);
}

#[test]
fn inside_the_circle_the_ship_stays_where_it_is() {
    let east = Arrival { goal: [0.0; 2], face: 0.0, turn_radius: 100.0, deceleration: 30.0 };
    let tangent = arrival_tangent([-20.0, 60.0], 0.0, &east, true);
    assert_eq!(tangent.point, [-20.0, 60.0]);
    assert_bits(tangent.turn, 0.46364760900080615);
}

#[test]
fn speed_time_changes_speed_then_runs_on() {
    assert_bits(speed_time(50.0, 50.0, 400.0, 5.0, 10.0), 8.0);
    assert_bits(speed_time(10.0, 20.0, 100.0, 5.0, 10.0), 5.5);
    assert_bits(speed_time(40.0, 10.0, 1000.0, 5.0, 10.0), 26.125);
    assert_bits(speed_time(0.0, 0.0, 5.0, 5.0, 10.0), 5000000.0);
}

#[test]
fn speed_time_too_short_to_change_counts_as_from_rest() {
    assert_bits(speed_time(10.0, 20.0, 30.0, 5.0, 10.0), 3.464101615137755);
}

#[test]
fn search_budget_grows_from_the_third_try() {
    assert_bits(search_budget(3500.0, 6.0, 1.7), 69497.0);
    assert_bits(search_budget(3500.0, 0.0, 1.7), 0.0);
    assert_bits(search_budget(100.0, 1.0, 2.0), 101.0);
    assert_bits(search_budget(100.0, 2.5, 2.0), 403.0);
}
