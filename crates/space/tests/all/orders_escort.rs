//! A wing's pace and its escort of a ship, on the orders tests' database: the pace worked out once a time from the
//! squadrons still in the wing; the ship let go as it stops short, jumps, dies, goes elsewhere or comes within reach on
//! an attack; the squadron that leads the wing's look at the ship; places beside the ship, fixed or lined up; when the
//! wing follows the ship, and at what pace, from the spot its attack has where it has one. Every value expected is the
//! reference's own: its `sim.js` (`updateSquad`, `escortGoal`, `escortOffset`, `escortSpeed`) and `orders.js`
//! (`wingSpeed`, `mergeWings`) on the same units.

use std::f64::consts::{FRAC_PI_2, PI};

use space::{Jump, MoveOptions, Order, OrderKind, SquadronMode};

use crate::moving::world;
use crate::orders::{database, spawn};
use crate::orders_wings::{Plan, members, place, plan, put, turn, wing};

use OrderKind::{Idle, Move};
use SquadronMode::{Idle as Idling, Move as Moving};

/// A plan as the tests give it: moving (or idle) to a goal at a pace, by a route to it set for the wing, if any.
fn going(mode: SquadronMode, goal: Option<[f64; 2]>, cruise: f64, routed: bool, route: Option<[f64; 2]>) -> Plan {
    let route = route.map(|at| (at, false, Some(1)));
    (Move, None, Some(mode), goal, Some(cruise), routed, route, None)
}

#[test]
fn a_wings_pace_is_worked_out_once_a_time_from_its_living_squadrons_still_in_it_and_anew_once_another_joins() {
    let database = database();
    let mut world = world(&database);
    let squads: Vec<u32> =
        (0..3).map(|k| spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 30.0 * f64::from(k))).collect();
    world.order_move(&database, &squads, [1500.0, 0.0], MoveOptions::default());
    assert_eq!((squads.clone(), members(&world)), (vec![1, 4, 7], vec![(1, vec![1, 4, 7])]));
    let places: Vec<usize> = squads.iter().map(|&id| world.squad_place(id).unwrap()).collect();
    (world.squads[places[1]].speed, world.squads[places[2]].speed) = (100.0, 50.0);
    let mut cruises = Vec::new();
    world.time = 1.0;
    turn(&mut world, &database, squads[0]);
    cruises.push(world.squads[places[0]].plan.cruise);
    world.set_squad_order(places[2], Order::of(Idle), false);
    turn(&mut world, &database, squads[0]);
    cruises.push(world.squads[places[0]].plan.cruise);
    world.time = 2.0;
    turn(&mut world, &database, squads[0]);
    cruises.push(world.squads[places[0]].plan.cruise);
    for fighter in world.squads[places[1]].fighters.clone() {
        world.kill(&database, fighter, None);
    }
    world.time = 3.0;
    turn(&mut world, &database, squads[0]);
    cruises.push(world.squads[places[0]].plan.cruise);
    let late = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 90.0);
    world.order_move(&database, &[late], [1500.0, 0.0], MoveOptions::default());
    let place = world.squad_place(late).unwrap();
    world.squads[place].speed = 20.0;
    world.merge_wings(&database);
    turn(&mut world, &database, squads[0]);
    cruises.push(world.squads[places[0]].plan.cruise);
    assert_eq!((late, members(&world), world.squads[places[0]].speed), (10, vec![(1, vec![1, 10])], 150.0));
    assert_eq!(cruises, [50.0, 50.0, 100.0, 150.0, 20.0]);
}

#[test]
fn a_ship_lets_its_escort_go_stopped_near_its_goal_jumping_dead_on_another_order_or_within_reach_on_an_attack() {
    let database = database();
    let mut world = world(&database);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 0.0, 9000.0);
    let mut pairs = Vec::new();
    for k in 0..5 {
        let y = 1000.0 * f64::from(k);
        let ship = spawn(&mut world, &database, "Frigate", 1, 0.0, y);
        let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, y - 200.0);
        world.order_move(&database, &[ship, squadron], [3000.0, y], MoveOptions::default());
        let place = world.place_of(ship).unwrap();
        (world.units[place].going, world.units[place].speed) = (true, 3.0);
        pairs.push((ship, squadron, place));
    }
    assert_eq!(
        pairs.iter().map(|&(ship, squadron, _)| [ship, squadron]).collect::<Vec<_>>(),
        [[2, 3], [6, 7], [10, 11], [14, 15], [18, 19]]
    );
    (world.units[pairs[0].2].x, world.units[pairs[0].2].going) = (2585.0, false);
    world.units[pairs[1].2].hyper = Some(Jump { frame: 0.0, to: [0.0; 2], heading: 0.0, shown: false });
    world.kill(&database, pairs[2].0, None);
    world.set_order(pairs[3].2, Order { point: Some([3000.0, 3000.0]), ..Order::of(OrderKind::Guard) }, false);
    world.units[pairs[3].2].going = false;
    world.set_order(pairs[4].2, Order { target: Some(enemy), ..Order::of(OrderKind::Attack) }, false);
    world.units[pairs[4].2].order.reached = true;
    world.time = 2.0;
    for &(_, squadron, _) in &pairs {
        turn(&mut world, &database, squadron);
    }
    let escorts: Vec<_> = world.wings.iter().map(|wing| (wing.id, wing.escort, wing.escorted)).collect();
    assert_eq!(
        escorts,
        [(1, None, Some(2)), (2, None, Some(6)), (3, None, Some(10)), (4, None, Some(14)), (5, None, Some(18))]
    );
}

#[test]
fn the_first_squadron_still_in_the_wing_leads_its_look_and_places_are_lined_up_among_the_living_still_in_it() {
    let database = database();
    let mut world = world(&database);
    let ship = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let squads: Vec<u32> = (0..4)
        .map(|k| spawn(&mut world, &database, "Wing_Squadron", 1, 500.0 - 100.0 * f64::from(k), -300.0))
        .collect();
    world.order_move(&database, &[&[ship], squads.as_slice()].concat(), [3000.0, 0.0], MoveOptions::default());
    assert_eq!((ship, squads.clone(), members(&world)), (1, vec![2, 5, 8, 11], vec![(1, vec![2, 5, 8, 11])]));
    let at = world.place_of(ship).unwrap();
    world.set_order(at, Order::of(Idle), false);
    (world.units[at].going, world.units[at].speed) = (true, 3.0);
    let left = world.squad_place(squads[0]).unwrap();
    world.set_squad_order(left, Order { point: Some([-3000.0, 0.0]), ..Order::of(Move) }, false);
    for fighter in world.squads[world.squad_place(squads[1]).unwrap()].fighters.clone() {
        world.kill(&database, fighter, None);
    }
    put(&mut world, squads[0], &[[-1000.0, -1000.0, 0.0], [-1020.0, -980.0, 0.0]]);
    put(&mut world, squads[2], &[[-15.0, -70.0, 0.0], [-35.0, -50.0, 0.0]]);
    put(&mut world, squads[3], &[[-1000.0, 1000.0, 0.0], [-1020.0, 1020.0, 0.0]]);
    world.time = 2.0;
    turn(&mut world, &database, squads[3]);
    assert_eq!(plan(&world, squads[3]), going(Moving, Some([-15.0, 70.0]), 150.0, false, None));
    let looked =
        wing(1, squads.clone(), [3000.0, 0.0], (Some(1), None), (Some([0.0; 2]), true, false), (3.0, 0), (150.0, 2.0));
    assert_eq!(world.wings, [looked]);
}

#[test]
fn a_place_is_fixed_only_by_a_ship_moving_to_a_point_done_where_its_way_was_within_1_and_kept_for_its_own_wing() {
    let database = database();
    let mut world = world(&database);
    let mut pairs = Vec::new();
    for k in 0..3 {
        let y = 1000.0 * f64::from(k);
        let ship = spawn(&mut world, &database, "Frigate", 1, 0.0, y);
        let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, y - 200.0);
        world.order_move(&database, &[ship, squadron], [3000.0, y], MoveOptions::default());
        let place = world.place_of(ship).unwrap();
        (world.units[place].going, world.units[place].speed) = (true, 3.0);
        pairs.push((ship, squadron, place));
    }
    assert_eq!(
        pairs.iter().map(|&(ship, squadron, _)| [ship, squadron]).collect::<Vec<_>>(),
        [[1, 2], [5, 6], [9, 10]]
    );
    world.set_order(pairs[0].2, Order { point: Some([3000.0, 0.0]), ..Order::of(OrderKind::Guard) }, false);
    world.units[pairs[1].2].x = 2999.5;
    world.time = 2.0;
    for &(_, squadron, _) in &pairs {
        turn(&mut world, &database, squadron);
    }
    let (ship, squadron, at) = pairs[2];
    world.order_move(&database, &[ship, squadron], [3000.0, 2500.0], MoveOptions::default());
    (world.units[at].going, world.units[at].speed) = (true, 3.0);
    world.time = 4.0;
    turn(&mut world, &database, squadron);
    let route = |at: [f64; 2], wing| Some((at, false, Some(wing)));
    let routed = |at: [f64; 2], wing| (Move, None, Some(Moving), Some(at), Some(150.0), true, route(at, wing), None);
    assert_eq!(
        (plan(&world, 2), place(&world, 2)),
        (routed([-15.0, 0.0], 1), Some((1, 1, false, [0.0; 2], [0.0; 2], 0.0)))
    );
    assert_eq!(
        (plan(&world, 6), place(&world, 6)),
        (routed([0.0, 1000.0], 2), Some((2, 5, true, [-2999.5, -200.0], [0.0; 2], 0.5)))
    );
    assert_eq!(
        (plan(&world, 10), place(&world, 10)),
        (
            (Move, None, Some(Moving), Some([3000.0, 2300.0]), Some(120.0), false, None, None),
            Some((4, 9, true, [0.0, -200.0], [0.0; 2], 3_041.381_265_149_109_4))
        )
    );
}

#[test]
fn a_wing_follows_within_reach_not_at_it_looks_where_the_ship_heads_and_follows_at_the_ships_cruise() {
    let database = database();
    let mut world = world(&database);
    let mut pairs = Vec::new();
    for k in 0..3 {
        let y = 1000.0 * f64::from(k);
        let heading = if k == 1 { FRAC_PI_2 } else { 0.0 };
        let ship = world.spawn(&database, &database.object_type("Frigate").unwrap(), 1, [0.0, y, heading]).unwrap();
        let place = world.place_of(ship).unwrap();
        world.units[place].z = 0.0;
        let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, y - 200.0);
        world.order_move(&database, &[ship, squadron], [3000.0, y], MoveOptions::default());
        world.set_order(place, Order::of(Idle), false);
        (world.units[place].going, world.units[place].speed, world.units[place].heading) = (true, 3.0, heading);
        pairs.push((ship, squadron, place));
    }
    assert_eq!(
        pairs.iter().map(|&(ship, squadron, _)| [ship, squadron]).collect::<Vec<_>>(),
        [[1, 2], [5, 6], [9, 10]]
    );
    put(&mut world, 2, &[[135.0, 0.0, 0.0], [115.0, 20.0, 0.0]]);
    world.units[pairs[1].2].speed = 100.0;
    put(&mut world, 6, &[[0.0, 665.0, 0.0], [-20.0, 685.0, 0.0]]);
    world.wings[1].reached = true;
    world.units[pairs[2].2].cruise = 50.0;
    put(&mut world, 10, &[[-15.0, 2000.0, 0.0], [-35.0, 2020.0, 0.0]]);
    world.time = 2.0;
    for &(_, squadron, _) in &pairs {
        turn(&mut world, &database, squadron);
    }
    assert_eq!(world.units[pairs[1].2].hit_radius, 20.0);
    let looked = |id, squad, to: f64, escort, at: [f64; 2], follow| {
        wing(id, vec![squad], [3000.0, to], (Some(escort), None), (Some(at), follow, false), (3.0, 0), (150.0, 2.0))
    };
    let route = |at: [f64; 2], wing| Some((at, false, Some(wing)));
    let first = [-15.0, 0.0];
    assert_eq!(plan(&world, 2), (Move, None, Some(Moving), Some(first), Some(150.0), true, route(first, 1), None));
    let ahead = [-9.184_850_993_605_15e-16, 985.0];
    assert_eq!(plan(&world, 6), (Move, None, Some(Moving), Some(ahead), Some(150.0), true, route(ahead, 2), None));
    assert_eq!(plan(&world, 10), (Move, None, Some(Moving), Some([-15.0, 2000.0]), Some(50.0), false, None, None));
    assert_eq!(
        world.wings,
        [
            looked(1, 2, 0.0, 1, [0.0, 0.0], false),
            looked(2, 6, 1000.0, 5, [0.0, 1000.0], false),
            looked(3, 10, 2000.0, 9, [0.0, 2000.0], true),
        ]
    );
}

#[test]
fn a_squadron_come_where_it_waits_keeps_to_the_point_it_was_routed_to_as_the_ship_goes_on() {
    let database = database();
    let mut world = world(&database);
    let ship = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, -100.0, -200.0);
    world.order_move(&database, &[ship, squadron], [3000.0, 0.0], MoveOptions::default());
    let at = world.place_of(ship).unwrap();
    (world.units[at].going, world.units[at].speed) = (true, 3.0);
    let waiting = |at: Option<[f64; 2]>, reached, check, time| {
        wing(1, vec![2], [3000.0, 0.0], (Some(1), None), (at, false, reached), (check, 0), (150.0, time))
    };
    world.time = 0.5;
    turn(&mut world, &database, squadron);
    let about = |at: [f64; 2]| Some(at);
    let mut first = going(Idling, None, 150.0, false, Some([-100.0, -200.0]));
    first.7 = about([-80.0, -140.0]);
    assert_eq!(plan(&world, squadron), first);
    assert_eq!(world.wings, [waiting(Some([0.0, 0.0]), true, 1.066_666_666_666_666_7, 0.5)]);
    put(&mut world, squadron, &[[-2000.0, -2000.0, 0.0], [-2020.0, -1980.0, 0.0]]);
    world.units[at].x = 150.0;
    world.time = 2.0;
    turn(&mut world, &database, squadron);
    let mut routed = going(Moving, Some([55.0, -190.0]), 150.0, true, Some([55.0, -190.0]));
    routed.7 = about([-80.0, -140.0]);
    assert_eq!(plan(&world, squadron), routed);
    assert_eq!(world.wings, [waiting(Some([150.0, 0.0]), false, 3.0, 2.0)]);
    put(&mut world, squadron, &[[55.0, -190.0, 0.0], [-120.0, -180.0, 0.0]]);
    world.units[at].x = 300.0;
    world.time = 2.1;
    turn(&mut world, &database, squadron);
    let mut there = going(Idling, Some([60.0, -180.0]), 150.0, false, Some([60.0, -180.0]));
    there.7 = about([40.0, -140.0]);
    assert_eq!(plan(&world, squadron), there);
    assert_eq!(world.wings, [waiting(Some([150.0, 0.0]), true, 3.0, 2.1)]);
    assert_eq!(place(&world, squadron), Some((1, 1, true, [-100.0, -200.0], [0.0; 2], 3000.0)));
}

#[test]
fn escorting_on_an_attack_move_a_squadron_whose_target_is_gone_takes_no_enemy_from_its_dogfight_cell() {
    let database = database();
    let mut world = world(&database);
    let ship = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -200.0);
    let gone = spawn(&mut world, &database, "Frigate", 2, 0.0, -600.0);
    let enemy =
        world.spawn(&database, &database.object_type("Wing_Squadron").unwrap(), 2, [200.0, -200.0, PI]).unwrap();
    let attack_move = MoveOptions { attack_move: true, ..MoveOptions::default() };
    world.order_move(&database, &[ship, squadron], [3000.0, 0.0], attack_move);
    let at = world.place_of(ship).unwrap();
    (world.units[at].going, world.units[at].speed) = (true, 3.0);
    let (ours, theirs) = (world.squad_place(squadron).unwrap(), world.squad_place(enemy).unwrap());
    world.squads[ours].target = Some(gone);
    world.kill(&database, gone, None);
    let key = world.dog_choose(0.0, -200.0);
    world.dog_join(ours, key);
    world.dog_join(theirs, key);
    assert_eq!(([ship, squadron, gone, enemy], key, world.dog_enemy(ours)), ([1, 2, 5, 6], 200_753.0, Some(6)));
    world.time = 0.5;
    turn(&mut world, &database, squadron);
    let mut kept = going(Idling, None, 150.0, false, Some([0.0, -200.0]));
    (kept.0, kept.7) = (OrderKind::AttackMove, Some([40.0, -140.0]));
    let squad = &world.squads[ours];
    assert_eq!((plan(&world, squadron), squad.target, squad.plan.fire_target), (kept, None, None));
}

#[test]
fn a_ship_on_an_attack_is_escorted_from_the_spot_it_was_told_to_stop_at_only_where_its_attack_has_one() {
    let database = database();
    for (offset, expected) in [(None, [-15.0, 2000.0]), (Some([0.0, -300.0]), [485.0, 2500.0])] {
        let mut world = world(&database);
        let enemy = spawn(&mut world, &database, "Frigate", 2, 0.0, 9000.0);
        let ship = spawn(&mut world, &database, "Frigate", 1, 0.0, 2000.0);
        let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 1800.0);
        world.order_move(&database, &[ship, squadron], [3000.0, 2000.0], MoveOptions::default());
        let at = world.place_of(ship).unwrap();
        world.set_order(at, Order { target: Some(enemy), offset, ..Order::of(OrderKind::Attack) }, false);
        world.paths.set_slot(u64::from(ship), [500.0, 2500.0]);
        (world.units[at].going, world.units[at].speed, world.units[at].cruise) = (true, 3.0, 50.0);
        put(&mut world, squadron, &[[-15.0, 2000.0, 0.0], [-35.0, 2020.0, 0.0]]);
        world.time = 2.0;
        turn(&mut world, &database, squadron);
        assert_eq!(plan(&world, squadron), going(Moving, Some(expected), 50.0, false, None), "{offset:?}");
        let place = world.squad_place(squadron).unwrap();
        assert_eq!(world.squads[place].plan.escort_at, expected, "{offset:?}");
    }
}
