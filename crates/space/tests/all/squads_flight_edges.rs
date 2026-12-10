//! Squadrons in flight at their edges, on the database of `squads_flight`: tailing at a follow distance's very edge
//! and within it, slowed, and with none; a pairing's lock at its very time; the units fighters steer round by their
//! layers as written, their greater reach and the pad; a fighter and a fire target that die after the units' turns;
//! braking onto a route by a type's deceleration; and a squadron closing on an empty one decided whole. Every value
//! expected is the reference's own, on the same units.

use std::f64::consts::PI;

use crate::moving::{attack, moving_to, world};
use crate::squads_flight::{asked, database, kept, state, turn, turn_between};
use crate::squads_turn::squadron;
use space::{Order, SquadronMode, World};

/// Puts a fighter at a place on the plane, 50 up, level, heading the way given.
fn put(world: &mut World, id: u32, x: f64, y: f64, heading: f64) {
    let place = world.place_of(id).unwrap();
    let unit = &mut world.units[place];
    (unit.x, unit.y, unit.z, unit.heading, unit.pitch) = (x, y, 50.0, heading, 0.0);
}

#[test]
fn a_fighter_tails_at_the_other_s_speed_out_to_its_follow_distance_and_its_pairing_ends_at_its_very_time() {
    let database = database();
    let mut world = world(&database);
    let first = squadron(&mut world, &database, "Mixed_Squadron", 1, [0.0; 3]);
    let second = squadron(&mut world, &database, "Dart_Squadron", 2, [250.0, 0.0, PI]);
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    world.set_squad_order(first, attack(4), false);
    world.set_squad_order(second, attack(1), false);
    for _ in 0..3 {
        turn(&mut world, &database);
    }
    let paired = |partner: Option<u32>, lock: f64, fire_at: u32| (partner, lock, true, Some(fire_at), None, None, 0.0);
    let all = |world: &World| [2, 3, 5, 6].map(|id| kept(world, id));
    assert_eq!(
        all(&world),
        [paired(Some(5), 10.3, 4), paired(Some(6), 10.3, 4), paired(None, 10.3, 1), paired(None, 10.3, 1)]
    );
    // The Dart exactly its follow distance off the one it tails, the Wasp, which has none, 5 off: both at the
    // other's speed.
    put(&mut world, 2, 100.0, 0.0, 0.0);
    put(&mut world, 5, 250.0, 0.0, PI);
    put(&mut world, 3, 100.0, 100.0, 0.0);
    put(&mut world, 6, 105.0, 100.0, PI);
    turn(&mut world, &database);
    let tail =
        |x: f64, y: f64, want: f64, leads: bool| Some(([x, y], Some(50.0), 50.0, want, Some(60.0), 1.0, true, leads));
    assert_eq!(asked(&world, 2), tail(250.0, 0.0, 138.0, true));
    assert_eq!(asked(&world, 3), tail(105.0, 100.0, 116.262_717_789_553_34, false));
    // Within it, at its least speed, slowed as it is.
    let dart = world.place_of(2).unwrap();
    world.units[dart].mods.speed = 0.5;
    put(&mut world, 2, 100.0, 0.0, 0.0);
    put(&mut world, 5, 200.0, 0.0, PI);
    turn(&mut world, &database);
    assert_eq!(asked(&world, 2), Some(([200.0, 0.0], Some(50.0), 50.0, 30.0, Some(30.0), 1.0, true, true)));
    world.units[dart].mods.speed = 1.0;
    // At the lock's very time the first squadron's fighters, the others behind them, take up none and are taken.
    let lock = state(&world, 2).lock;
    put(&mut world, 2, 100.0, 0.0, PI);
    put(&mut world, 5, 200.0, 0.0, PI);
    put(&mut world, 3, 100.0, 100.0, PI);
    put(&mut world, 6, 200.0, 100.0, PI);
    turn_between(&mut world, &database, lock, |_| {});
    assert_eq!(
        all(&world),
        [paired(None, 20.3, 4), paired(None, 20.3, 4), paired(Some(2), 20.3, 1), paired(Some(3), 20.3, 1)]
    );
    assert_eq!(
        [2, 3, 5, 6].map(|id| asked(&world, id)),
        [
            Some(([200.0, 200.0], None, 59.0, 150.0, Some(60.0), 1.0, true, true)),
            Some((
                [65.894_274_372_521_3, -29.999_999_999_999_996],
                None,
                46.0,
                91.199_999_999_999_99,
                Some(60.0),
                1.0,
                true,
                false
            )),
            tail(100.0, 0.0, 60.0, true),
            tail(100.0, 100.0, 60.0, false)
        ]
    );
}

#[test]
fn a_ship_is_steered_round_by_any_of_its_layers_however_written_and_filed_by_its_greater_reach_and_the_pad() {
    let database = database();
    let mut world = world(&database);
    let units = [
        ("Picket", 1, [1190.0, 1190.0], Some((10.0, 100.0))),
        ("Tender", 2, [5000.0, 5000.0], None),
        ("Hulk", 1, [-5000.0, 5000.0], None),
        ("Pylon", 2, [5000.0, -5000.0], Some((0.0, 0.0))),
        ("Pylon", 1, [-5000.0, -5000.0], None),
    ];
    for (name, player, [x, y], reach) in units {
        let kind = database.object_type(name).unwrap();
        let id = world.spawn(&database, &kind, player, [x, y, 0.0]).unwrap();
        let place = world.place_of(id).unwrap();
        let unit = &mut world.units[place];
        if let Some((radius, hit_radius)) = reach {
            (unit.radius, unit.hit_radius) = (radius, hit_radius);
        }
    }
    turn(&mut world, &database);
    let obstacles: Vec<u32> = world.obstacles.iter().map(|&place| world.units[place].id).collect();
    assert_eq!(obstacles, [1, 2, 3, 4, 5]);
    let filed = |[x, y]: [f64; 2]| world.probe_grid.filed(x, y).to_vec();
    let cells = [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0], [0.0, 2.0], [2.0, 0.0], [-1.0, 1.0]];
    assert_eq!(cells.map(filed), [vec![0], vec![0], vec![0], vec![0], vec![], vec![], vec![]]);
    let cells = [[4.0, 4.0], [-5.0, 4.0], [4.0, -5.0], [-5.0, -5.0], [-6.0, -5.0]];
    assert_eq!(cells.map(filed), [vec![1], vec![2], vec![], vec![4], vec![]]);
}

#[test]
fn a_fighter_dead_after_the_units_turns_takes_up_no_one_and_a_fire_target_dead_by_then_is_not_fired_at() {
    let database = database();
    let mut world = world(&database);
    let first = squadron(&mut world, &database, "Dart_Squadron", 1, [0.0; 3]);
    let second = squadron(&mut world, &database, "Dart_Squadron", 2, [250.0, 0.0, PI]);
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    world.set_squad_order(first, attack(4), false);
    world.set_squad_order(second, attack(1), false);
    turn(&mut world, &database);
    turn(&mut world, &database);
    let at = world.time + 0.1;
    turn_between(&mut world, &database, at, |world| world.kill(&database, 3, None));
    let kept_by = |partner: Option<u32>, lock: f64, fire_at: u32| (partner, lock, true, Some(fire_at), None, None, 0.0);
    assert_eq!(
        [2, 5, 6].map(|id| kept(&world, id)),
        [kept_by(Some(5), 10.3, 4), kept_by(None, 10.3, 1), kept_by(None, 0.0, 1)]
    );

    let mut world = crate::moving::world(&database);
    let squad = squadron(&mut world, &database, "Dart_Squadron", 1, [0.0; 3]);
    let kind = database.object_type("Cruiser").unwrap();
    let ship = world.spawn(&database, &kind, 2, [400.0, 100.0, 0.0]).unwrap();
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    world.set_squad_order(squad, moving_to(3000.0, 0.0), false);
    for _ in 0..3 {
        turn(&mut world, &database);
    }
    let firing = |fire_at: Option<u32>| (None, 0.0, false, fire_at, None, None, 0.0);
    assert_eq!(
        (world.squads[squad].plan.fire_target, world.squads[squad].plan.mode),
        (Some(ship), Some(SquadronMode::Move))
    );
    assert_eq!([2, 3].map(|id| kept(&world, id)), [firing(Some(ship)); 2]);
    let at = world.time + 0.1;
    turn_between(&mut world, &database, at, |world| world.kill(&database, ship, None));
    assert_eq!(world.squads[squad].plan.fire_target, None);
    assert_eq!([2, 3].map(|id| kept(&world, id)), [firing(None); 2]);
}

#[test]
fn a_fighter_off_to_the_side_of_its_route_brakes_onto_it_by_its_type_s_deceleration_at_its_own_speed() {
    let database = database();
    // Slowed by half, a fifth of the way 20 off where braking does not bind, and at four tenths 300 off where it does.
    let cases = [
        (20.0, 0.2, [58.678_976_338_631_91, 17.250_509_638_521_375], 18.000_068_053_948_645),
        (-300.0, 0.4, [58.671_415_646_494_07, -292.089_495_725_640_86], 67.069_289_941_885_64),
    ];
    for (off, pace, goal, want) in cases {
        let mut world = world(&database);
        let squad = squadron(&mut world, &database, "Skiff_Squadron", 1, [0.0; 3]);
        world.set_squad_order(squad, Order { pace: Some(pace), ..moving_to(3000.0, 0.0) }, false);
        turn(&mut world, &database);
        let place = world.place_of(2).unwrap();
        world.units[place].mods.speed = 0.5;
        world.units[place].y += off;
        turn(&mut world, &database);
        assert_eq!(asked(&world, 2), Some((goal, None, 59.0, want, None, 1.0, true, true)));
    }
}

#[test]
fn a_squadron_closing_on_an_empty_one_out_of_formation_is_decided_whole_at_its_own_height() {
    let database = database();
    let mut world = world(&database);
    let squad = squadron(&mut world, &database, "Lancer_Squadron", 1, [0.0; 3]);
    let hollow = squadron(&mut world, &database, "Hollow_Squadron", 2, [1500.0, 0.0, 0.0]);
    let id = world.squads[hollow].id;
    world.set_squad_order(squad, attack(id), false);
    turn(&mut world, &database);
    turn(&mut world, &database);
    let plan = &world.squads[squad].plan;
    assert_eq!((plan.approach, plan.mode, plan.dog_key), (true, Some(SquadronMode::Combat), -1.0));
    assert_eq!(
        [2, 3].map(|id| asked(&world, id)),
        [
            Some(([1500.0, 0.0], None, 59.0, 150.0, Some(60.0), 1.0, true, true)),
            Some(([1500.0, 0.0], None, 46.0, 150.0, Some(60.0), 1.0, true, false))
        ]
    );
}
