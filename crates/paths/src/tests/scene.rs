//! The scene a search looks through, as the reference's `pathcore.js` sees it once `pathworker.js` has filed it:
//! where a moving ship is, the fields a ship steers round, the free place nearest a goal, and what a step runs into,
//! plainly and as a search gathers it. Every expected value is the reference's own, worked out on these scenes with
//! libm's sine and cosine.

use crate::{
    Constants, Extent, FIELD, Field, Leg, MOVING, PathCore, STILL, Scene, Scope, Ship, Still, Track, TrackPoint,
};
use core::f64::consts::FRAC_PI_2;

fn round(reach: f64) -> Extent {
    Extent { long: reach, wide: reach, radius: reach }
}

/// A ship of reach 20 at the origin heading along x, in layer 1, harmed by asteroids and shielded.
fn ship() -> Ship {
    Ship {
        id: 7,
        heading: 0.0,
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

fn field(x: f64, y: f64, radius: f64, [asteroid, ion, nebula]: [bool; 3]) -> Field {
    Field { x, y, radius, asteroid, ion, nebula }
}

const ASTEROID: [bool; 3] = [true, false, false];
const ION: [bool; 3] = [false, true, false];

fn still(id: u64, [x, y]: [f64; 2], extent: Extent, layer: u32, structure: bool) -> Still {
    Still { id, x, y, facing: [1.0, 0.0], extent, layer, structure }
}

/// A moving ship's course, `[time, x, y]` point by point, its bounds its points widened by its reach, as
/// `pathfind.js`'s snapshot sends them.
fn track(id: u64, reach: f64, layer: u32, points: &[[f64; 3]], heading: [f64; 2]) -> Track {
    let points: Vec<TrackPoint> = points.iter().map(|&[time, x, y]| TrackPoint { time, x, y }).collect();
    let low = |pick: fn(&TrackPoint) -> f64| points.iter().map(pick).fold(f64::INFINITY, f64::min) - reach;
    let high = |pick: fn(&TrackPoint) -> f64| points.iter().map(pick).fold(f64::NEG_INFINITY, f64::max) + reach;
    let (low, high) = ([low(|point| point.x), low(|point| point.y)], [high(|point| point.x), high(|point| point.y)]);
    Track { id, extent: round(reach), layer, points, low, high, heading }
}

/// A core with a ring every 50 units round a taken goal, looking 135 seconds ahead, on a map 10,000 square about the
/// origin.
fn core(scene: Scene) -> PathCore {
    core_with_bonus(scene, 0.0)
}

fn core_with_bonus(scene: Scene, static_bonus: f64) -> PathCore {
    let mut core = PathCore::new(Constants { horizon: 135.0, static_bonus, ..Constants::default() }, 50.0);
    core.set_scene(Scene { min: [-5000.0; 2], max: [5000.0; 2], ..scene });
    core
}

fn leg(from: [f64; 2], to: [f64; 2], start: f64, end: f64) -> Leg {
    Leg { from, to, start, end }
}

fn at(place: [f64; 2]) -> Leg {
    leg(place, place, 0.0, 0.0)
}

fn assert_bits(port: f64, reference: f64) {
    assert_eq!(format!("{port:?}"), format!("{reference:?}"));
}

#[test]
fn a_moving_ship_is_along_the_stretch_it_is_on_and_faces_along_it() {
    let course = track(1, 10.0, 1, &[[10.0, 0.0, 0.0], [20.0, 1000.0, 0.0], [30.0, 1000.0, 500.0]], [0.0, -1.0]);
    let places = [
        (5.0, [0.0, 0.0, 1.0, 0.0]),
        (10.0, [0.0, 0.0, 1.0, 0.0]),
        (15.0, [500.0, 0.0, 1.0, 0.0]),
        (20.0, [1000.0, 0.0, 1.0, 0.0]),
        (25.0, [1000.0, 250.0, 0.0, 1.0]),
        (30.0, [1000.0, 500.0, 0.0, 1.0]),
        (40.0, [1000.0, 500.0, 0.0, 1.0]),
    ];
    for (time, [x, y, facing_x, facing_y]) in places {
        let place = course.place_at(time);
        assert_eq!([place.x, place.y, place.facing[0], place.facing[1]], [x, y, facing_x, facing_y], "at {time}");
    }
}

#[test]
fn a_course_of_two_points_is_one_stretch() {
    let course = track(2, 10.0, 1, &[[0.0, 0.0, 0.0], [10.0, 300.0, 400.0]], [1.0, 0.0]);
    for (time, [x, y]) in [(-5.0, [0.0, 0.0]), (5.0, [150.0, 200.0]), (10.0, [300.0, 400.0]), (20.0, [300.0, 400.0])] {
        let place = course.place_at(time);
        assert_eq!([place.x, place.y, place.facing[0], place.facing[1]], [x, y, 0.6, 0.8], "at {time}");
    }
}

/// At a point's own time, a ship is along the stretch that ends there, which rounding can leave short of the point.
#[test]
fn a_ship_at_a_point_s_time_is_worked_out_along_the_stretch_before_it() {
    let two = track(6, 10.0, 1, &[[0.0, -0.1, 0.0], [10.0, 0.3, 0.0]], [1.0, 0.0]);
    let three = track(7, 10.0, 1, &[[0.0, -0.1, 0.0], [10.0, 0.3, 0.0], [20.0, 0.3, 100.0]], [1.0, 0.0]);
    for course in [two, three] {
        let place = course.place_at(10.0);
        assert_eq!([place.x, place.y, place.facing[0], place.facing[1]], [0.30000000000000004, 0.0, 1.0, 0.0]);
    }
}

#[test]
fn a_ship_on_a_stretch_no_longer_than_1_faces_the_way_it_heads() {
    let course = track(3, 10.0, 1, &[[0.0, 0.0, 0.0], [10.0, 0.5, 0.5]], [0.0, 1.0]);
    for (time, [x, y]) in [(5.0, [0.25, 0.25]), (20.0, [0.5, 0.5])] {
        let place = course.place_at(time);
        assert_eq!([place.x, place.y, place.facing[0], place.facing[1]], [x, y, 0.0, 1.0], "at {time}");
    }
}

#[test]
fn a_course_of_one_point_stays_there_and_one_of_none_is_nowhere() {
    let one = track(4, 10.0, 1, &[[3.0, 70.0, 80.0]], [0.0, 1.0]);
    for time in [0.0, 9.0] {
        let place = one.place_at(time);
        assert_eq!([place.x, place.y, place.facing[0], place.facing[1]], [70.0, 80.0, 0.0, 1.0]);
    }
    let none = Track { heading: [0.0, 1.0], ..Track::default() }.place_at(1.0);
    assert!(none.x.is_nan() && none.y.is_nan());
    assert_eq!(none.facing, [0.0, 1.0]);
}

/// Four fields round the origin: asteroids to the north, ions to the east, a nebula to the west, and asteroids with
/// ions to the south.
fn four_fields() -> PathCore {
    let both = [true, true, false];
    let fields = vec![
        field(0.0, 3000.0, 500.0, ASTEROID),
        field(3000.0, 0.0, 500.0, ION),
        field(-3000.0, 0.0, 500.0, [false, false, true]),
        field(0.0, -3000.0, 500.0, both),
    ];
    core(Scene { fields, ..Scene::default() })
}

#[test]
fn asteroids_harm_ships_they_damage_and_ions_ships_with_shields() {
    let core = four_fields();
    let hazards = |asteroid_damage, shielded| core.hazards_for(&Ship { asteroid_damage, shielded, ..ship() });
    assert_eq!(hazards(true, true), [0, 1, 3]);
    assert_eq!(hazards(true, false), [0, 3]);
    assert_eq!(hazards(false, true), [1, 3]);
    assert_eq!(hazards(false, false), [] as [usize; 0]);
}

#[test]
fn a_ship_steers_round_no_field_of_a_kind_it_or_its_goal_is_already_in() {
    let core = four_fields();
    let avoided = |y: f64, goal: [f64; 2]| core.fields_avoided_on(&Ship { y, ..ship() }, goal);
    assert_eq!(avoided(0.0, [100.0, 100.0]), [0, 1, 3]);
    assert_eq!(avoided(2600.0, [100.0, 100.0]), [1], "starting in asteroids");
    assert_eq!(avoided(0.0, [3000.0, 0.0]), [0], "going into ions");
    assert_eq!(avoided(0.0, [0.0, -3000.0]), [] as [usize; 0], "going into both");
    assert_eq!(avoided(0.0, [-3000.0, 0.0]), [0, 1, 3], "a nebula is no hazard");
}

#[test]
fn a_ship_is_in_a_field_once_its_reach_is() {
    let core = four_fields();
    let avoided = |y: f64| core.fields_avoided_on(&Ship { y, ..ship() }, [100.0, 100.0]);
    assert_eq!(avoided(2479.0), [0, 1, 3]);
    assert_eq!(avoided(2480.0), [0, 1, 3]);
    assert_eq!(avoided(2481.0), [1]);
}

/// Found in the reference: a nebula counts as a kind, so a ship in an asteroid nebula no longer steers round an ion
/// one.
#[test]
fn a_nebula_shared_with_a_field_the_ship_is_in_drops_a_hazard_too() {
    let fields = vec![
        field(0.0, 3000.0, 500.0, [true, false, true]),
        field(3000.0, 0.0, 500.0, [false, true, true]),
        field(0.0, -3000.0, 500.0, ION),
    ];
    let core = core(Scene { fields, ..Scene::default() });
    assert_eq!(core.fields_avoided_on(&Ship { y: 2600.0, ..ship() }, [100.0, 100.0]), [2]);
}

/// A ship of reach 100 standing at (1000, 0) in layer 1.
fn one_standing() -> Vec<Still> {
    vec![still(1, [1000.0, 0.0], round(100.0), 1, false)]
}

#[test]
fn a_free_goal_is_kept_and_a_taken_one_moves_to_the_nearest_ring_from_the_side_the_ship_comes() {
    let core = core(Scene { still: one_standing(), ..Scene::default() });
    assert_eq!(core.slot(&ship(), [1500.0, 0.0]), None);
    let [x, y] = core.slot(&ship(), [1000.0, 0.0]).unwrap();
    assert_eq!(x, 850.0);
    assert_bits(y, 1.8369701987210297e-14);
    assert_eq!(core.slot(&Ship { x: 1000.0, y: 1000.0, ..ship() }, [1000.0, 0.0]), Some([1000.0, 150.0]));
    assert_eq!(core.slot(&Ship { layer: 2, ..ship() }, [1000.0, 0.0]), None, "a ship in another layer");
}

#[test]
fn a_ring_place_off_the_map_is_passed_over() {
    let mut core = core(Scene { still: one_standing(), ..Scene::default() });
    core.set_scene(Scene { max: [1000.0, 5000.0], ..core.scene().clone() });
    assert_eq!(core.slot(&Ship { x: 2000.0, ..ship() }, [1000.0, 0.0]), Some([1000.0, 150.0]));
}

#[test]
fn a_ring_place_in_an_avoided_field_is_passed_over() {
    let fields = vec![field(800.0, 0.0, 40.0, ASTEROID)];
    let core = core(Scene { still: one_standing(), fields, ..Scene::default() });
    let [x, y] = core.slot(&ship(), [1000.0, 0.0]).unwrap();
    assert_bits(x, 893.9339828220178);
    assert_bits(y, -106.06601717798212);
    let [x, y] = core.slot(&Ship { asteroid_damage: false, ..ship() }, [1000.0, 0.0]).unwrap();
    assert_eq!(x, 850.0);
    assert_bits(y, 1.8369701987210297e-14);
}

#[test]
fn a_goal_in_a_field_is_kept_as_the_field_is_then_not_avoided() {
    let fields = vec![field(0.0, 0.0, 300.0, ASTEROID)];
    let core = core(Scene { fields, ..Scene::default() });
    assert_eq!(core.slot(&Ship { x: -1000.0, ..ship() }, [0.0, 0.0]), None);
    assert_eq!(core.slot(&Ship { x: 100.0, ..ship() }, [0.0, 0.0]), None);
}

#[test]
fn the_static_bonus_widens_a_ship_beside_it_against_still_ones() {
    let core = core_with_bonus(Scene { still: one_standing(), ..Scene::default() }, 100.0);
    let [x, y] = core.slot(&Ship { x: 1000.0, y: 1000.0, ..ship() }, [1000.0, 0.0]).unwrap();
    assert_eq!(x, 850.0);
    assert_bits(y, 1.8369701987210297e-14);
}

#[test]
fn the_rings_reach_forty_steps_out_and_no_further() {
    let standing = |reach| vec![still(1, [0.0, 0.0], round(reach), 1, true)];
    let core_of = |reach| core(Scene { still: standing(reach), ..Scene::default() });
    let from_west = Ship { x: -4000.0, ..ship() };
    let [x, y] = core_of(1965.0).slot(&from_west, [0.0, 0.0]).unwrap();
    assert_eq!(x, -2000.0);
    assert_bits(y, 2.4492935982947065e-13);
    assert_eq!(core_of(1981.0).slot(&from_west, [0.0, 0.0]), None);
    assert_eq!(core_of(3000.0).slot(&from_west, [0.0, 0.0]), None);
}

/// A ship of reach 100 in layer 2 at (1000, 0); a structure in layer 2 at (1000, 1000), 300 long along y and 50
/// wide; a ship of reach 100 in layers 1 and 2 at (1000, -1000); asteroids at (2000, 0); and two ships moving north
/// at 100 a second, through (500, 0) in layer 1 and (-500, 0) in layer 2, both there at 20 seconds.
fn crossing() -> Scene {
    let structure = Still {
        facing: [0.0, 1.0],
        ..still(2, [1000.0, 1000.0], Extent { long: 300.0, wide: 50.0, radius: 300.0 }, 2, true)
    };
    Scene {
        still: vec![
            still(1, [1000.0, 0.0], round(100.0), 2, false),
            structure,
            still(3, [1000.0, -1000.0], round(100.0), 3, false),
        ],
        fields: vec![field(2000.0, 0.0, 200.0, ASTEROID)],
        tracks: vec![
            track(10, 50.0, 1, &[[0.0, 500.0, -2000.0], [40.0, 500.0, 2000.0]], [0.0, 1.0]),
            track(11, 50.0, 2, &[[0.0, -500.0, -2000.0], [40.0, -500.0, 2000.0]], [0.0, 1.0]),
        ],
        ..Scene::default()
    }
}

fn plain(core: &PathCore, ship: &Ship, leg: &Leg, still_only: bool) -> u8 {
    core.sweep(ship, leg, still_only, Scope::Plain(None))
}

#[test]
fn a_ship_runs_into_still_ships_in_every_layer_it_is_in_and_into_any_structure() {
    let core = core(crossing());
    let in_layer = |layer| Ship { layer, ..ship() };
    let past = leg([0.0, 0.0], [1500.0, 0.0], 0.0, 0.0);
    assert_eq!(plain(&core, &in_layer(1), &past, true), 0);
    assert_eq!(plain(&core, &in_layer(2), &past, true), STILL);
    assert_eq!(plain(&core, &in_layer(3), &past, true), 0, "a ship in layers 1 and 2 against one in 2 alone");
    let past_both = leg([0.0, -1000.0], [1500.0, -1000.0], 0.0, 0.0);
    let hits = [1, 2, 3, 4, 5].map(|layer| plain(&core, &in_layer(layer), &past_both, true));
    assert_eq!(hits, [STILL, STILL, STILL, 0, 0]);
    assert_eq!(plain(&core, &in_layer(1), &leg([0.0, 1000.0], [1500.0, 1000.0], 0.0, 0.0), true), STILL);
    assert_eq!(plain(&core, &Ship { id: 1, ..in_layer(2) }, &past, true), 0, "itself");
}

#[test]
fn a_still_ship_reaches_its_length_ahead_and_its_width_beside() {
    let core = core(crossing());
    let ahead = [1319.0, 1320.0, 1321.0].map(|y| plain(&core, &ship(), &at([1000.0, y]), true));
    assert_eq!(ahead, [STILL, STILL, 0]);
    let beside = [1069.0, 1070.0, 1071.0].map(|x| plain(&core, &ship(), &at([x, 1000.0]), true));
    assert_eq!(beside, [STILL, STILL, 0]);
}

#[test]
fn a_ship_runs_into_the_fields_that_harm_it_or_those_it_was_told_to_avoid() {
    let core = core(crossing());
    let into = leg([1500.0, 0.0], [2500.0, 0.0], 0.0, 0.0);
    assert_eq!(plain(&core, &ship(), &into, true), FIELD);
    assert_eq!(plain(&core, &Ship { asteroid_damage: false, ..ship() }, &into, true), 0);
    let avoided = |goal| core.sweep(&ship(), &into, true, Scope::Plain(Some(&core.fields_avoided_on(&ship(), goal))));
    assert_eq!(avoided([0.0, 0.0]), FIELD);
    assert_eq!(avoided([2000.0, 0.0]), 0, "bound for the field");
    let reaching =
        [1779.0, 1780.0, 1781.0].map(|x| plain(&core, &ship(), &leg([1500.0, 0.0], [x, 0.0], 0.0, 0.0), true));
    assert_eq!(reaching, [0, FIELD, FIELD]);
}

#[test]
fn a_ship_runs_into_a_moving_one_where_both_are_there_at_once() {
    let core = core(crossing());
    let crossing = |from: f64, start: f64| leg([from, 0.0], [from + 1000.0, 0.0], start, start + 20.0);
    assert_eq!(plain(&core, &ship(), &crossing(0.0, 10.0), false), MOVING);
    assert_eq!(plain(&core, &ship(), &crossing(0.0, 30.0), false), 0, "too late");
    assert_eq!(plain(&core, &ship(), &crossing(0.0, 10.0), true), 0, "still ships only");
    assert_eq!(plain(&core, &Ship { id: 10, ..ship() }, &crossing(0.0, 10.0), false), 0, "itself");
    assert_eq!(plain(&core, &ship(), &crossing(-1000.0, 10.0), false), 0, "in another layer");
    assert_eq!(plain(&core, &Ship { layer: 2, ..ship() }, &crossing(-1000.0, 10.0), false), MOVING);
}

#[test]
fn a_step_is_timed_from_the_scene_s_time() {
    let core = core(Scene { time: 5.0, ..crossing() });
    let crossing = |start: f64| leg([0.0, 0.0], [1000.0, 0.0], start, start + 20.0);
    assert_eq!(plain(&core, &ship(), &crossing(10.0), false), 0);
    assert_eq!(plain(&core, &ship(), &crossing(5.0), false), MOVING);
}

/// Ships of reach 100 in layer 1 at (1000, 0) and (200, 0); one at (0, 400) 100 long and wide but of a reach not a
/// number; asteroids at (2000, 0); and a ship in layer 1 moving north through (500, 0) at 20 seconds.
fn gathering() -> Scene {
    let unreached = Extent { long: 100.0, wide: 100.0, radius: f64::NAN };
    Scene {
        still: vec![
            still(1, [1000.0, 0.0], round(100.0), 1, false),
            still(2, [200.0, 0.0], round(100.0), 1, false),
            still(3, [0.0, 400.0], unreached, 1, false),
        ],
        fields: vec![field(2000.0, 0.0, 200.0, ASTEROID)],
        tracks: vec![track(10, 50.0, 1, &[[0.0, 500.0, -2000.0], [40.0, 500.0, 2000.0]], [0.0, 1.0])],
        ..Scene::default()
    }
}

/// Through all of the gathered scene; past (200, 0) alone; past (1000, 0) alone; into the asteroids; across the
/// moving ship's way as it passes, after it has, and with still ships only; and past (0, 400).
fn gathered_legs() -> [(Leg, bool); 8] {
    let across = |start: f64| leg([0.0, -500.0], [1000.0, -500.0], start, start + 20.0);
    [
        (leg([0.0, 0.0], [3000.0, 0.0], 0.0, 0.0), true),
        (leg([300.0, -150.0], [300.0, 150.0], 0.0, 0.0), true),
        (leg([1000.0, -300.0], [1000.0, 300.0], 0.0, 0.0), true),
        (leg([1500.0, 0.0], [2500.0, 0.0], 0.0, 0.0), true),
        (across(5.0), false),
        (across(30.0), false),
        (across(5.0), true),
        (leg([-200.0, 400.0], [200.0, 400.0], 0.0, 0.0), true),
    ]
}

/// What `searcher`'s gathering toward `goal` makes of each leg, swept by `sweeper`.
fn gathered(searcher: &Ship, sweeper: &Ship, goal: [f64; 2], loose: f64) -> [u8; 8] {
    let core = core(gathering());
    let gathered = core.gather(searcher, goal, loose, &core.fields_avoided_on(searcher, goal));
    gathered_legs().map(|(leg, still_only)| core.sweep(sweeper, &leg, still_only, Scope::Gathered(&gathered)))
}

#[test]
fn a_gathered_sweep_stops_at_the_first_still_ship_and_sees_moving_ones_by_their_samples() {
    let both = STILL | FIELD;
    assert_eq!(gathered(&ship(), &ship(), [3000.0, 0.0], 0.0), [STILL, STILL, STILL, FIELD, MOVING, 0, 0, STILL]);
    assert_eq!(
        gathered(&ship(), &Ship { id: 8, ..ship() }, [3000.0, 0.0], 0.0),
        [both, STILL, STILL, FIELD, MOVING, 0, 0, 0]
    );
}

#[test]
fn a_search_leaves_out_still_ships_its_start_or_goal_is_in_and_its_own_course() {
    let start_free = gathered(&ship(), &ship(), [3000.0, 0.0], 1000.0);
    assert_eq!(start_free, [FIELD, 0, 0, FIELD, MOVING, 0, 0, 0], "the start widened by 1000");
    assert_eq!(gathered(&ship(), &ship(), [1000.0, 50.0], 0.0), [STILL, STILL, 0, FIELD, MOVING, 0, 0, STILL]);
    assert_eq!(gathered(&ship(), &ship(), [2000.0, 0.0], 0.0), [STILL, STILL, STILL, 0, MOVING, 0, 0, STILL]);
    let own = Ship { id: 10, ..ship() };
    assert_eq!(gathered(&own, &own, [3000.0, 0.0], 0.0), [STILL, STILL, STILL, FIELD, 0, 0, 0, STILL]);
}

/// A ship 100 long and 10 wide.
fn long(heading: f64) -> Ship {
    Ship { heading, extent: Extent { long: 100.0, wide: 10.0, radius: 100.0 }, ..ship() }
}

#[test]
fn a_ship_reaches_its_length_along_its_heading_and_its_width_beside() {
    let core = core(Scene { fields: vec![field(2000.0, 0.0, 200.0, ASTEROID)], ..Scene::default() });
    let hits = [0.0, FRAC_PI_2].map(|heading| plain(&core, &long(heading), &at([1720.0, 0.0]), true));
    assert_eq!(hits, [FIELD, 0]);
}

#[test]
fn the_static_bonus_widens_what_a_step_looks_through() {
    let standing = vec![still(1, [1034.0, 0.0], round(10.0), 1, false)];
    let core = core_with_bonus(Scene { still: standing, ..Scene::default() }, 100.0);
    let hits = [FRAC_PI_2, 0.0].map(|heading| plain(&core, &Ship { heading, ..ship() }, &at([910.0, 0.0]), true));
    assert_eq!(hits, [STILL, 0]);
}

#[test]
fn a_gathered_still_ship_is_met_by_its_facing_and_the_static_bonus() {
    let tall = Still {
        facing: [0.0, 1.0],
        ..still(1, [1000.0, 0.0], Extent { long: 300.0, wide: 20.0, radius: 300.0 }, 1, false)
    };
    let core = core_with_bonus(Scene { still: vec![tall], ..Scene::default() }, 100.0);
    let point = |heading: f64, place: [f64; 2]| {
        let ship = Ship { heading, ..ship() };
        let gathered = core.gather(&ship, [5000.0, 0.0], 0.0, &[]);
        core.sweep(&ship, &at(place), true, Scope::Gathered(&gathered))
    };
    assert_eq!(point(FRAC_PI_2, [870.0, 0.0]), STILL);
    assert_eq!(point(FRAC_PI_2, [650.0, 0.0]), 0);
    assert_eq!(point(0.0, [1000.0, 410.0]), STILL);
    assert_eq!(point(FRAC_PI_2, [1000.0, 410.0]), 0);
}

/// Two ships moving north: one at 600 a second along x = 4000, at y = 0 at 50.25 seconds; one at 20 a second along
/// x = 1500, at y = 0 at 50 seconds.
fn indexed(ship: &Ship, goal: [f64; 2], legs: &[Leg]) -> Vec<u8> {
    let tracks = vec![
        track(10, 50.0, 1, &[[0.25, 4000.0, -30000.0], [100.25, 4000.0, 30000.0]], [0.0, 1.0]),
        track(11, 50.0, 1, &[[0.0, 1500.0, -1000.0], [100.0, 1500.0, 1000.0]], [0.0, 1.0]),
    ];
    let core = core(Scene { tracks, ..Scene::default() });
    let gathered = core.gather(ship, goal, 0.0, &[]);
    legs.iter().map(|leg| core.sweep(ship, leg, false, Scope::Gathered(&gathered))).collect()
}

#[test]
fn a_gathered_moving_ship_is_met_in_the_step_s_buckets_and_cells_between_its_samples() {
    let legs = [
        leg([3800.0, 0.0], [4800.0, 0.0], 48.25, 58.25),
        leg([3800.0, 0.0], [4800.0, 0.0], 52.25, 62.25),
        leg([4060.0, -1200.0], [4060.0, 4800.0], 48.25, 58.25),
        leg([4075.0, -1200.0], [4075.0, 4800.0], 48.25, 58.25),
    ];
    assert_eq!(indexed(&ship(), [5000.0, 0.0], &legs), [MOVING, 0, MOVING, 0]);
    let wide = Ship { extent: round(100.0), ..ship() };
    let legs = [leg([380.0, 0.0], [1380.0, 0.0], 40.0, 50.0), leg([380.0, 0.0], [1340.0, 0.0], 40.0, 50.0)];
    assert_eq!(indexed(&wide, [5000.0, 0.0], &legs), [MOVING, 0]);
}

#[test]
fn a_search_looks_ahead_four_times_its_straight_run_and_30_seconds_at_least() {
    let standing = [leg([1500.0, 0.0], [1500.0, 0.0], 48.0, 52.0)];
    let still_ship = Ship { max_speed: 0.0, ..ship() };
    assert_eq!(indexed(&ship(), [1000.0, 0.0], &standing), [0], "40 seconds");
    assert_eq!(indexed(&ship(), [1500.0, 0.0], &standing), [MOVING], "60 seconds");
    assert_eq!(indexed(&still_ship, [300.0, 0.0], &standing), [0], "30 seconds, at 40 a second");
    assert_eq!(indexed(&still_ship, [600.0, 0.0], &standing), [MOVING], "60 seconds, at 40 a second");
    assert_eq!(indexed(&Ship { layer: 2, ..ship() }, [5000.0, 0.0], &standing), [0], "in another layer");
}

#[test]
fn a_taken_goal_s_rings_have_a_place_every_40_units_and_keep_within_the_map() {
    let standing = vec![still(1, [0.0, 0.0], round(455.0), 1, false)];
    let mut core = core(Scene { still: standing, ..Scene::default() });
    core.set_scene(Scene { min: [-499.0, -5000.0], ..core.scene().clone() });
    let [x, y] = core.slot(&Ship { x: -4000.0, ..ship() }, [0.0, 0.0]).unwrap();
    assert_bits(x, -442.728012826605);
    assert_bits(y, -232.36158602188422);
    core.set_scene(Scene { min: [-5000.0; 2], max: [5000.0, 499.0], ..core.scene().clone() });
    let [x, y] = core.slot(&Ship { y: 4000.0, ..ship() }, [0.0, 0.0]).unwrap();
    assert_bits(x, -232.36158602188425);
    assert_bits(y, 442.728012826605);
}

#[test]
fn a_still_ship_over_more_cells_than_are_filed_is_still_met() {
    let huge = vec![still(1, [0.0, 30000.0], round(20000.0), 1, true)];
    let core = core(Scene { still: huge, ..Scene::default() });
    assert_eq!([9979.0, 9981.0].map(|y| plain(&core, &ship(), &at([0.0, y]), true)), [0, STILL]);
}

#[test]
fn a_search_gathers_only_the_still_ships_it_sees() {
    let still =
        vec![still(1, [1000.0, 0.0], round(100.0), 2, false), still(2, [1000.0, 1000.0], round(100.0), 2, true)];
    let core = core(Scene { still, ..Scene::default() });
    let gathered = core.gather(&ship(), [5000.0, 0.0], 0.0, &[]);
    let hits = [[1000.0, 0.0], [1000.0, 1000.0]]
        .map(|place| core.sweep(&ship(), &at(place), true, Scope::Gathered(&gathered)));
    assert_eq!(hits, [0, STILL]);
}
