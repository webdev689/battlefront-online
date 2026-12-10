//! Routes read back from the search's nodes as the reference's `routeOf` reads them; every number to the bit, worked
//! out by the reference itself with libm's sine, cosine, arc tangent and arc cosine.

use core::f64::consts::{FRAC_PI_2, PI};
use paths::{Arrival, Node, RoutePoint, Step, route_of};

const NAN: f64 = f64::NAN;

fn node(x: f64, y: f64, heading: f64, time: f64, speed: f64, step: Step, parent: usize) -> Node {
    Node { x, y, heading, time, speed, step, parent }
}

fn point(x: f64, y: f64, speed: f64, time: f64, heading: f64, close: f64) -> RoutePoint {
    RoutePoint { x, y, speed, time, heading, turn: false, close, arc: false }
}

fn on_arc(x: f64, y: f64, time: f64, heading: f64) -> RoutePoint {
    RoutePoint { arc: true, ..point(x, y, 40.0, time, heading, NAN) }
}

fn assert_route(nodes: &[Node], end: usize, now: f64, arrival: Option<&Arrival>, expected: &[RoutePoint]) {
    assert_eq!(format!("{:?}", route_of(nodes, end, now, arrival)), format!("{expected:?}"));
}

/// Ahead, a turn in place, then an arc to the left.
fn plain() -> Vec<Node> {
    vec![
        node(0.0, 0.0, 0.0, 0.0, 100.0, Step::Start, 0),
        node(300.0, 0.0, 0.0, 3.0, 100.0, Step::Ahead, 0),
        node(300.0, 0.0, 1.0, 5.0, 0.0, Step::FirstTurnInPlace, 1),
        node(500.0, 80.0, 1.25, 7.5, 100.0, Step::ArcLeft, 2),
    ]
}

#[test]
fn a_route_runs_from_the_start_timed_from_now() {
    let expected = [
        point(300.0, 0.0, 100.0, 63.0, 0.0, NAN),
        RoutePoint { turn: true, ..point(300.0, 0.0, 0.0, 65.0, 1.0, NAN) },
        point(500.0, 80.0, 100.0, 67.5, 1.25, NAN),
    ];
    assert_route(&plain(), 3, 60.0, None, &expected);
    let arrival = Arrival { goal: [0.0; 2], face: 0.0, turn_radius: 100.0, deceleration: 30.0 };
    assert_route(&plain(), 3, 60.0, Some(&arrival), &expected);
}

#[test]
fn a_second_turn_in_place_is_a_turn_too() {
    let mut nodes = plain();
    nodes.push(node(0.0, 0.0, -1.0, 2.0, 0.0, Step::SecondTurnInPlace, 0));
    assert_route(&nodes, 4, 60.0, None, &[RoutePoint { turn: true, ..point(0.0, 0.0, 0.0, 62.0, -1.0, NAN) }]);
}

#[test]
fn a_route_to_the_start_is_empty() {
    assert_route(&plain(), 0, 60.0, None, &[]);
}

#[test]
fn arriving_left_slows_before_the_circle_and_arcs_onto_the_facing() {
    let north = Arrival { goal: [0.0; 2], face: FRAC_PI_2, turn_radius: 100.0, deceleration: 30.0 };
    let nodes = [
        node(-2000.0, -100.0, 0.0, 0.0, 200.0, Step::Start, 0),
        node(-100.00000000000023, -100.00000000000223, 0.0, 10.0, 40.0, Step::ToLeftTangent, 0),
        node(0.0, 0.0, FRAC_PI_2, 13.926990816987248, 40.0, Step::ArcToFacing, 1),
    ];
    let expected = [
        point(-740.0000000000002, -100.00000000000148, 200.0, 66.3, 0.0, 15.0),
        point(-100.00000000000023, -100.00000000000223, 40.0, 70.0, 0.0, 50.0),
        on_arc(-50.0000000000002, -86.60254037844398, 71.30899711491645, 0.5235987755982965),
        on_arc(-13.397459621556266, -50.00000000000021, 72.61799422983289, 1.0471975511965952),
        point(0.0, 0.0, 40.0, 73.92699081698724, FRAC_PI_2, NAN),
    ];
    assert_route(&nodes, 2, 60.0, Some(&north), &expected);
}

#[test]
fn arriving_right_already_slow_arcs_the_other_way() {
    let south = Arrival { goal: [0.0; 2], face: -FRAC_PI_2, turn_radius: 100.0, deceleration: 30.0 };
    let nodes = [
        node(-2000.0, 100.0, 0.0, 0.0, 40.0, Step::Start, 0),
        node(-100.00000000000023, 100.00000000000223, 0.0, 25.0, 40.0, Step::ToRightTangent, 0),
        node(0.0, 0.0, -FRAC_PI_2, 28.926990816987246, 40.0, Step::ArcToFacing, 1),
    ];
    let expected = [
        point(-100.00000000000023, 100.00000000000223, 40.0, 25.0, 0.0, 50.0),
        on_arc(-50.0000000000002, 86.60254037844398, 26.308997114916444, -0.5235987755982965),
        on_arc(-13.397459621556266, 50.00000000000021, 27.617994229832888, -1.0471975511965952),
        point(0.0, 0.0, 40.0, 28.926990816987246, -FRAC_PI_2, NAN),
    ];
    assert_route(&nodes, 2, 0.0, Some(&south), &expected);
}

/// On a tight circle the ship must still come within 15 of the meeting point; the point to begin slowing at keeps the
/// meeting's heading, and the arc moves at its own speed.
#[test]
fn a_tight_arrival_keeps_its_least_nearness() {
    let north = Arrival { goal: [0.0; 2], face: FRAC_PI_2, turn_radius: 20.0, deceleration: 30.0 };
    let nodes = [
        node(-2000.0, -20.0, 0.0, 0.0, 200.0, Step::Start, 0),
        node(-20.000000000000227, -20.00000000000738, 0.25, 10.0, 40.0, Step::ToLeftTangent, 0),
        node(0.0, 0.0, FRAC_PI_2, 11.0, 36.0, Step::ArcToFacing, 1),
    ];
    let arc = |x: f64, y: f64, time: f64, heading: f64| RoutePoint { speed: 36.0, ..on_arc(x, y, time, heading) };
    let expected = [
        point(-660.0000000000002, -20.000000000004995, 200.0, 6.699999999999999, 0.25, 15.0),
        point(-20.000000000000227, -20.00000000000738, 40.0, 10.0, 0.25, 15.0),
        arc(-10.000000000000203, -17.32050807568889, 10.333333515629846, 0.5235987755982872),
        arc(-2.6794919243113426, -10.000000000000197, 10.666667031259692, 1.047197551196586),
        point(0.0, 0.0, 36.0, 11.0, FRAC_PI_2, NAN),
    ];
    assert_route(&nodes, 2, 0.0, Some(&north), &expected);
}

#[test]
fn a_meeting_too_near_to_slow_before_gets_no_slowing_point() {
    let north = Arrival { goal: [0.0; 2], face: FRAC_PI_2, turn_radius: 100.0, deceleration: 30.0 };
    let nodes = [
        node(-200.0, -100.0, 0.0, 0.0, 200.0, Step::Start, 0),
        node(-100.0, -100.0, 0.0, 1.0, 40.0, Step::ToLeftTangent, 0),
    ];
    assert_route(&nodes, 1, 0.0, Some(&north), &[point(-100.0, -100.0, 40.0, 1.0, 0.0, 50.0)]);
}

/// Half a turn is six steps of the arc, and the sixth falls on the goal, which closes the route itself.
#[test]
#[expect(clippy::approx_constant, reason = "the reference's heading, a bit past a third of a half turn")]
fn a_half_circle_arc_ends_on_the_goal_once() {
    let north = Arrival { goal: [0.0; 2], face: FRAC_PI_2, turn_radius: 100.0, deceleration: 30.0 };
    let nodes = [
        node(-200.0, 1000.0, -FRAC_PI_2, 0.0, 40.0, Step::Start, 0),
        node(-200.0, 0.0, -FRAC_PI_2, 25.0, 40.0, Step::ToLeftTangent, 0),
        node(0.0, 0.0, FRAC_PI_2, 25.0 + (PI * 100.0) / 40.0, 40.0, Step::ArcToFacing, 1),
    ];
    let expected = [
        point(-200.0, 0.0, 40.0, 25.0, -FRAC_PI_2, 50.0),
        on_arc(-186.60254037844388, -49.999999999999986, 26.308996938995747, -1.0471975511965979),
        on_arc(-150.00000000000003, -86.60254037844386, 27.617993877991495, -0.5235987755982991),
        on_arc(-100.0, -100.0, 28.926990816987242, 0.0),
        on_arc(-50.000000000000014, -86.60254037844388, 30.23598775598299, 0.5235987755982987),
        on_arc(-13.397459621556152, -50.000000000000014, 31.544984694978737, 1.0471975511965974),
        point(0.0, 0.0, 40.0, 32.853981633974485, FRAC_PI_2, NAN),
    ];
    assert_route(&nodes, 2, 0.0, Some(&north), &expected);
}
