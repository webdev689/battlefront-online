//! Fighters flying steps as the reference's `fighterflight.js` flies them; every number to the bit, worked out by
//! the reference itself with libm's sine, cosine and arc tangent.

use crate::{Airspace, Course, Flight, Obstacle, ProbeGrid, fly_toward, move_fighter, wrap_angle};
use models::{Collision, Node};

const NAN: f64 = f64::NAN;

/// A fighter at (0, 0, 100) flying level along x at 100, that turns a radian a second, climbs one, rolls two and
/// banks half a radian into a turn, with a thrust of 60.
fn fighter() -> Flight {
    Flight {
        id: 1,
        x: 0.0,
        y: 0.0,
        z: 100.0,
        heading: 0.0,
        pitch: 0.0,
        roll: 0.0,
        speed: 100.0,
        turn_rate: 1.0,
        acceleration: NAN,
        thrust: 60.0,
        lift: 1.0,
        roll_rate: 2.0,
        bank: 0.5,
        looping: NAN,
        avoiding: NAN,
        flipped: false,
        spin: 0.0,
        yaw_rate: 0.0,
    }
}

/// On to (2000, 0, 100) at 150, and 80 with an obstacle ahead.
fn course() -> Course {
    Course {
        goal: [2000.0, 0.0, 100.0],
        goal_height: 30.0,
        want: 150.0,
        want_if_hit: 80.0,
        turn_factor: 1.0,
        loop_allowed: true,
        leader: false,
    }
}

/// An obstacle 150 ahead and 20 aside, its look box 100 on a side, its box on the map 400 out each way.
fn ship() -> Obstacle<'static> {
    Obstacle {
        id: 50,
        x: 150.0,
        y: 20.0,
        z: 100.0,
        heading: 0.0,
        pitch: 0.0,
        roll: 0.0,
        scale: 1.0,
        cull: Some([150.0, 20.0, 100.0, 400.0, 400.0, 400.0]),
        look_box: Some([-50.0, -50.0, -50.0, 50.0, 50.0, 50.0]),
        mesh: None,
    }
}

/// Where a fighter is and how it is turned, its speed, its loop, how long it goes on steering clear, whether it
/// has flipped (1) and its yaw rate. Debug prints a float as the shortest text that reads back to it, so the same
/// text is the same number to the bit.
fn state(flight: &Flight) -> String {
    let flipped = if flight.flipped { 1.0 } else { 0.0 };
    let Flight { x, y, z, heading, pitch, roll, speed, looping, avoiding, yaw_rate, .. } = *flight;
    format!("{:?}", [x, y, z, heading, pitch, roll, speed, looping, avoiding, flipped, yaw_rate])
}

fn assert_state(flight: &Flight, expected: [f64; 11]) {
    assert_eq!(state(flight), format!("{expected:?}"));
}

/// Flies `steps` steps toward `goal` at `want`, looking for nothing, in a map 10,000 across.
fn fly(flight: &mut Flight, goal: [f64; 3], want: f64, loop_allowed: bool, steps: usize) {
    let grid = ProbeGrid::new();
    let airspace = Airspace { min: [-5000.0; 2], max: [5000.0; 2], step: 1.0 / 30.0, obstacles: &[], grid: &grid };
    for _ in 0..steps {
        fly_toward(&airspace, flight, goal, want, 1.0, loop_allowed);
    }
}

/// Moves a fighter a step on its course among `obstacles`, each filed in the cell (0, 0) in order.
fn move_among(flight: &mut Flight, course: &Course, obstacles: &[Obstacle]) {
    let mut grid = ProbeGrid::new();
    (0..obstacles.len()).for_each(|index| grid.file(0.0, 0.0, index));
    let airspace = Airspace { min: [-5000.0; 2], max: [5000.0; 2], step: 1.0 / 30.0, obstacles, grid: &grid };
    move_fighter(&airspace, flight, course);
}

#[test]
fn an_angle_is_brought_within_a_half_turn_either_way() {
    let wrapped =
        [4.0, -4.0, 7.0, -7.0, std::f64::consts::PI, -std::f64::consts::PI, 3.0 * std::f64::consts::PI, 20.0, NAN]
            .map(wrap_angle);
    let expected = [
        -2.2831853071795862,
        2.2831853071795862,
        0.7168146928204138,
        -0.7168146928204138,
        std::f64::consts::PI,
        -std::f64::consts::PI,
        std::f64::consts::PI,
        1.1504440784612413,
        NAN,
    ];
    assert_eq!(format!("{wrapped:?}"), format!("{expected:?}"));
}

#[test]
fn a_fighter_banked_the_wrong_way_rolls_over_before_it_turns_and_speeds_up_by_its_thrust() {
    let mut flight = Flight { roll: -0.5, ..fighter() };
    fly(&mut flight, [0.0, 1000.0, 100.0], 200.0, true, 1);
    assert_state(&flight, [3.4, 0.0, 100.0, 0.0, 0.0, -0.43333333333333335, 102.0, NAN, NAN, 0.0, 0.0]);
    fly(&mut flight, [0.0, 1000.0, 100.0], 200.0, true, 5);
    assert_state(&flight, [21.400000000000002, 0.0, 100.0, 0.0, 0.0, -0.10000000000000007, 112.0, NAN, NAN, 0.0, 0.0]);
    fly(&mut flight, [0.0, 1000.0, 100.0], 200.0, true, 6);
    let turned = [45.07576193801603, 2.016547795651632, 100.0, 0.16666666666666666, 0.0, 0.2999999999999999, 124.0];
    assert_state(
        &flight,
        [turned[0], turned[1], turned[2], turned[3], turned[4], turned[5], turned[6], NAN, NAN, 0.0, 0.0],
    );
}

#[test]
fn a_fighter_whose_goal_is_behind_loops_over_and_flips_or_turns_where_it_may_not_loop() {
    let mut flight = fighter();
    fly(&mut flight, [-1000.0, 0.0, 300.0], 100.0, true, 1);
    let up = [3.331481652942895, 0.0, 100.11109053612252, 0.0, 0.03333333333333333, 0.0, 100.0, 1.0, NAN, 0.0, 0.0];
    assert_state(&flight, up);
    fly(&mut flight, [-1000.0, 0.0, 300.0], 100.0, true, 46);
    let top = [98.3301040254475, 0.0, 201.24446642337398, 0.0, 1.5666666666666682, 0.0, 100.0, 1.0, NAN, 0.0, 0.0];
    assert_state(&flight, top);
    // Over the top it is turned round and rolled over, and the loop is done.
    fly(&mut flight, [-1000.0, 0.0, 300.0], 100.0, true, 1);
    let place = [98.01102553206624, 3.9075845559611813e-17, 204.5624929492132];
    let over = std::f64::consts::PI;
    assert_state(&flight, [place[0], place[1], place[2], over, 1.4749259869231246, over, 100.0, NAN, NAN, 1.0, 0.0]);
    fly(&mut flight, [-1000.0, 0.0, 300.0], 100.0, true, 2);
    let place = [97.04213624013924, 1.577305625682668e-16, 211.15744203533188];
    let turn = [over, 1.4082593202564577, 3.0082593202564594];
    assert_state(&flight, [place[0], place[1], place[2], turn[0], turn[1], turn[2], 100.0, NAN, NAN, 1.0, 0.0]);

    let mut flight = fighter();
    fly(&mut flight, [-1000.0, 0.0, 300.0], 100.0, false, 1);
    let place = [3.3296310011685377, 0.11102882487232166, 100.11109053612252];
    let turn = [0.03333333333333333, 0.03333333333333333, 0.06666666666666667];
    assert_state(&flight, [place[0], place[1], place[2], turn[0], turn[1], turn[2], 100.0, NAN, NAN, 0.0, 0.0]);
}

#[test]
fn a_weighted_turn_builds_over_its_spin_time() {
    let mut flight = Flight { spin: 1.0, ..fighter() };
    fly(&mut flight, [0.0, 1000.0, 100.0], 100.0, true, 1);
    let place = [3.333331275720376, 0.0037037029416248, 100.0];
    let turn = [0.0011111111111111111, 0.0, 0.016666666666666666];
    assert_state(&flight, [place[0], place[1], place[2], turn[0], turn[1], turn[2], 100.0, NAN, NAN, 0.0, 1.0 / 30.0]);
    fly(&mut flight, [0.0, 1000.0, 100.0], 100.0, true, 4);
    let place = [16.665903305306287, 0.12962610962775686, 100.0];
    let turn = [0.016666666666666663, 0.0, 0.08333333333333333];
    let rate = 0.16666666666666666;
    assert_state(&flight, [place[0], place[1], place[2], turn[0], turn[1], turn[2], 100.0, NAN, NAN, 0.0, rate]);
}

#[test]
fn a_fighter_without_lift_eases_to_its_goals_height_and_stays_within_the_map() {
    let mut flight = Flight { lift: 0.0, x: 4998.0, ..fighter() };
    fly(&mut flight, [9000.0, 0.0, 160.0], 100.0, true, 1);
    assert_state(&flight, [5000.0, 0.0, 101.6, 0.0, 0.0, 0.0, 100.0, NAN, NAN, 0.0, 0.0]);
}

/// The step a fighter takes on seeing the ship: it turns away from it, over the top, at the speed it wants if hit.
const STEERED_AWAY: [f64; 11] =
    [3.2648520198840374, 0.0, 99.89113127459994, 0.0, -0.03333333333333333, 0.0, 98.0, -1.0, 0.5, 0.0, 0.0];
/// The step it takes seeing nothing: on to its goal.
const FLEW_ON: [f64; 11] = [3.4, 0.0, 100.0, 0.0, 0.0, 0.0, 102.0, NAN, NAN, 0.0, 0.0];

#[test]
fn a_fighter_that_sees_an_obstacle_steers_clear_for_half_a_second_then_flies_on() {
    let mut flight = fighter();
    move_among(&mut flight, &course(), &[ship()]);
    assert_state(&flight, STEERED_AWAY);
    move_among(&mut flight, &course(), &[]);
    let on = [6.597987830786054, 0.0, 99.85484384986812, 0.0, -0.010886442452053755, 0.0, 100.0];
    assert_state(&flight, [on[0], on[1], on[2], on[3], on[4], on[5], on[6], NAN, 0.4666666666666667, 0.0, 0.0]);
    (0..14).for_each(|_| move_among(&mut flight, &course(), &[]));
    let on = [60.264630350143584, 0.0, 99.83670026035365, 0.0, -1.7781434102914773e-9, 0.0, 128.0];
    assert_state(&flight, [on[0], on[1], on[2], on[3], on[4], on[5], on[6], NAN, 9.71445146547012e-17, 0.0, 0.0]);
    move_among(&mut flight, &course(), &[]);
    let on = [64.59796368347692, 0.0, 99.83670025782473, 0.0, -5.835957495037291e-10, 0.0, 130.0];
    assert_state(&flight, [on[0], on[1], on[2], on[3], on[4], on[5], on[6], NAN, -0.033333333333333236, 0.0, 0.0]);
}

#[test]
fn a_fighter_passes_its_own_obstacle_one_off_its_box_one_behind_one_it_is_inside_and_one_in_another_cell() {
    let unseen = [
        vec![Obstacle { id: 1, ..ship() }],
        vec![Obstacle { cull: Some([150.0, 20.0, 200.0, 400.0, 400.0, 1.0]), ..ship() }],
        vec![Obstacle { id: 60, x: 0.0, y: 0.0, ..ship() }, ship()],
    ];
    for obstacles in unseen {
        let mut flight = fighter();
        move_among(&mut flight, &course(), &obstacles);
        assert_state(&flight, FLEW_ON);
    }
    let mut grid = ProbeGrid::new();
    grid.file(1.0, 0.0, 0);
    let obstacles = [ship()];
    let airspace =
        Airspace { min: [-5000.0; 2], max: [5000.0; 2], step: 1.0 / 30.0, obstacles: &obstacles, grid: &grid };
    let mut flight = fighter();
    move_fighter(&airspace, &mut flight, &course());
    assert_state(&flight, FLEW_ON);
}

#[test]
fn a_leader_looks_twice_as_far_ahead() {
    let farther = Obstacle { x: 350.0, cull: Some([350.0, 20.0, 100.0, 400.0, 400.0, 400.0]), ..ship() };
    let mut flight = fighter();
    move_among(&mut flight, &course(), &[farther]);
    assert_state(&flight, FLEW_ON);
    let mut flight = fighter();
    move_among(&mut flight, &Course { leader: true, ..course() }, &[farther]);
    assert_state(&flight, STEERED_AWAY);
}

#[test]
fn an_obstacle_without_a_look_box_is_seen_by_its_collision_mesh() {
    // One triangle across the way, in the model's plane y = 0: the map's x is the model's -y.
    let mesh = Collision {
        triangles: vec![-50.0, 0.0, -50.0, 50.0, 0.0, -50.0, 0.0, 0.0, 60.0],
        order: vec![0],
        nodes: vec![Node { bounds: [-50.0, 0.0, -50.0, 50.0, 0.0, 60.0], halves: None, first: 0, count: 1 }],
    };
    let hull = Obstacle { look_box: None, mesh: Some(&mesh), ..ship() };
    let mut flight = fighter();
    move_among(&mut flight, &course(), &[hull]);
    assert_state(&flight, STEERED_AWAY);
    let mut flight = fighter();
    move_among(&mut flight, &course(), &[Obstacle { z: 200.0, ..hull }]);
    assert_state(&flight, FLEW_ON);
    let mut flight = fighter();
    move_among(&mut flight, &course(), &[Obstacle { mesh: None, ..hull }]);
    assert_state(&flight, FLEW_ON);
}

#[test]
fn the_probe_grid_finds_what_was_filed_in_a_cell_in_order_and_nothing_in_a_cell_not_finite() {
    assert_eq!([-1.0, 1023.0, 1024.0, -0.0].map(ProbeGrid::cell), [-1.0, 0.0, 1.0, -0.0]);
    let mut grid = ProbeGrid::new();
    grid.file(-0.0, 2.0, 7);
    grid.file(0.0, 2.0, 3);
    grid.file(f64::INFINITY, 2.0, 1);
    grid.file(NAN, 2.0, 1);
    assert_eq!(grid.filed(0.0, 2.0), [7, 3]);
    assert_eq!(
        (grid.filed(f64::INFINITY, 2.0), grid.filed(NAN, 2.0), grid.filed(2.0, 0.0)),
        (&[][..], &[][..], &[][..])
    );
    grid.clear();
    assert_eq!(grid.filed(0.0, 2.0), [0_usize; 0]);
}

/// One step toward a goal: what it shows, the fighter, its goal, the speed it wants, its turn factor, whether it
/// may loop, the step's length, and where the fighter is after.
type Step = (&'static str, Flight, [f64; 3], f64, f64, bool, f64, [f64; 11]);

#[test]
fn a_step_turns_loops_climbs_and_speeds_up_as_the_reference_does() {
    let at = |bearing: f64| [libm::cos(bearing) * 1000.0, libm::sin(bearing) * 1000.0, 100.0];
    let base = fighter();
    let cases: [Step; 13] = [
        (
            "a goal off the map is taken at its edge",
            base,
            [9000.0, 30.0, 100.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [
                3.3332733349532844,
                0.01999964000971971,
                100.0,
                0.00599992800155516,
                0.0,
                0.00599992800155516,
                100.0,
                NAN,
                NAN,
                0.0,
                0.0,
            ],
        ),
        (
            "a loop ends within a quarter turn of the bearing",
            Flight { looping: 1.0, ..base },
            at(1.5),
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [
                3.331481652942895,
                0.11109053612251206,
                100.0,
                0.03333333333333333,
                0.0,
                0.06666666666666667,
                100.0,
                NAN,
                NAN,
                0.0,
                0.0,
            ],
        ),
        (
            "it loops down to a goal behind that is below its pitch",
            Flight { pitch: 0.5, ..base },
            [-1000.0, 0.0, 120.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [2.976909843994764, 0.0, 101.49970626852, 0.0, 0.4666666666666667, 0.0, 100.0, -1.0, NAN, 0.0, 0.0],
        ),
        (
            "looping, it rolls level",
            Flight { looping: 1.0, roll: -1.0, ..base },
            [-1000.0, 0.0, 300.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [
                3.331481652942895,
                0.0,
                100.11109053612252,
                0.0,
                0.03333333333333333,
                -0.9333333333333333,
                100.0,
                1.0,
                NAN,
                0.0,
                0.0,
            ],
        ),
        (
            "a weighted turn is held to what still stops on the bearing, and banks by its share of the most",
            Flight { spin: 10.0, turn_rate: 2.0, yaw_rate: 0.8, roll_rate: 30.0, ..base },
            [0.0, 1000.0, 100.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [
                3.332167886849649,
                0.08813787471374077,
                100.0,
                0.026444444444444444,
                0.0,
                0.19833333333333333,
                100.0,
                NAN,
                NAN,
                0.0,
                0.7933333333333333,
            ],
        ),
        (
            "rolled hard one way, it turns the other way round to a goal behind",
            Flight { roll: -1.0, roll_rate: 1.0, bank: 1.0, ..base },
            at(3.0),
            100.0,
            1.0,
            false,
            1.0 / 30.0,
            [
                3.331481652942895,
                -0.11109053612251206,
                100.0,
                -0.03333333333333333,
                0.0,
                -1.0,
                100.0,
                NAN,
                NAN,
                0.0,
                0.0,
            ],
        ),
        (
            "rolled the wrong way by more than 0.02, it does not turn",
            Flight { roll: -0.05, roll_rate: 0.75, ..base },
            [0.0, 1000.0, 100.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [3.3333333333333335, 0.0, 100.0, 0.0, 0.0, -0.025, 100.0, NAN, NAN, 0.0, 0.0],
        ),
        (
            "a harder turn speeds up as much harder",
            base,
            [2000.0, 0.0, 100.0],
            200.0,
            2.0,
            true,
            1.0 / 30.0,
            [3.466666666666667, 0.0, 100.0, 0.0, 0.0, 0.0, 104.0, NAN, NAN, 0.0, 0.0],
        ),
        (
            "climbing steeply to a goal near, it eases the climb",
            Flight { pitch: 0.5, lift: 0.5, turn_rate: 4.0, ..base },
            [30.0, 0.0, 154.6],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [2.9256474688275085, 0.0, 101.59740351797981, 0.0, 0.49976700744972374, 0.0, 100.0, NAN, NAN, 0.0, 0.0],
        ),
        (
            "a loop without lift goes on as it points",
            Flight { looping: 1.0, lift: 0.0, ..base },
            [-1000.0, 0.0, 300.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [3.3333333333333335, 0.0, 100.0, 0.0, 0.0, 0.0, 100.0, 1.0, NAN, 0.0, 0.0],
        ),
        (
            "without lift, a long step reaches the goal's height and goes no further",
            Flight { lift: 0.0, ..base },
            [2000.0, 0.0, 160.0],
            100.0,
            1.0,
            true,
            2.0,
            [200.0, 0.0, 160.0, 0.0, 0.0, 0.0, 100.0, NAN, NAN, 0.0, 0.0],
        ),
        (
            "with no thrust it speeds up by its acceleration",
            Flight { thrust: 0.0, acceleration: 30.0, ..base },
            [2000.0, 0.0, 100.0],
            200.0,
            1.0,
            true,
            1.0 / 30.0,
            [3.3666666666666667, 0.0, 100.0, 0.0, 0.0, 0.0, 101.0, NAN, NAN, 0.0, 0.0],
        ),
        (
            "a goal not a number turns it to not a number, as there",
            Flight { roll: 0.5, roll_rate: 0.0, ..base },
            [NAN, 0.0, 100.0],
            100.0,
            1.0,
            true,
            1.0 / 30.0,
            [NAN, NAN, 100.0, NAN, NAN, NAN, 100.0, NAN, NAN, 0.0, 0.0],
        ),
    ];
    let grid = ProbeGrid::new();
    for (what, mut flight, goal, want, turn_factor, loop_allowed, step, expected) in cases {
        let airspace = Airspace { min: [-5000.0; 2], max: [5000.0; 2], step, obstacles: &[], grid: &grid };
        fly_toward(&airspace, &mut flight, goal, want, turn_factor, loop_allowed);
        assert_eq!(state(&flight), format!("{expected:?}"), "{what}");
    }
}

#[test]
fn an_obstacle_is_seen_as_it_is_turned_pitched_rolled_and_scaled() {
    // Each the same box posed two ways: seen in the first, not in the second.
    let wall = Obstacle { look_box: Some([-200.0, -5.0, -50.0, 200.0, 5.0, 50.0]), ..ship() };
    let edge = Obstacle { look_box: Some([-15.0, -200.0, -50.0, 200.0, 50.0, 50.0]), ..ship() };
    let slab = Obstacle { look_box: Some([-200.0, -300.0, 30.0, 200.0, 300.0, 60.0]), ..ship() };
    let low = Obstacle { look_box: Some([-200.0, -300.0, -20.0, 200.0, 50.0, -10.0]), ..ship() };
    let quarter = std::f64::consts::FRAC_PI_2;
    let pairs = [
        ("a wall across the way, and along it", wall, Obstacle { heading: quarter, ..wall }),
        ("a box at half scale, and whole", Obstacle { scale: 2.0, ..edge }, edge),
        ("a slab pitched up, and down", Obstacle { pitch: 0.5, ..slab }, Obstacle { pitch: -0.5, ..slab }),
        ("a slab rolled, and rolled back", Obstacle { roll: 1.0, ..low }, Obstacle { roll: -1.0, ..low }),
    ];
    for (what, seen, unseen) in pairs {
        let mut flight = fighter();
        move_among(&mut flight, &course(), &[seen]);
        assert_eq!(state(&flight), format!("{STEERED_AWAY:?}"), "{what}");
        let mut flight = fighter();
        move_among(&mut flight, &course(), &[unseen]);
        assert_eq!(state(&flight), format!("{FLEW_ON:?}"), "{what}");
    }
}

#[test]
fn a_fighter_sees_what_it_dives_into_what_is_just_ahead_when_slow_and_a_map_box_a_step_off() {
    let mut flight = Flight { pitch: -0.6, ..fighter() };
    move_among(&mut flight, &course(), &[Obstacle { x: 0.0, y: 0.0, z: 40.0, ..ship() }]);
    let dove = [2.7560705558053527, 0.0, 98.2463791166464, 0.0, -0.5666666666666667, 0.0, 98.0];
    assert_state(&flight, [dove[0], dove[1], dove[2], dove[3], dove[4], dove[5], dove[6], NAN, 0.5, 0.0, 0.0]);

    let mut flight = Flight { speed: 2.0, ..fighter() };
    let pebble = Obstacle {
        x: 3.0,
        y: 0.0,
        look_box: Some([-1.0, -1.0, -1.0, 1.0, 1.0, 1.0]),
        cull: Some([3.0, 0.0, 100.0, 10.0, 10.0, 10.0]),
        ..ship()
    };
    move_among(&mut flight, &course(), &[pebble]);
    let slow = [0.1332592661177158, 0.0, 99.9955563785551, 0.0, -0.03333333333333333, 0.0, 4.0];
    assert_state(&flight, [slow[0], slow[1], slow[2], slow[3], slow[4], slow[5], slow[6], -1.0, 0.5, 0.0, 0.0]);

    let mut flight = fighter();
    move_among(&mut flight, &course(), &[Obstacle { cull: Some([150.0, 20.0, 104.0, 400.0, 400.0, 1.0]), ..ship() }]);
    assert_state(&flight, STEERED_AWAY);

    // One with no box on the map is passed, even at the map's origin.
    let mut flight = Flight { z: 0.0, ..fighter() };
    move_among(&mut flight, &course(), &[Obstacle { z: 0.0, cull: None, ..ship() }]);
    let passed = [3.398111286001753, 0.0, 0.11331234684496232, 0.0, 0.03333333333333333, 0.0, 102.0];
    assert_state(
        &flight,
        [passed[0], passed[1], passed[2], passed[3], passed[4], passed[5], passed[6], NAN, NAN, 0.0, 0.0],
    );
}

#[test]
fn a_course_with_no_height_flies_at_its_given_one_and_steering_clear_ends_at_zero() {
    let mut flight = fighter();
    move_among(&mut flight, &Course { goal: [2000.0, 0.0, NAN], goal_height: 99.5, ..course() }, &[]);
    let lower = [3.399999893750005, 0.0, 99.99915000002656, 0.0, -0.0002499999947916669, 0.0, 102.0];
    assert_state(&flight, [lower[0], lower[1], lower[2], lower[3], lower[4], lower[5], lower[6], NAN, NAN, 0.0, 0.0]);
    let mut flight = Flight { avoiding: 0.0, ..fighter() };
    move_among(&mut flight, &course(), &[]);
    assert_state(&flight, [3.4, 0.0, 100.0, 0.0, 0.0, 0.0, 102.0, NAN, 0.0, 0.0, 0.0]);
}

#[test]
fn a_look_that_ends_on_a_boxs_face_or_leaves_along_an_axis_it_barely_moves_on_before_it_enters_misses() {
    // Square ahead on the way: the map's x is the model's -y, so the look runs y from 150 to -50.
    let square = Obstacle { y: 0.0, cull: Some([150.0, 0.0, 100.0, 400.0, 400.0, 400.0]), ..ship() };
    let cases = [
        (fighter(), [-50.0, -60.0, -50.0, 50.0, -50.0, 50.0], FLEW_ON),
        (fighter(), [-50.0, -60.0, -50.0, 50.0, -49.0, 50.0], STEERED_AWAY),
        // Climbing 0.0002 over the look, it leaves the box's top halfway, before it enters at 0.7.
        (Flight { pitch: 1e-6, ..fighter() }, [-50.0, -60.0, -50.0, 50.0, 10.0, 1e-4], FLEW_ON),
    ];
    for (mut flight, look_box, expected) in cases {
        move_among(&mut flight, &course(), &[Obstacle { look_box: Some(look_box), ..square }]);
        assert_state(&flight, expected);
    }
    let mut flight = Flight { pitch: 1e-6, ..fighter() };
    move_among(
        &mut flight,
        &course(),
        &[Obstacle { look_box: Some([-50.0, -60.0, -50.0, 50.0, 10.0, 1e-3]), ..square }],
    );
    let seen = [3.26485212875113, 0.0, 99.89113453945201, 0.0, -0.03333233333333333, 0.0, 98.0];
    assert_state(&flight, [seen[0], seen[1], seen[2], seen[3], seen[4], seen[5], seen[6], -1.0, 0.5, 0.0, 0.0]);
}
