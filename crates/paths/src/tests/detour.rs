//! The detour, as the reference's `find` flies one where its search finds no way: round the end of a wall the search
//! has too few states to get round, as near as it can come to a goal it cannot reach, within its budget, and none
//! where it cannot leave the start's cell. Every expected value is the reference's own, worked out on these scenes
//! with libm's sine and cosine.

use super::search::{assert_searched, game, point, ship, still};
use crate::{Constants, Field, Found, PathCore, RoutePoint, Scene, Ship, Still};
use core::f64::consts::{FRAC_PI_2, PI};
use libm::{cos, sin};

const NAN: f64 = f64::NAN;

/// The game's constants, but for one try of 60 states: too few to search round a long wall.
fn tight() -> Constants {
    Constants { max_expansions: 60.0, tries: 1.0, ..game() }
}

/// A core searching with `tight` constants on a map 10,000 square about the origin.
fn core(still: Vec<Still>, fields: Vec<Field>) -> PathCore {
    let mut core = PathCore::new(tight(), 50.0);
    core.set_scene(Scene { min: [-5000.0; 2], max: [5000.0; 2], still, fields, ..Scene::default() });
    core
}

/// Structures of reach 60 every 100 units along the line x = `x`, from y = `from` to y = `to`.
fn line(x: f64, from: f64, to: f64) -> Vec<Still> {
    let count = ((to - from) / 100.0) as u32;
    (0..=count).map(|k| still(100 + u64::from(k), x, from + f64::from(k) * 100.0, 60.0, true)).collect()
}

/// Structures of reach 60 in a ring about a centre, side by side with no way between them.
fn ring([x, y]: [f64; 2], radius: f64, count: u32) -> Vec<Still> {
    let place = |k: u32| f64::from(k) * 2.0 * PI / f64::from(count);
    (0..count)
        .map(|k| still(200 + u64::from(k), x + radius * cos(place(k)), y + radius * sin(place(k)), 60.0, true))
        .collect()
}

/// A detour's points, each flown straight to at top speed: place, speed, time and heading.
fn straight(points: &[[f64; 5]]) -> Vec<RoutePoint> {
    points.iter().map(|&[x, y, speed, time, heading]| point(x, y, speed, time, heading, NAN)).collect()
}

/// From the origin round the north end of `line(1500.0, -2000.0, 2000.0)` to (3000, 0).
fn round_the_wall() -> Vec<RoutePoint> {
    straight(&[
        [1350.0, 2150.0, 100.0, 25.387004549572207, 1.010109331812091],
        [1550.0, 2250.0, 100.0, 27.623072527071997, 0.4636476090008061],
        [2950.0, 150.0, 100.0, 52.86193145531992, -0.982793723247329],
        [3000.0, 0.0, 100.0, 54.44307028540411, -1.2490457723982544],
    ])
}

#[test]
fn a_wall_the_search_cannot_get_round_is_gone_round_by_a_detour() {
    let core = core(line(1500.0, -2000.0, 2000.0), Vec::new());
    assert_searched(&core.engine_find(&ship(), [3000.0, 0.0], None), Found::Nothing, 61.0);
    // The first leg is searched and found clear; the rest are clear of the wall, so flown straight unsearched.
    let detour = Found::Detour { route: round_the_wall(), partial: false };
    assert_searched(&core.find(&ship(), [3000.0, 0.0], None), detour, 61.0);
}

#[test]
fn a_facing_is_searched_for_on_the_last_leg_alone_and_that_leg_flown_straight_where_none_is_found() {
    let core = core(line(1500.0, -2000.0, 2000.0), Vec::new());
    // The search for the facing spends its 61 states and finds nothing, but the leg is clear.
    let detour = Found::Detour { route: round_the_wall(), partial: false };
    assert_searched(&core.find(&ship(), [3000.0, 0.0], Some(FRAC_PI_2)), detour, 122.0);
}

#[test]
fn a_goal_walled_in_is_come_as_near_to_as_the_way_goes_without_its_facing() {
    let core = core(ring([3000.0, 0.0], 400.0, 32), Vec::new());
    let route = straight(&[
        [3150.0, 650.0, 100.0, 32.16364407215078, 0.20349304525756276],
        [3450.0, 450.0, 100.0, 35.76919534761477, -0.5880026035475675],
        [3350.0, 350.0, 100.0, 37.18340890998786, -2.356194490192345],
    ]);
    let partial = Found::Detour { route, partial: true };
    assert_searched(&core.find(&ship(), [3000.0, 0.0], Some(FRAC_PI_2)), partial, 61.0);
}

#[test]
fn harmful_fields_are_kept_clear_of_as_still_ships_are() {
    let field = |k: u32| {
        let place = f64::from(k) * 2.0 * PI / 24.0;
        Field { x: 600.0 * cos(place), y: 600.0 * sin(place), radius: 150.0, asteroid: true, ion: false, nebula: false }
    };
    let core = core(Vec::new(), (0..24).map(field).collect());
    // Ringed in by asteroid fields, which it takes harm from, it comes as near the goal as the ring lets it.
    let route = straight(&[[350.0, 50.0, 100.0, 3.5355339059327378, 0.1418970546041639]]);
    assert_searched(&core.find(&ship(), [3000.0, 0.0], None), Found::Detour { route, partial: true }, 5.0);
}

#[test]
fn no_detour_is_flown_where_the_way_cannot_leave_the_start_s_cell() {
    // The goal is past the map's edge, in the start's own cell of the detour's grid.
    let core = core(line(6000.0, -3000.0, 3000.0), Vec::new());
    let ship = Ship { x: 4950.0, ..ship() };
    assert_searched(&core.find(&ship, [8000.0, 0.0], None), Found::Nothing, 61.0);
}

#[test]
fn a_detour_searches_within_the_budget_and_none_is_flown_without_one() {
    let mut core = core(line(1500.0, -2000.0, 2000.0), Vec::new());
    core.set_budget(0.0);
    assert_searched(&core.find(&ship(), [3000.0, 0.0], Some(FRAC_PI_2)), Found::Nothing, 0.0);
    // The search spends 11, and the search for the facing as many again.
    core.set_budget(10.0);
    let detour = Found::Detour { route: round_the_wall(), partial: false };
    assert_searched(&core.find(&ship(), [3000.0, 0.0], Some(FRAC_PI_2)), detour, 22.0);
}

#[test]
fn a_map_not_a_number_has_no_detour() {
    // Claude's call: the reference's way back to the start never ends here.
    let mut core = PathCore::new(tight(), 50.0);
    let still = line(1500.0, -2000.0, 2000.0);
    core.set_scene(Scene { min: [-5000.0; 2], max: [NAN, 5000.0], still, ..Scene::default() });
    assert_searched(&core.find(&ship(), [3000.0, 0.0], None), Found::Nothing, 61.0);
}
