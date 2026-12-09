//! Ships' orders and movement at their edges, on the database of `moving.rs`; every value expected is the reference's
//! own `World`'s, its `setOrder` and `updateShip` run on the same units, with `updateBegin`'s filing for the path
//! finder before each.

use std::f64::consts::FRAC_PI_2;

use super::moving::{attack, database_with, moving_to, route_goal, state, steps, unit, world};
use crate::{Order, OrderKind};

#[test]
fn a_formation_leads_a_target_by_its_course_else_by_its_top_speed_at_its_pace_once_it_goes_faster_than_1() {
    let database = database_with("");
    let lead = |set: &dyn Fn(&mut crate::World, usize)| {
        let mut world = world(&database);
        let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
        let target = unit(&mut world, &database, "Cruiser", 2, [1000.0, 0.0, FRAC_PI_2]);
        set(&mut world, target);
        let order = Order { offset: Some([-200.0, 0.0]), meet_at: Some(2.0), ..attack(world.units[target].id) };
        world.set_order(cruiser, order, false);
        steps(&mut world, &database, cruiser, 1);
        (route_goal(&world, cruiser), state(&world, cruiser))
    };
    let crawling = lead(&|world, target| world.units[target].speed = 0.5);
    assert_eq!(crawling, (Some([800.0, 0.0]), [1.8, 0.0, 0.0, 18.0, 0.0]));
    let topless = lead(&|world, target| (world.units[target].speed, world.units[target].max_speed) = (1.5, 0.0));
    let after = [
        1.799_988_577_843_097_3,
        0.006_412_459_308_566_033_5,
        0.003_562_484_929_069_840_5,
        18.0,
        0.011_874_949_763_566_135,
    ];
    assert_eq!(topless, (Some([800.0, 2.849_999_999_999_999_6]), after));
    let paced = lead(&|world, target| {
        world.units[target].speed = 1.5;
        world.set_order(target, Order { pace: Some(0.5), ..moving_to(1000.0, 5000.0) }, false);
    });
    let after =
        [1.795_448_416_236_818_3, 0.127_925_699_656_873_3, 0.071_129_797_557_880_15, 18.0, 0.052_359_877_559_829_88];
    assert_eq!(paced, (Some([800.0, 57.0]), after));
    // Going 2 and more it has a course, to its order's point where it has no route.
    let aside = lead(&|world, target| {
        world.units[target].speed = 40.0;
        world.set_order(target, moving_to(2000.0, 0.0), false);
    });
    assert_eq!(aside, (Some([876.0, 0.0]), [1.8, 0.0, 0.0, 18.0, 0.0]));
}

#[test]
fn a_hunter_takes_the_first_of_two_as_near_and_searches_on_short_of_400_or_100_nearer_in_5_seconds() {
    let database = database_with("");
    let mut world = world(&database);
    let hunter = unit(&mut world, &database, "Hunter", 1, [0.0; 3]);
    let first = unit(&mut world, &database, "Cruiser", 2, [500.0, 0.0, 0.0]);
    let second = unit(&mut world, &database, "Cruiser", 2, [-500.0, 0.0, 0.0]);
    world.units[first].seen_by = 1;
    world.units[second].seen_by = 1;
    world.use_ability(&database, world.units[hunter].id, "HUNT", true, None).unwrap();
    steps(&mut world, &database, hunter, 1);
    let order = world.units[hunter].order;
    assert_eq!((order.kind, order.target), (OrderKind::Attack, Some(world.units[first].id)));
    let mut world = self::world(&database);
    let hunter = unit(&mut world, &database, "Hunter", 1, [0.0; 3]);
    world.use_ability(&database, world.units[hunter].id, "HUNT", true, None).unwrap();
    steps(&mut world, &database, hunter, 1);
    let [x, y] = world.units[hunter].order.point.unwrap();
    let ship = &mut world.units[hunter];
    (ship.x, ship.y, ship.speed, ship.hunt_timer) = (x - 400.0, y, 0.0, 0.05);
    steps(&mut world, &database, hunter, 1);
    let order = world.units[hunter].order;
    assert_eq!((order.point, order.check.map(|check| check[2])), (Some([x, y]), Some(0.1)));
    assert_eq!(world.units[hunter].hunt_timer, 1.0);
    let time = world.time;
    let ship = &mut world.units[hunter];
    ship.order.check = Some([x - 600.0, y, time - 5.0]);
    (ship.x, ship.y, ship.speed, ship.hunt_timer) = (x - 500.0, y, 0.0, 0.05);
    steps(&mut world, &database, hunter, 1);
    let order = world.units[hunter].order;
    assert_eq!(order.point, Some([x, y]));
    assert_eq!(order.check, Some([11_348.276_347_387_582, -6_489.264_642_354_101, 0.300_000_000_000_000_04]));
    assert_eq!(world.time, 0.300_000_000_000_000_04);
    assert_eq!(state(&world, hunter), [11_348.636_347_387_583, -6_489.264_642_354_101, 0.0, 3.6, 0.0]);
}

#[test]
fn a_move_12_off_is_arrived_at_once() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    world.set_order(cruiser, moving_to(12.0, 0.0), false);
    steps(&mut world, &database, cruiser, 1);
    assert_eq!((world.units[cruiser].order.kind, state(&world, cruiser)), (OrderKind::Idle, [0.0; 5]));
    assert!(!world.units[cruiser].going);
}

#[test]
fn a_turn_where_it_stands_ends_a_step_away_and_keeps_to_its_facing_until_done() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let most = world.units[cruiser].turn_rate / 3.0 * 0.1;
    assert_eq!(most, 0.034_906_585_039_886_59);
    world.set_order(cruiser, Order { face: Some(most), ..Order::of(OrderKind::Idle) }, false);
    steps(&mut world, &database, cruiser, 1);
    assert_eq!(state(&world, cruiser), [0.0, 0.0, most, 0.0, 0.052_359_877_559_829_88]);
    assert_eq!(world.units[cruiser].tip, None);
    world.set_order(cruiser, Order { face: Some(1.0), ..Order::of(OrderKind::Idle) }, false);
    steps(&mut world, &database, cruiser, 1);
    world.set_order(cruiser, Order { face: Some(-1.0), ..Order::of(OrderKind::Idle) }, false);
    steps(&mut world, &database, cruiser, 1);
    assert_eq!(state(&world, cruiser), [0.0, 0.0, 0.104_719_755_119_659_78, 0.0, 0.116_355_283_466_288_65]);
    assert_eq!(world.units[cruiser].tip, Some(1.0));
}

#[test]
fn a_guard_as_far_as_its_reach_from_a_moving_charge_follows_it() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [1800.0, 0.0, 0.0]);
    let charge = unit(&mut world, &database, "Cruiser", 3, [2000.0, 0.0, 0.0]);
    world.set_order(charge, moving_to(2000.0, 3000.0), false);
    world.set_order(cruiser, Order { target: Some(world.units[charge].id), ..Order::of(OrderKind::Guard) }, false);
    steps(&mut world, &database, cruiser, 1);
    let after =
        [1_800.596_713_137_221, 0.062_717_077_960_592_07, 0.104_719_755_119_659_77, 6.0, 0.052_359_877_559_829_88];
    assert_eq!((world.units[cruiser].guard_follow, state(&world, cruiser)), (Some(world.units[charge].id), after));
    assert_eq!(world.units[cruiser].cruise, 20.0);
}

#[test]
fn a_ship_turning_where_it_stands_faster_than_on_the_move_leans_no_further_than_at_its_full_rate() {
    let database = database_with("<TurnInPlaceSlowdownFrigate>0.5</TurnInPlaceSlowdownFrigate>");
    let mut world = world(&database);
    let spinner = unit(&mut world, &database, "Spinner", 1, [0.0; 3]);
    world.set_order(spinner, Order { face: Some(3.0), ..Order::of(OrderKind::Idle) }, false);
    steps(&mut world, &database, spinner, 1);
    let ship = &world.units[spinner];
    assert_eq!((ship.bank_angle, ship.roll_rate), (0.349_065_850_398_865_9, 15.707_963_267_948_966));
    assert_eq!(state(&world, spinner), [0.0, 0.0, 0.209_439_510_239_319_53, 0.0, 0.349_065_850_398_865_9]);
}

#[test]
fn an_attack_move_goes_on_past_a_dead_target_and_a_guard_keeps_to_twice_its_charges_speed() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [100.0, 0.0, 0.0]);
    world.units[target].dead = true;
    world.units[cruiser].target = Some(world.units[target].id);
    world.set_order(cruiser, Order { point: Some([1000.0, 0.0]), ..Order::of(OrderKind::AttackMove) }, false);
    steps(&mut world, &database, cruiser, 1);
    assert_eq!(state(&world, cruiser), [1.8, 0.0, 0.0, 18.0, 0.0]);
    assert!(world.units[cruiser].going);
    let mut world = self::world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [1900.0, 0.0, 0.0]);
    let charge = unit(&mut world, &database, "Cruiser", 3, [2000.0, 0.0, 0.0]);
    world.set_order(charge, moving_to(2000.0, 3000.0), false);
    world.units[charge].speed = 25.0;
    world.set_order(cruiser, Order { target: Some(world.units[charge].id), ..Order::of(OrderKind::Guard) }, false);
    steps(&mut world, &database, cruiser, 4);
    let after =
        [1_905.755_907_205_059_7, 1.542_290_687_304_240_6, 0.418_879_020_478_639_06, 15.0, 0.209_439_510_239_319_53];
    assert_eq!((state(&world, cruiser), world.units[cruiser].cruise), (after, 50.0));
}

#[test]
fn a_ship_slower_than_1_slows_onto_its_facing_by_the_route_s_share_of_1() {
    let database = database_with("");
    let mut world = world(&database);
    let snail = unit(&mut world, &database, "Snail", 1, [0.0; 3]);
    assert_eq!(world.units[snail].max_speed, 0.6);
    world.set_order(snail, Order { face: Some(1.0), ..moving_to(0.0, 40.0) }, false);
    let mut count = 0;
    while world.units[snail].order.kind == OrderKind::Move && count < 3000 {
        steps(&mut world, &database, snail, 1);
        count += 1;
    }
    let after = [11.747_227_418_368_997, 18.207_919_878_883_68, 0.999_999_999_999_999_9, 0.0, 0.0];
    assert_eq!((count, state(&world, snail)), (1808, after));
}

#[test]
fn a_guard_follows_within_half_its_attack_distance_else_its_weapons_reach_else_800_and_no_more_than_750() {
    let database = database_with("");
    let follows = |name: &str, max_range: f64, off: f64| {
        let mut world = world(&database);
        let ship = unit(&mut world, &database, name, 1, [2000.0 - off, 0.0, 0.0]);
        let charge = unit(&mut world, &database, "Cruiser", 3, [2000.0, 0.0, 0.0]);
        world.units[ship].max_range = max_range;
        world.set_order(charge, moving_to(2000.0, 3000.0), false);
        world.set_order(ship, Order { target: Some(world.units[charge].id), ..Order::of(OrderKind::Guard) }, false);
        steps(&mut world, &database, ship, 1);
        (world.units[ship].guard_follow.is_some(), world.units[ship].guard_at)
    };
    assert_eq!(follows("Cruiser", 1000.0, 300.0), (false, Some([2000.0, 0.0])));
    assert_eq!(follows("Gunship", 500.0, 300.0), (false, Some([2000.0, 0.0])));
    assert_eq!(follows("Gunship", 0.0, 300.0), (true, None));
    assert_eq!(follows("Gunship", 1600.0, 720.0), (true, None));
}

#[test]
fn a_structures_obstacle_stands_off_its_centre_by_its_offset() {
    let database = database_with("");
    let route_past = |name: &str| {
        let mut world = world(&database);
        let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
        unit(&mut world, &database, name, -1, [1500.0, 900.0, 0.0]);
        world.set_order(cruiser, moving_to(3000.0, 0.0), false);
        steps(&mut world, &database, cruiser, 1);
        let route = world.paths.route(u64::from(world.units[cruiser].id)).unwrap();
        let points = route.points.as_ref().map(|points| (points.len(), [points[5].x, points[5].y]));
        steps(&mut world, &database, cruiser, 100);
        (points, state(&world, cruiser))
    };
    let round = [565.063_556_493_004_2, -142.001_659_482_170_9, -0.514_329_868_622_240_7, 60.0, 0.0];
    assert_eq!(route_past("Ledge"), (Some((12, [858.263_132_027_204_4, -307.676_178_925_121])), round));
    assert_eq!(route_past("Rock"), (None, [598.8, 0.0, 0.0, 60.0, 0.0]));
}

#[test]
fn an_attack_closes_no_nearer_than_its_least_attack_distance_past_the_targets_hit_radius() {
    let database = database_with("");
    let mut world = world(&database);
    let sniper = unit(&mut world, &database, "Sniper", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [2000.0, 0.0, 0.0]);
    world.set_order(sniper, attack(world.units[target].id), false);
    steps(&mut world, &database, sniper, 400);
    assert_eq!((world.units[target].hit_radius, world.units[sniper].engage_range), (20.0, 400.0));
    assert_eq!(state(&world, sniper), [1_482.249_564_102_819_5, 0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_chase_looks_for_a_new_way_once_its_target_has_moved_half_its_reach_and_150_at_least() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [3000.0, 0.0, 0.0]);
    world.units[cruiser].engage_range = 1000.0;
    world.set_order(cruiser, attack(world.units[target].id), false);
    steps(&mut world, &database, cruiser, 6);
    world.units[target].y = 300.0;
    steps(&mut world, &database, cruiser, 1);
    let route = world.paths.route(u64::from(world.units[cruiser].id)).unwrap();
    assert_eq!((world.time, route.goal, route.check, route.again), (0.7, [3000.0, 0.0], 1.150_000_000_000_000_1, 0.6));
    world.units[target].y = 700.0;
    steps(&mut world, &database, cruiser, 1);
    assert_eq!((world.time, route_goal(&world, cruiser)), (0.799_999_999_999_999_9, Some([3000.0, 700.0])));
    let after = [
        40.563_057_383_277_62,
        1.812_666_030_275_436,
        0.205_348_023_469_802_16,
        59.485_882_452_109_06,
        0.104_719_755_119_659_77,
    ];
    assert_eq!(state(&world, cruiser), after);
}

#[test]
fn a_guard_at_its_spot_faces_its_target_where_it_turns_to_targets_by_itself() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let charge = unit(&mut world, &database, "Cruiser", 3, [100.0, 0.0, 0.0]);
    let enemy = unit(&mut world, &database, "Cruiser", 2, [0.0, 500.0, 0.0]);
    world.set_order(cruiser, Order { target: Some(world.units[charge].id), ..Order::of(OrderKind::Guard) }, false);
    world.units[cruiser].target = Some(world.units[enemy].id);
    steps(&mut world, &database, cruiser, 5);
    let turned = [0.0, 0.0, 0.174_532_925_199_432_95, 0.0, 0.116_355_283_466_288_65];
    assert_eq!((state(&world, cruiser), world.units[cruiser].guard_at), (turned, Some([100.0, 0.0])));
}

#[test]
fn an_idle_ship_chases_a_target_after_it_out_to_its_types_stretch_past_its_chase_range() {
    let database = database_with("");
    let mut world = world(&database);
    let stalker = unit(&mut world, &database, "Stalker", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [1000.0, 0.0, 0.0]);
    world.units[stalker].has_weapons = true;
    world.units[stalker].target = Some(world.units[target].id);
    world.units[target].target = Some(world.units[stalker].id);
    steps(&mut world, &database, stalker, 1);
    let chasing = [0.360_000_000_000_000_04, 0.0, 0.0, 3.6, 0.0];
    assert_eq!((state(&world, stalker), route_goal(&world, stalker)), (chasing, Some([1000.0, 0.0])));
    assert!(world.units[stalker].going);
    world.units[target].target = None;
    steps(&mut world, &database, stalker, 1);
    assert_eq!(state(&world, stalker), [0.360_000_000_000_000_04, 0.0, 0.0, 0.0, 0.0]);
    assert!(!world.units[stalker].going);
}

#[test]
fn a_ship_past_a_routes_last_point_heads_on_along_its_facing_without_braking_for_it() {
    let database = database_with("");
    let mut world = world(&database);
    let barge = unit(&mut world, &database, "Barge", 1, [0.0; 3]);
    world.set_order(barge, Order { face: Some(FRAC_PI_2), ..moving_to(2000.0, 0.0) }, false);
    let mut count = 0;
    while world.units[barge].order.kind == OrderKind::Move && count < 6000 {
        steps(&mut world, &database, barge, 1);
        count += 1;
    }
    let after = [1_984.837_165_001_367_8, 1.678_117_131_158_848, 1.564_389_297_097_721_8, 10.65, 0.0];
    assert_eq!((count, state(&world, barge)), (392, after));
}

#[test]
fn a_hunts_search_is_over_within_400_of_its_point() {
    let database = database_with("");
    let mut world = world(&database);
    let hunter = unit(&mut world, &database, "Hunter", 1, [0.0; 3]);
    world.use_ability(&database, world.units[hunter].id, "HUNT", true, None).unwrap();
    steps(&mut world, &database, hunter, 1);
    let [x, y] = world.units[hunter].order.point.unwrap();
    assert_eq!([x, y], [11_848.276_347_387_582, -6_489.264_642_354_101]);
    let ship = &mut world.units[hunter];
    (ship.x, ship.y, ship.speed, ship.hunt_timer) = (x - 350.0, y, 0.0, 0.05);
    steps(&mut world, &database, hunter, 1);
    let order = world.units[hunter].order;
    assert_eq!(order.point, Some([-6_306.039_297_487_587, -9_075.518_400_408_328]));
    assert_eq!(order.check, Some([11_498.276_347_387_582, -6_489.264_642_354_101, 0.2]));
}
