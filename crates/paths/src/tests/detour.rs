//! The detour, as the reference's `find` flies one where its search finds no way: round the end of a wall the search
//! has too few states to get round, as near as it can come to a goal it cannot reach, within its budget, and none
//! where it cannot leave the start's cell. Every expected value is the reference's own, worked out on these scenes
//! with libm's sine and cosine.

use super::search::{assert_searched, game, point, ship, still};
use crate::{Constants, Extent, Field, Found, PathCore, RoutePoint, Scene, Ship, Still, Track, TrackPoint};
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

/// The long wall, with a moving ship idling on the detour's first leg, and a search of one try of 100 states. The
/// detour does not see the moving ship, but its first leg's search steers round it.
fn idling_core() -> PathCore {
    let points = vec![TrackPoint { time: 0.0, x: 600.0, y: 950.0 }, TrackPoint { time: 200.0, x: 610.0, y: 950.0 }];
    let extent = Extent { long: 40.0, wide: 40.0, radius: 40.0 };
    let idling =
        Track { id: 50, extent, layer: 1, points, low: [560.0, 910.0], high: [650.0, 990.0], heading: [1.0, 0.0] };
    let mut core = PathCore::new(Constants { max_expansions: 100.0, tries: 1.0, ..game() }, 50.0);
    let still = line(1500.0, -2000.0, 2000.0);
    core.set_scene(Scene { min: [-5000.0; 2], max: [5000.0; 2], still, tracks: vec![idling], ..Scene::default() });
    core
}

#[test]
fn a_leg_the_search_flies_is_flown_as_found_and_the_legs_after_it_timed_on_from_its_end() {
    let core = idling_core();
    let mut route =
        vec![RoutePoint { turn: true, ..point(0.0, 0.0, 0.0, 0.17453292519943295, 0.17453292519943295, NAN) }];
    route.extend(straight(&[
        [492.403876506104, 86.82408883346517, 100.0, 10.174532925199433, 0.17453292519943295],
        [517.3008849134809, 94.67408543102098, 100.0, 10.436332312998582, 0.43633231299858233],
        [539.3178197080648, 108.70041982278816, 100.0, 10.698131700797731, 0.6981317007977317],
        [556.95426316831, 127.94722049958135, 100.0, 10.95993108859688, 0.959931088596881],
        [568.1350662052697, 148.79276485353307, 100.0, 11.197033561402563, 1.1970335614025633],
        [1350.0, 2150.0, 100.0, 32.68224515612605, 1.198335729714076],
        // Two legs clear of the wall, flown straight.
        [1550.0, 2250.0, 100.0, 34.918313133625844, 0.4636476090008061],
        [2950.0, 150.0, 100.0, 60.157172061873766, -0.982793723247329],
        // The last, onto the facing, searched.
        [2961.5215548839697, 126.57485864985418, 100.0, 60.41897144967292, -1.2445931110464785],
        [2986.855255554858, 51.686918296831806, 100.0, 61.20954086471501, -1.2445931110464785],
        [2999.3184334480197, 5.176690942526307, 100.0, 61.69105224067053, -1.3089808900852558],
    ]));
    route.push(point(2999.3184337565744, 5.176689791057925, 20.0, 61.69145092064007, -1.3089808900852558, 15.0));
    route.push(point(3000.0, 0.0, 20.0, 61.953266297745074, -FRAC_PI_2, NAN));
    let detour = Found::Detour { route, partial: false };
    assert_searched(&core.find(&ship(), [3000.0, 0.0], Some(-FRAC_PI_2)), detour, 187.0);
}

#[test]
fn a_detour_whose_states_run_out_before_a_leg_to_search_stops_short_there() {
    let mut core = idling_core();
    // The first leg's search spends the budget and finds nothing, but the leg is clear; the last is not reached.
    core.set_budget(10.0);
    let route = round_the_wall().into_iter().take(3).collect();
    assert_searched(&core.find(&ship(), [3000.0, 0.0], Some(-FRAC_PI_2)), Found::Detour { route, partial: true }, 22.0);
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
