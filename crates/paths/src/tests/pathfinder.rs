//! The battle's path finder as the reference's `Pathfinder` runs it in lockstep: what it files of the battle each step,
//! the moving ships' courses, and where each ship steers: straight, round a wall point by point, on a kept route where
//! a new search finds no way, to a free place where it is told to stop, and within the step's searches. Every
//! expected value is the reference's own, worked out on these battles with libm's sine and cosine.

use super::search::{game, point, ship};
use crate::{
    Battle, Constants, Extent, Order, Pathfinder, Route, RoutePoint, Ship, Solid, Steered, Still, Track, TrackPoint,
    Waypoint,
};
use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4};

const NAN: f64 = f64::NAN;

fn round(reach: f64) -> Extent {
    Extent { long: reach, wide: reach, radius: reach }
}

/// A ship standing at a place, in layer 1, with no top speed.
fn solid(id: u64, x: f64, y: f64, reach: f64) -> Solid {
    Solid { id, x, y, extent: round(reach), layer: 1, ..Solid::default() }
}

fn structure(id: u64, x: f64, y: f64, reach: f64) -> Solid {
    Solid { structure: true, ..solid(id, x, y, reach) }
}

/// Structures of reach 60 every 100 units along the line x = `x`, from y = `from` to y = `to`, numbered from `first`.
fn line(first: u64, x: f64, from: f64, to: f64) -> Vec<Solid> {
    let count = ((to - from) / 100.0) as u32;
    (0..=count).map(|k| structure(first + u64::from(k), x, from + f64::from(k) * 100.0, 60.0)).collect()
}

/// The battle at a time, on a map 10,000 square about the origin, without fields.
fn battle(time: f64, solid: &[Solid]) -> Battle<'_, [Solid]> {
    Battle { time, min: [-5000.0; 2], max: [5000.0; 2], fields: &[], solid }
}

/// The game's constants, but for one try of 60 states: too few to search round a long wall.
fn tight() -> Constants {
    Constants { max_expansions: 60.0, tries: 1.0, ..game() }
}

fn steered(ship: Ship, id: u64, group: f64) -> Steered {
    Steered { ship, order: Some(Order { id, group }) }
}

fn via(x: f64, y: f64, speed: Option<f64>) -> Option<Waypoint> {
    Some(Waypoint { x, y, via: true, speed })
}

/// Compared as printed, so that a point's missing nearness (not a number) matches.
fn assert_route(finder: &Pathfinder, id: u64, route: Option<Route>) {
    assert_eq!(format!("{:?}", finder.route(id)), format!("{:?}", route.as_ref()));
}

fn route(goal: [f64; 2], points: Option<Vec<RoutePoint>>, next: usize, [version, order]: [u64; 2]) -> Route {
    Route { goal, face: None, points, partial: false, next, version, order: Some(order), check: 0.0, again: 0.0 }
}

fn still_of(finder: &Pathfinder) -> Vec<(u64, f64, f64, [f64; 2])> {
    finder.core().scene().still.iter().map(|still: &Still| (still.id, still.x, still.y, still.facing)).collect()
}

#[test]
fn structures_and_ships_standing_all_but_still_are_filed_and_each_change_of_the_structures_counted() {
    let mut finder = Pathfinder::new(game(), 50.0);
    let solid = [
        // Its obstacle stands 100 along it and 50 across, turned with it.
        Solid { heading: FRAC_PI_2, offset: Some([100.0, 50.0]), ..structure(1, 500.0, 0.0, 80.0) },
        Solid { speed: 1.0, max_speed: 50.0, heading: 0.5, ..solid(2, -300.0, 200.0, 30.0) },
        Solid { speed: 50.0, max_speed: 50.0, ..solid(3, 0.0, 0.0, 30.0) },
        Solid { dead: true, ..structure(4, 900.0, 900.0, 50.0) },
        Solid { hyper: true, ..structure(5, -900.0, 900.0, 50.0) },
    ];
    let filed =
        [(1, 450.0, 100.0, [6.123233995736766e-17, 1.0]), (2, -300.0, 200.0, [0.8775825618903728, 0.479425538604203])];
    finder.sync(&battle(0.0, &solid));
    assert_eq!((finder.version(), still_of(&finder)), (1, filed.to_vec()));
    finder.sync(&battle(0.0, &solid));
    assert_eq!(finder.version(), 1);
    // A ship slowing to under 2 is filed, but only the structures count.
    let mut solid = solid.to_vec();
    solid[2].speed = 1.5;
    finder.sync(&battle(0.0, &solid));
    let slowed = (3, 0.0, 0.0, [1.0, 0.0]);
    assert_eq!((finder.version(), still_of(&finder)), (1, vec![filed[0], filed[1], slowed]));
    solid[0].dead = true;
    finder.sync(&battle(0.0, &solid));
    assert_eq!((finder.version(), still_of(&finder)), (2, vec![filed[1], slowed]));
}

/// A course through its points (time, place), with its box and the way it heads.
fn track(id: u64, reach: f64, points: &[[f64; 3]], [low, high]: [[f64; 2]; 2], heading: [f64; 2]) -> Track {
    let points = points.iter().map(|&[time, x, y]| TrackPoint { time, x, y }).collect();
    Track { id, extent: round(reach), layer: 1, points, low, high, heading }
}

#[test]
fn a_moving_ship_s_course_runs_to_its_order_s_goal_or_ahead_and_is_kept_a_third_of_a_second() {
    let mut finder = Pathfinder::new(game(), 50.0);
    let going = Solid { speed: 50.0, max_speed: 120.0, order_goal: Some([1000.0, 500.0]), ..solid(3, 0.0, 0.0, 30.0) };
    let drifting = Solid { speed: 10.0, heading: FRAC_PI_4, ..solid(4, 100.0, -100.0, 25.0) };
    let mut solid = [going, drifting];
    // At half its top speed, as it is more than it flies at now.
    let to_goal = |[time, x]: [f64; 2], end: f64| {
        let points = [[time, x, 0.0], [end, 1000.0, 500.0]];
        track(3, 30.0, &points, [[x - 30.0, -30.0], [1030.0, 530.0]], [1.0, 0.0])
    };
    let first = to_goal([10.0, 0.0], 28.63389981249825);
    assert_eq!(finder.track_of(&battle(10.0, &solid), 3), Some(&first));
    // Without an order, ahead over the horizon at half of 40, as it has no top speed.
    let points = [[10.0, 100.0, -100.0], [144.99999999999997, 2009.1883092036783, 1809.188309203678]];
    let corners = [[75.0, -125.0], [2034.1883092036783, 1834.188309203678]];
    // Heading an eighth of a turn, its sine a bit below its cosine.
    let drift = track(4, 25.0, &points, corners, [FRAC_1_SQRT_2, FRAC_1_SQRT_2 - f64::EPSILON / 2.0]);
    assert_eq!(finder.track_of(&battle(10.0, &solid), 4), Some(&drift));
    solid[0].x = 20.0;
    assert_eq!(finder.track_of(&battle(10.2, &solid), 3), Some(&first));
    let later = to_goal([10.4, 20.0], 28.736363385966754);
    assert_eq!(finder.track_of(&battle(10.4, &solid), 3), Some(&later));
    // A time before the courses were worked out has them worked out again.
    let earlier = to_goal([10.3, 20.0], 28.636363385966757);
    assert_eq!(finder.track_of(&battle(10.3, &solid), 3), Some(&earlier));
    assert_eq!(finder.track_of(&battle(10.3, &solid), 5), None);
}

/// The route round `line(100, 1500.0, -2000.0, 2000.0)` from the origin to (3000, 0), found at 0.6 seconds.
fn round_the_wall() -> Vec<RoutePoint> {
    let points = [
        [1350.0, 2150.0, 25.98700454957221, 1.010109331812091],
        [1550.0, 2250.0, 28.223072527072, 0.4636476090008061],
        [2950.0, 150.0, 53.46193145531992, -0.982793723247329],
        [3000.0, 0.0, 55.04307028540411, -1.2490457723982544],
    ];
    points.iter().map(|&[x, y, time, heading]| point(x, y, 100.0, time, heading, NAN)).collect()
}

/// The ship and the wall, the ship standing at a place.
fn walled(ship: &Ship) -> Vec<Solid> {
    let mut solid = vec![Solid { heading: ship.heading, max_speed: 100.0, ..solid(7, ship.x, ship.y, 20.0) }];
    solid.extend(line(100, 1500.0, -2000.0, 2000.0));
    solid
}

#[test]
fn a_clear_way_is_flown_straight_and_a_wall_gone_round_point_by_point() {
    let mut finder = Pathfinder::new(tight(), 50.0);
    let solid = walled(&ship());
    finder.sync(&battle(0.0, &solid));
    let asking = steered(ship(), 1, 1.0);
    assert_eq!(finder.next(&battle(0.0, &solid), &asking, [0.0, 1000.0], false, None, 0.0), None);
    let straight = Route { check: 1.0, again: 0.5, ..route([0.0, 1000.0], None, 0, [1, 1]) };
    assert_route(&finder, 7, Some(straight));
    // Found again on a goal moved more than 150, once half a second is up.
    finder.sync(&battle(0.6, &solid));
    let first = finder.next(&battle(0.6, &solid), &asking, [3000.0, 0.0], false, None, 0.0);
    assert_eq!(first, via(1350.0, 2150.0, Some(100.0)));
    let walled_route = Route { check: 1.6, again: 1.1, ..route([3000.0, 0.0], Some(round_the_wall()), 0, [1, 1]) };
    assert_route(&finder, 7, Some(walled_route.clone()));
    // Within 60 of the first point, it steers for the second.
    let near = Ship { x: 1340.0, y: 2100.0, heading: 0.9, ..ship() };
    let solid = walled(&near);
    finder.sync(&battle(0.7, &solid));
    let asking = steered(near, 1, 1.0);
    let second = finder.next(&battle(0.7, &solid), &asking, [3000.0, 0.0], false, None, 0.0);
    assert_eq!(second, via(1550.0, 2250.0, Some(100.0)));
    assert_route(&finder, 7, Some(Route { next: 1, ..walled_route }));
    finder.forget(7);
    assert_route(&finder, 7, None);
}

#[test]
fn a_search_that_finds_no_way_keeps_the_route_under_its_order_or_one_moving_a_group_and_else_stops_the_ship() {
    let mut finder = Pathfinder::new(tight(), 50.0);
    let solid = walled(&ship());
    finder.sync(&battle(0.6, &solid));
    finder.next(&battle(0.6, &solid), &steered(ship(), 1, 1.0), [3000.0, 0.0], false, None, 0.0);
    let near = Ship { x: 1340.0, y: 2100.0, heading: 0.9, ..ship() };
    finder.sync(&battle(0.7, &walled(&near)));
    finder.next(&battle(0.7, &walled(&near)), &steered(near, 1, 1.0), [3000.0, 0.0], false, None, 0.0);
    // Taken beside the map's edge, with a goal past it and a wall past that: no way is found.
    let edge = Ship { x: 4950.0, ..ship() };
    let mut solid = walled(&edge);
    solid.extend(line(200, 6000.0, -3000.0, 3000.0));
    finder.sync(&battle(1.5, &solid));
    assert_eq!(finder.version(), 2);
    let kept = finder.next(&battle(1.5, &solid), &steered(edge, 1, 1.0), [8000.0, 0.0], false, None, 0.0);
    assert_eq!(kept, via(1550.0, 2250.0, Some(100.0)));
    let held =
        |time: f64| Route { check: time, again: time, ..route([3000.0, 0.0], Some(round_the_wall()), 1, [2, 1]) };
    assert_route(&finder, 7, Some(held(3.5)));
    finder.sync(&battle(3.6, &solid));
    let group = finder.next(&battle(3.6, &solid), &steered(edge, 2, 2.0), [8000.0, 0.0], false, None, 0.0);
    assert_eq!(group, kept);
    assert_route(&finder, 7, Some(held(5.6)));
    // Under another order of one ship, the route found is none, and the ship stops ahead, short of the map's edge.
    finder.sync(&battle(5.7, &solid));
    let other = finder.next(&battle(5.7, &solid), &steered(edge, 3, 1.0), [8000.0, 0.0], false, None, 0.0);
    assert_eq!(other, via(4999.95, 0.0, Some(0.0)));
    let none = Route { check: 7.7, again: 7.7, ..route([8000.0, 0.0], Some(Vec::new()), 0, [2, 3]) };
    assert_route(&finder, 7, Some(none));
}

#[test]
fn a_step_makes_six_searches_at_most_and_a_ship_left_without_one_searches_the_next() {
    let mut finder = Pathfinder::new(game(), 50.0);
    let place = |id: u32| f64::from(id) * 300.0;
    let solid: Vec<Solid> =
        (1..=7).map(|id| Solid { max_speed: 100.0, ..solid(u64::from(id), place(id), 0.0, 20.0) }).collect();
    let next = |finder: &mut Pathfinder, time: f64, id: u32| {
        let asking = steered(Ship { id: u64::from(id), x: place(id), ..ship() }, u64::from(id), 1.0);
        finder.next(&battle(time, &solid), &asking, [place(id), 1000.0], false, None, 0.0)
    };
    let found = |id: u32, [check, again]: [f64; 2]| {
        Some(Route { check, again, ..route([place(id), 1000.0], None, 0, [1, u64::from(id)]) })
    };
    finder.sync(&battle(2.0, &solid));
    // Each looked at again after a second, later by a twentieth for each of its id's remainder by 7.
    for (id, check) in (1..=6).zip([3.05, 3.1, 3.15, 3.2, 3.25, 3.3]) {
        assert_eq!(next(&mut finder, 2.0, id), None);
        assert_route(&finder, u64::from(id), found(id, [check, 2.5]));
    }
    assert_eq!(next(&mut finder, 2.0, 7), None);
    assert_route(&finder, 7, None);
    finder.sync(&battle(2.1, &solid));
    assert_eq!(next(&mut finder, 2.1, 7), None);
    assert_route(&finder, 7, found(7, [3.1, 2.6]));
}

#[test]
fn a_ship_told_to_stop_at_a_taken_goal_stops_at_the_nearest_free_place_looked_for_again_each_second() {
    let mut finder = Pathfinder::new(game(), 50.0);
    let mut solid = vec![Solid { max_speed: 100.0, ..solid(7, 0.0, 0.0, 20.0) }, solid(2, 1000.0, 0.0, 60.0)];
    let asking = steered(ship(), 1, 1.0);
    finder.sync(&battle(4.0, &solid));
    let free = [900.0, 1.2246467991473532e-14];
    let stop = Some(Waypoint { x: free[0], y: free[1], via: false, speed: None });
    assert_eq!(finder.next(&battle(4.0, &solid), &asking, [1000.0, 0.0], true, None, 0.0), stop);
    assert_eq!(finder.slot_of(7), Some(free));
    assert_route(&finder, 7, Some(Route { check: 5.0, again: 4.5, ..route(free, None, 0, [1, 1]) }));
    // The goal freed, the place is kept until the second is up.
    solid[1].x = 3000.0;
    finder.sync(&battle(4.5, &solid));
    assert_eq!(finder.next(&battle(4.5, &solid), &asking, [1000.0, 0.0], true, None, 0.0), stop);
    finder.sync(&battle(5.5, &solid));
    assert_eq!(finder.next(&battle(5.5, &solid), &asking, [1000.0, 0.0], true, None, 0.0), None);
    assert_eq!(finder.slot_of(7), None);
}

/// A goal so far out that its cells pass what `i64` holds: the sweep of the step to it counts its cells without
/// overflowing, and the ship flies straight at it.
#[test]
fn a_goal_past_the_cells_that_can_be_numbered_is_flown_straight_at() {
    let mut finder = Pathfinder::new(game(), 50.0);
    let wall = [structure(9, 2000.0, 2000.0, 40.0)];
    let mover = steered(ship(), 1, 1.0);
    for step in 0..4 {
        finder.sync(&battle(f64::from(step), &wall));
        assert_eq!(finder.next(&battle(f64::from(step), &wall), &mover, [5e21, 0.0], false, None, 0.0), None);
    }
}
