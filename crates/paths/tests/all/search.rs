//! The space search as the reference's `engineFind` and `findOnce` run it, with the game's own constants: when a ship
//! flies straight, the route it flies round what is in the way, how many states each try spends, and when it searches
//! again with the ships about its start left out. Every expected value is the reference's own, worked out on these
//! scenes with libm's sine and cosine.

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use libm::{cos, sin};
use paths::{Constants, Extent, Field, Found, LOOSE_START, PathCore, RoutePoint, Scene, Searched, Ship, Still};

const NAN: f64 = f64::NAN;

/// The constants as `pathfind.js` defaults them where the game's data leaves them out.
pub(super) fn game() -> Constants {
    Constants {
        max_expansions: 3500.0,
        coefficient: 0.66,
        min_obstacle: 15.0,
        expansion_distance: 300.0,
        rotations: 24.0,
        tries: 6.0,
        expansion_growth: 1.7,
        rotation_increment: 0.5,
        forward_increment: 0.5,
        occupation: 1.2,
        static_bonus: 0.0,
        wait_cost: 0.8,
        wait_distance: 20.0,
        slow: 0.2,
        cutoff: 0.25,
        off_map: 20.0,
        horizon: 135.0,
        align: 0.6,
        match_face: 10.0 * PI / 180.0,
        penalty_180: 1.5,
    }
}

fn round(reach: f64) -> Extent {
    Extent { long: reach, wide: reach, radius: reach }
}

/// A ship of reach 20 standing at the origin, heading along x, with a top speed of 100.
pub(super) fn ship() -> Ship {
    Ship {
        id: 7,
        max_speed: 100.0,
        turn_rate: 1.0,
        acceleration: 10.0,
        radius: 20.0,
        layer: 1,
        extent: round(20.0),
        asteroid_damage: true,
        shielded: true,
        through: 0,
        ..Ship::default()
    }
}

pub(super) fn still(id: u64, x: f64, y: f64, reach: f64, structure: bool) -> Still {
    Still { id, x, y, facing: [1.0, 0.0], extent: round(reach), layer: 1, structure }
}

/// A core with a ring every 50 units round a taken goal, on a map 10,000 square about the origin.
fn core(still: Vec<Still>, constants: Constants) -> PathCore {
    let mut core = PathCore::new(constants, 50.0);
    core.set_scene(Scene { min: [-5000.0; 2], max: [5000.0; 2], still, ..Scene::default() });
    core
}

/// A ring of structures of reach 60 about the origin, side by side with no way between them.
fn wall(radius: f64, count: u32) -> Vec<Still> {
    let place = |k: u32| f64::from(k) * 2.0 * PI / f64::from(count);
    (0..count).map(|k| still(10 + u64::from(k), radius * cos(place(k)), radius * sin(place(k)), 60.0, true)).collect()
}

pub(super) fn point(x: f64, y: f64, speed: f64, time: f64, heading: f64, close: f64) -> RoutePoint {
    RoutePoint { x, y, speed, time, heading, turn: false, close, arc: false }
}

fn on_arc(x: f64, y: f64, speed: f64, time: f64, heading: f64) -> RoutePoint {
    RoutePoint { arc: true, ..point(x, y, speed, time, heading, NAN) }
}

/// Compared as printed, so that a point's missing nearness (not a number) matches.
pub(super) fn assert_searched(searched: &Searched, found: Found, states: f64) {
    assert_eq!(format!("{searched:?}"), format!("{:?}", Searched { found, states }));
}

fn kind(searched: &Searched) -> (&'static str, f64) {
    let kind = match searched.found {
        Found::Straight => "straight",
        Found::Route(_) => "route",
        Found::Nothing => "nothing",
        Found::Detour { .. } => "detour",
    };
    (kind, searched.states)
}

#[test]
fn a_clear_way_is_flown_straight_without_a_search() {
    let core = core(Vec::new(), game());
    assert_searched(&core.engine_find(&ship(), [1000.0, 0.0], None), Found::Straight, 0.0);
    // A facing to arrive on counts only 40 units or more from the goal.
    assert_searched(&core.engine_find(&ship(), [30.0, 0.0], Some(FRAC_PI_2)), Found::Straight, 0.0);
}

#[test]
fn a_facing_to_arrive_on_is_searched_for_even_on_a_clear_way_and_flown_round_an_arc() {
    let core = core(Vec::new(), game());
    let route = vec![
        point(500.0, 0.0, 100.0, 10.0, 0.0, NAN),
        point(800.0, 0.0, 100.0, 13.0, 0.0, NAN),
        point(977.7777777777778, -19.876159799998014, 100.0, 14.788854381999831, -0.11134101434096322, NAN),
        point(977.7777777777778, -19.876159799998014, 20.0, 14.788854381999831, -0.11134101434096322, 15.0),
        on_arc(988.0135790027003, -18.324370427588505, 20.0, 15.31245315759813, 0.4122577612573366),
        on_arc(996.1021482053663, -11.862580797297788, 20.0, 15.83605193319643, 0.9358565368556355),
        on_arc(999.8761597999982, -2.2222222222221855, 20.0, 16.359650708794728, 1.4594553124539345),
        point(1000.0, 0.0, 20.0, 16.47099172313569, FRAC_PI_2, NAN),
    ];
    assert_searched(&core.engine_find(&ship(), [1000.0, 0.0], Some(FRAC_PI_2)), Found::Route(route), 121.0);
}

#[test]
fn a_still_ship_in_the_way_is_flown_round() {
    let core = core(vec![still(1, 1500.0, 0.0, 100.0, false)], game());
    let route = vec![
        point(500.0, 0.0, 100.0, 10.0, 0.0, NAN),
        point(525.8819045102521, -3.4074173710931706, 100.0, 10.26179938779915, -0.2617993877991494, NAN),
        point(551.7638090205041, -6.81483474218634, 100.0, 10.523598775598298, 0.0, NAN),
        point(851.7638090205041, -6.81483474218634, 100.0, 13.523598775598298, 0.0, NAN),
        point(852.0810367294828, -6.814331573823731, 100.0, 13.526771058008727, 0.003172282410428531, NAN),
        point(877.952001738118, -3.324826775058846, 100.0, 13.788570445807876, 0.26497167020957796, NAN),
        point(1167.4819778367355, 75.23975137778287, 100.0, 16.788570445807878, 0.26497167020957796, NAN),
        point(1457.011953935353, 153.80432953062459, 100.0, 19.788570445807878, 0.26497167020957796, NAN),
        point(1482.8829189439882, 157.29383432938948, 100.0, 20.05036983360703, 0.0031722824104285507, NAN),
        point(1493.5128102216913, 156.76116096225357, 100.0, 20.156852425828504, -0.10331030981104625, NAN),
        point(3000.0, 0.0, 100.0, 35.30306553192331, -0.10368425916504803, NAN),
    ];
    assert_searched(&core.engine_find(&ship(), [3000.0, 0.0], None), Found::Route(route), 184.0);
}

#[test]
fn a_taken_goal_is_flown_to_the_free_place_nearest_it() {
    let core = core(vec![still(1, 1000.0, 0.0, 100.0, false)], game());
    // The free place, 850 along, is clear of the ship in the way: straight there.
    assert_searched(&core.engine_find(&ship(), [1000.0, 0.0], None), Found::Straight, 0.0);
    let route = vec![
        point(500.0, 0.0, 100.0, 10.0, 0.0, NAN),
        point(525.8819045102521, -3.4074173710931706, 100.0, 10.26179938779915, -0.2617993877991494, NAN),
        point(551.7638090205041, -6.81483474218634, 100.0, 10.523598775598298, 0.0, NAN),
        point(829.0516812122236, -19.97750463588404, 100.0, 13.29959985526923, -0.047433724704511925, NAN),
        point(829.0516855580609, -19.97750484217708, 20.0, 13.30036149654977, -0.047433724704511925, 15.0),
        on_arc(839.1674880235936, -17.77518391852156, 20.0, 13.823960272148069, 0.4761652684303268),
        on_arc(846.8268694765825, -10.810016818583499, 20.0, 14.347559047746369, 0.9997640440286257),
        on_arc(849.9775048421772, -0.9483144419391298, 20.0, 14.871157823344667, 1.5233628196269247),
        point(850.0, 1.8369701987210297e-14, 20.0, 14.918591330512639, FRAC_PI_2, NAN),
    ];
    assert_searched(&core.engine_find(&ship(), [1000.0, 0.0], Some(FRAC_PI_2)), Found::Route(route), 68.0);
}

/// Hemmed in by the ship beside it, each of the first five tries ends after 5 states; the sixth, at half speed, gets
/// round.
#[test]
fn tries_that_find_nothing_are_followed_by_wider_softer_and_at_last_slower_ones() {
    let core = core(vec![still(1, 500.0, 0.0, 100.0, false)], game());
    let route = vec![
        point(125.0, 0.0, 50.0, 5.0, 0.0, NAN),
        point(160.35533905932738, -14.644660940672624, 50.0, 5.785398163397448, -FRAC_PI_4, NAN),
        point(513.9087296526011, -368.19805153394634, 50.0, 15.78539816339745, -FRAC_PI_4, NAN),
        point(549.2640687119284, -382.84271247461896, 50.0, 16.5707963267949, 0.0, NAN),
        point(1049.2640687119283, -382.84271247461896, 50.0, 26.5707963267949, 0.0, NAN),
        point(1435.2634093343927, -382.84271247461896, 50.0, 34.29078313924419, 0.0, NAN),
        point(1470.6187483937201, -397.4873734152916, 50.0, 35.076181302641636, -FRAC_PI_4, NAN),
        point(1485.2634093343927, -432.84271247461896, 50.0, 35.86157946603908, -FRAC_PI_2, NAN),
        point(1470.6187483937201, -468.19805153394634, 50.0, 36.64697762943653, -2.356194490192345, NAN),
        point(1435.2634093343927, -482.84271247461896, 50.0, 37.43237579283397, -PI, NAN),
        point(1399.9080702750653, -468.19805153394634, 50.0, 38.21777395623142, -3.9269908169872414, NAN),
        point(1397.2442803431034, -465.31648390239894, 50.0, 38.29627776463897, -4.005494625394792, NAN),
        point(1000.0, 0.0, 50.0, 50.53265710587552, 2.277438986270134, NAN),
    ];
    assert_searched(&core.find_once(&ship(), [1000.0, 0.0], 0.0, None), Found::Route(route), 103.0);
}

/// 100 states and one over for each of the first two tries; from the third, each try's states grow by the growth.
#[test]
fn each_try_spends_up_to_its_states_and_later_tries_more() {
    let tried = |tries: f64, growth: f64| {
        let constants = Constants { max_expansions: 100.0, tries, expansion_growth: growth, ..game() };
        kind(&core(wall(1000.0, 64), constants).engine_find(&ship(), [3000.0, 0.0], None))
    };
    assert_eq!(tried(1.0, 1.7), ("nothing", 101.0));
    assert_eq!(tried(2.0, 1.7), ("nothing", 202.0));
    assert_eq!(tried(3.0, 1.7), ("nothing", 373.0));
    assert_eq!(tried(3.0, 2.0), ("nothing", 403.0));
}

#[test]
fn the_budget_ends_the_tries_once_spent() {
    let mut core = core(vec![still(1, 1500.0, 0.0, 100.0, false)], game());
    for (budget, states) in [(0.0, 0.0), (1.0, 2.0), (10.0, 11.0), (50.0, 51.0)] {
        core.set_budget(budget);
        assert_eq!(kind(&core.engine_find(&ship(), [3000.0, 0.0], None)), ("nothing", states), "budget {budget}");
    }
}

/// The ship beside the start is left out of the second search, which then sees the way clear; the states of both
/// are counted.
#[test]
fn a_search_that_finds_nothing_is_tried_again_with_the_ships_about_the_start_left_out() {
    let mut core = core(vec![still(1, 500.0, 0.0, 100.0, false)], game());
    assert_searched(&core.find_once(&ship(), [1000.0, 0.0], LOOSE_START, None), Found::Straight, 0.0);
    core.set_budget(1.0);
    assert_eq!(kind(&core.find_once(&ship(), [1000.0, 0.0], 0.0, None)), ("nothing", 2.0));
    assert_searched(&core.engine_find(&ship(), [1000.0, 0.0], None), Found::Straight, 2.0);
}

/// From the edge of a ship's reach out to 600 beyond it; a wall 1000 out is too far.
#[test]
fn a_second_search_helps_only_with_a_ship_within_600_of_the_start() {
    let frees = |apart: f64| core(vec![still(1, apart, 0.0, 100.0, false)], game()).loose_start_frees_more(&ship());
    assert_eq!([119.0, 120.0, 719.0, 720.0].map(frees), [false, true, true, false]);
    assert!(!core(wall(1000.0, 64), game()).loose_start_frees_more(&ship()));
}

/// So fast that a frame's run is longer than the way to the goal, whose cell is then the start's: the start, already
/// on the facing, is not taken to have arrived.
#[test]
fn the_start_never_counts_as_arriving_on_a_facing() {
    let core = core(Vec::new(), game());
    let fast = Ship { heading: FRAC_PI_2, max_speed: 3000.0, ..ship() };
    let searched = core.engine_find(&fast, [60.0, 0.0], Some(FRAC_PI_2));
    let Found::Route(route) = &searched.found else { panic!("no route: {searched:?}") };
    assert_eq!((route.len(), searched.states), (10, 12.0));
    let last = route[9];
    assert_eq!([last.x, last.y, last.speed, last.time, last.heading], [60.0, 0.0, 600.0, 517.1061916192562, FRAC_PI_2]);
}

/// From 37 to 40 at 100 a second squared would take 0.03 seconds.
#[test]
fn speeding_up_takes_a_frame_at_least() {
    let core = core(vec![still(1, 1500.0, 0.0, 100.0, false)], game());
    let searched =
        core.engine_find(&Ship { speed: 37.0, max_speed: 40.0, acceleration: 100.0, ..ship() }, [3000.0, 0.0], None);
    let Found::Route(route) = &searched.found else { panic!("no route: {searched:?}") };
    assert_eq!((route.len(), searched.states), (13, 358.0));
    let first = route[0];
    assert_eq!([first.x, first.y, first.speed, first.time, first.heading], [1.155, 0.0, 40.0, 1.0 / 30.0, 0.0]);
}

/// As one turning at 0.5 a second and speeding up at 20.
#[test]
fn a_ship_that_neither_turns_nor_speeds_up_is_searched_for_as_one_that_does() {
    let core = core(vec![still(1, 1500.0, 0.0, 100.0, false)], game());
    for turn_rate in [0.0, 0.5] {
        let acceleration = turn_rate * 40.0;
        let searched = core.engine_find(&Ship { turn_rate, acceleration, ..ship() }, [3000.0, 0.0], None);
        let Found::Route(route) = &searched.found else { panic!("no route: {searched:?}") };
        assert_eq!((route.len(), searched.states), (12, 210.0), "turning at {turn_rate}");
        let (first, last) = (route[0], route[11]);
        assert_eq!([first.x, first.y, first.speed, first.time, first.heading], [250.0, 0.0, 100.0, 5.0, 0.0]);
        assert_eq!([last.x, last.y, last.time, last.heading], [3000.0, 0.0, 32.833714516485244, -0.11784973462610018]);
    }
}

/// An asteroid field across a map 800 wide, with the cost of crossing what is in the way light: four tries find
/// nothing, and the fifth, crossing fields at a cost, gets through.
#[test]
fn fields_are_crossed_only_from_the_fifth_try() {
    let searched = |tries: f64| {
        let mut core = core(Vec::new(), Constants { min_obstacle: 1.0, tries, ..game() });
        let asteroids = Field { x: 1500.0, y: 0.0, radius: 600.0, asteroid: true, ion: false, nebula: false };
        core.set_scene(Scene {
            min: [-1000.0, -400.0],
            max: [5000.0, 400.0],
            fields: vec![asteroids],
            ..Scene::default()
        });
        core.engine_find(&ship(), [3000.0, 0.0], None)
    };
    assert_eq!(kind(&searched(4.0)), ("nothing", 23069.0));
    let six = searched(6.0);
    let Found::Route(route) = &six.found else { panic!("no route: {six:?}") };
    assert_eq!((route.len(), six.states), (36, 32226.0));
    let (crossing, last) = (route[9], route[35]);
    assert_eq!([crossing.x, crossing.y, crossing.speed], [1718.9445627620191, 2.845162567150563, 100.0]);
    assert_eq!([last.x, last.y, last.time], [3000.0, 0.0, 58.381282521966405]);
}

#[test]
fn a_ship_with_no_top_speed_is_searched_for_at_40() {
    let core = core(vec![still(1, 1500.0, 0.0, 100.0, false)], game());
    let searched = core.engine_find(&Ship { max_speed: 0.0, ..ship() }, [3000.0, 0.0], None);
    let Found::Route(route) = &searched.found else { panic!("no route: {searched:?}") };
    assert_eq!((route.len(), searched.states), (13, 322.0));
    let last = route[12];
    assert_eq!([last.x, last.y, last.speed, last.time], [3000.0, 0.0, 40.0, 77.74571506935115]);
}
