//! Squadrons' fighters deciding a step, as the reference's `decideSquad` decides them; every number to the bit, worked
//! out by the reference itself with libm's sine and cosine.

use space::{
    Decision, Direct, Fighter, Fire, Route, SideErrors, Squadron, SquadronMode, decide_fighter, decide_squadron,
};

const NAN: f64 = f64::NAN;

/// A squadron doing `mode` with no target, route, point to keep about, player or orders.
fn squadron(mode: SquadronMode) -> Squadron {
    Squadron {
        mode,
        targeting: false,
        approach: false,
        aim: [0.0; 3],
        run_in: false,
        stacked: false,
        route: None,
        goal: [0.0; 2],
        about: None,
        cruise: NAN,
        pace: 1.0,
        travel: None,
        speed: 0.0,
        error: 0.0,
        tolerance: 0.0,
        direct: None,
        fire_target_alive: false,
        order_idle: false,
        guarding_target: false,
    }
}

/// A fighter at rest at (x, y) heading along x, in the leader's slot, that turns a radian a second up to 100.
fn fighter(x: f64, y: f64) -> Fighter {
    Fighter {
        x,
        y,
        z: 0.0,
        heading: 0.0,
        pitch: 0.0,
        speed: 0.0,
        turn_rate: 1.0,
        min_speed: 0.0,
        max_speed: 100.0,
        speed_factor: 1.0,
        slot: [0.0; 3],
        thrust: 0.0,
        acceleration: 50.0,
        type_max_speed: 0.0,
        override_deceleration: 0.0,
        base_height: 30.0,
        fires_when_idle: false,
    }
}

/// A decision to fly to `goal` at `want` at the fighter's own height, by a fighter with no least speed, not attacking.
fn fly(goal: [f64; 2], want: f64) -> Decision {
    Decision {
        goal: [goal[0], goal[1], NAN],
        goal_height: 30.0,
        want,
        want_if_hit: NAN,
        turn_factor: 1.0,
        loop_allowed: true,
        fire: Fire::None,
        attacking: false,
    }
}

/// A decision to attack: to fly to `goal`, at its height, at `want`, firing on the target.
fn attack(goal: [f64; 3], want: f64) -> Decision {
    Decision { goal, goal_height: goal[2], fire: Fire::Target, attacking: true, ..fly([goal[0], goal[1]], want) }
}

/// Decides the squadron's fighters and checks every decision, and the speed it leaves its wingmen to keep. Debug
/// prints a float as the shortest text that reads back to it, so the same text is the same number to the bit.
fn assert_decides(mut squadron: Squadron, fighters: &[Fighter], expected: &[Decision], travel: f64) {
    let mut decisions = Vec::new();
    decide_squadron(&mut squadron, fighters, SideErrors::default(), &mut decisions);
    assert_eq!(format!("{decisions:?}"), format!("{expected:?}"));
    assert_eq!(format!("{:?}", squadron.travel.unwrap_or(NAN)), format!("{travel:?}"));
}

#[test]
fn a_leader_off_its_route_slows_to_steer_back_and_its_wingman_eases_back_to_its_slot() {
    let route = Route { dx: 1.0, dy: 0.0, from_x: 0.0, from_y: 0.0 };
    let moving = Squadron {
        route: Some(route),
        cruise: 60.0,
        speed: 100.0,
        error: 20.0,
        tolerance: 5.0,
        ..squadron(SquadronMode::Move)
    };
    let lead = Fighter {
        speed: 80.0,
        turn_rate: 0.5,
        type_max_speed: 10.0,
        override_deceleration: 0.01,
        ..fighter(0.0, -40.0)
    };
    // 20 ahead of its slot.
    let wingman =
        Fighter { speed: 70.0, turn_rate: 0.5, slot: [-30.0, 20.0, 0.0], acceleration: 40.0, ..fighter(-10.0, -20.0) };
    let expected =
        [fly([188.8517661328772, -38.67], 94.4258830664386), fly([114.31050157154402, -20.0], 72.15525078577201)];
    assert_decides(moving, &[lead, wingman], &expected, 94.4258830664386);
}

#[test]
fn an_idle_leader_circles_its_point_at_its_least_speed_and_its_wingmen_fly_ahead_of_it() {
    let lead = Fighter { speed: 60.0, min_speed: 40.0, ..fighter(50.0, 0.0) };
    let wingman = Fighter { speed: 50.0, slot: [-20.0, 10.0, 0.0], fires_when_idle: true, ..fighter(30.0, 30.0) };
    let idle =
        Squadron { about: Some([0.0, 0.0]), fire_target_alive: true, order_idle: true, ..squadron(SquadronMode::Idle) };
    let expected = [
        Decision { want_if_hit: 40.0, loop_allowed: false, ..fly([52.654953713422366, 28.76553231625218], 40.0) },
        // Only a fighter that fires while idle fires on its squadron's target under orders to idle.
        Decision { loop_allowed: false, fire: Fire::SquadronTarget, ..fly([115.0, 7.5], 12.727922061357855) },
    ];
    assert_decides(idle, &[lead, wingman], &expected, 40.0);

    // Far from its point, the leader heads for it.
    let far = Squadron { about: Some([400.0, 300.0]), ..squadron(SquadronMode::Idle) };
    let lead = Fighter { speed: 60.0, min_speed: 40.0, ..fighter(0.0, 0.0) };
    let wingman = Fighter { speed: 50.0, min_speed: 30.0, slot: [-20.0, 10.0, 0.0], ..fighter(-20.0, 10.0) };
    let expected = [
        Decision { want_if_hit: 40.0, loop_allowed: false, ..fly([400.0, 300.0], 40.0) },
        Decision { want_if_hit: 30.0, loop_allowed: false, ..fly([65.0, 7.5], 30.0) },
    ];
    assert_decides(far, &[lead, wingman], &expected, 40.0);

    // Close in, it aims further round its circle, and with no least speed slows as it nears the point.
    let near = Squadron { about: Some([0.0, 0.0]), ..squadron(SquadronMode::Idle) };
    let lead = Fighter { speed: 30.0, ..fighter(8.0, 6.0) };
    let expected = Decision { loop_allowed: false, ..fly([-4.358444771413562, 59.84149028203206], 15.0) };
    assert_decides(near, &[lead], &[expected], 15.0);
}

#[test]
fn a_squadron_attacking_closes_on_its_aim_or_goes_on_as_it_heads_and_fires_on_its_target() {
    let aim = [500.0, -200.0, 80.0];
    let closing =
        Squadron { targeting: true, approach: true, aim, guarding_target: true, ..squadron(SquadronMode::Combat) };
    let lead = Fighter { min_speed: 70.0, ..fighter(0.0, 0.0) };
    let wingman = Fighter { slot: [-30.0, 20.0, 10.0], min_speed: 30.0, speed_factor: 1.5, ..fighter(-30.0, 20.0) };
    // Guarding its target, a fighter hit slows to half its top speed, or its least where that is less.
    let expected =
        [Decision { want_if_hit: 50.0, ..attack(aim, 100.0) }, Decision { want_if_hit: 45.0, ..attack(aim, 150.0) }];
    assert_decides(closing, &[lead, wingman], &expected, 100.0);

    // Not closing, the leader goes on as it heads and its wingman keeps its slot, at its stacked height.
    let stacked =
        Squadron { targeting: true, aim, stacked: true, fire_target_alive: true, ..squadron(SquadronMode::Combat) };
    let lead = Fighter { heading: 0.5, speed: 90.0, turn_rate: 0.6, slot: [0.0, 0.0, 5.0], ..fighter(0.0, 0.0) };
    let wingman = Fighter { heading: 0.5, speed: 90.0, slot: [-30.0, 20.0, 15.0], ..fighter(-30.0, 20.0) };
    let expected = [
        attack([131.63738428355592, 71.91383079063046, 80.0], 100.0),
        attack([51.842268560242026, 51.11143894010167, 90.0], 100.0),
    ];
    assert_decides(stacked, &[lead, wingman], &expected, 100.0);

    let running_in = Squadron { targeting: true, aim, run_in: true, ..squadron(SquadronMode::Combat) };
    assert_decides(running_in, &[fighter(0.0, 0.0)], &[attack(aim, 100.0)], 100.0);
}

#[test]
fn a_player_steers_the_leader_and_the_wingmen_keep_their_slots_as_it_turns() {
    let full = Direct { turn: 0.5, throttle: 1.0, firing: true };
    let flown = Squadron { speed: 100.0, direct: Some(full), ..squadron(SquadronMode::Move) };
    let lead = Fighter { heading: 0.25, min_speed: 20.0, ..fighter(0.0, 0.0) };
    // 30 behind its slot, so a quarter over the leader's speed.
    let wingman = Fighter { heading: 0.25, slot: [-30.0, 0.0, 0.0], ..fighter(-60.0, -10.0) };
    let expected = [
        Decision { want_if_hit: 20.0, fire: Fire::Direct, ..fly([375.74908513895156, -137.15912298218055], 100.0) },
        Decision { fire: Fire::Direct, ..fly([346.68171248763224, -144.58124175981624], 125.5073207459866) },
    ];
    assert_decides(flown, &[lead, wingman], &expected, 100.0);

    // Half throttle is between the least and the top speed; the turn is at most a full one; not firing, nothing is.
    let half = Direct { turn: -3.0, throttle: 0.0, firing: false };
    let idle = Squadron { direct: Some(half), fire_target_alive: true, ..squadron(SquadronMode::Idle) };
    let lead = Fighter { min_speed: 20.0, max_speed: 120.0, ..fighter(0.0, 0.0) };
    let expected =
        Decision { want_if_hit: 20.0, loop_allowed: false, ..fly([144.94310179066946, 372.8156343868905], 70.0) };
    // The leader set its wingmen's speed before the player's throttle.
    assert_decides(idle, &[lead], &[expected], 20.0);
}

#[test]
fn a_wingman_behind_its_slot_speeds_up_and_may_turn_harder_than_its_type() {
    let moving =
        Squadron { goal: [1000.0, 0.0], speed: 100.0, error: 30.0, tolerance: 2.0, ..squadron(SquadronMode::Move) };
    let lead = Fighter { speed: 100.0, ..fighter(0.0, 0.0) };
    let wingman = Fighter { speed: 100.0, slot: [-20.0, 0.0, 0.0], thrust: 60.0, ..fighter(-80.0, 0.0) };
    let expected =
        [fly([1000.0, 0.0], 100.0), Decision { turn_factor: 1.288, ..fly([108.80000000000001, 0.0], 128.8) }];
    assert_decides(moving, &[lead, wingman], &expected, 100.0);

    // Climbing, a wingman 20 below its leader, in its slot across, is behind it along the climb; less so where the
    // formation is stacked and its slot is 10 below.
    let lead = Fighter { pitch: 0.3, speed: 100.0, ..fighter(0.0, 0.0) };
    let wingman = Fighter { z: -20.0, speed: 100.0, slot: [-20.0, 0.0, -10.0], thrust: 60.0, ..fighter(-20.0, 0.0) };
    let stacked = Squadron { stacked: true, ..moving };
    let expected = [
        fly([1000.0, 0.0], 100.0),
        Decision { turn_factor: 1.0141849699197443, ..fly([81.41849699197444, 0.0], 101.41849699197444) },
    ];
    assert_decides(stacked, &[lead, wingman], &expected, 100.0);
    let expected = [
        fly([1000.0, 0.0], 100.0),
        Decision { turn_factor: 1.0283699398394885, ..fly([82.83699398394886, 0.0], 102.83699398394886) },
    ];
    assert_decides(moving, &[lead, wingman], &expected, 100.0);
}

#[test]
fn a_travel_speed_not_a_number_is_none_decided_whole_and_kept_decided_one_fighter_at_a_time() {
    // The order's pace not a number: the leader wants no number, which it sets as its wingmen's speed.
    let moving = Squadron {
        goal: [1000.0, 0.0],
        pace: NAN,
        speed: 100.0,
        error: 30.0,
        tolerance: 2.0,
        travel: Some(NAN),
        ..squadron(SquadronMode::Move)
    };
    let lead = Fighter { speed: 100.0, ..fighter(0.0, 0.0) };
    let wingman = Fighter { speed: 100.0, slot: [-20.0, 0.0, 0.0], thrust: 60.0, ..fighter(-80.0, 0.0) };
    // Decided whole, the kernel reads it as none: the wingman keeps to its top speed, behind its slot.
    let behind = Decision { turn_factor: 1.288, ..fly([108.800_000_000_000_01, 0.0], 128.8) };
    assert_decides(moving, &[lead, wingman], &[fly([1000.0, 0.0], NAN), behind], NAN);

    // Decided on its own (`updateFighter`), the wingman keeps to it, and wants no number; with none, its top speed.
    let wingman = Fighter { base_height: 35.0, ..wingman };
    let alone = |travel| {
        let mut squadron = Squadron { travel, ..moving };
        let decision = decide_fighter(&mut squadron, &wingman, &lead, false, SideErrors::default(), None);
        format!("{:?}", (decision, squadron.travel))
    };
    let lost = Decision { goal: [NAN; 3], goal_height: 35.0, ..fly([NAN, NAN], NAN) };
    assert_eq!(alone(Some(NAN)), format!("{:?}", (lost, Some(NAN))));
    let kept = Decision { goal_height: 35.0, ..behind };
    assert_eq!(alone(None), format!("{:?}", (kept, None::<f64>)));
}

#[test]
fn a_squadron_without_fighters_decides_nothing() {
    assert_decides(squadron(SquadronMode::Move), &[], &[], NAN);
}
