//! Forces looked at again at their edges, and attacks ordered at a reach: a force set off a hair after the frame it is
//! looked at, by rounding, is looked at all the same, and the spots it moves its ships to are not yet reached; one
//! whose target has died but is not yet let go is not; one with a ship at its very reach is left as it is; one whose
//! squadron target is set on a ship of it that has died is. An attack ordered at a reach closes to it from the
//! hardpoint it aims at while that lives and is of its target, else to it past the target's hit radius. Every value
//! expected is the reference's own: its `orders.js` and `updateShip` on the same units and times.

use xml::Database;

use space::{Order, OrderKind, World};

use crate::attack_spots::database;
use crate::moving::world;
use crate::orders::spawn;

use OrderKind::Attack;

/// A force: its number, its ships, until when they set off and how many times their spots were worked out again.
type Force = (u32, Vec<u32>, f64, u32);

/// A ship's attack: its offset, pace, when its layer meets the target and sets off, and whether it has reached it.
type Sent = (Option<[f64; 2]>, Option<f64>, Option<f64>, Option<f64>, bool);

fn forces(world: &World) -> Vec<Force> {
    world.forces.iter().map(|force| (force.id, force.ships.clone(), force.stagger_end, force.replans)).collect()
}

fn attacks(world: &World, ids: &[u32]) -> Vec<Sent> {
    ids.iter()
        .map(|&id| {
            let order = world.unit(id).unwrap().order;
            (order.offset, order.pace, order.meet_at, order.start_at, order.reached)
        })
        .collect()
}

fn sent(world: &mut World, database: &Database, ships: &[u32], target: u32) {
    world.file_solids(database);
    world.order_attack(database, ships, target, None, 0);
}

/// The forces looked at again at a time, the units in ships' way filed first, as the step does.
fn recheck(world: &mut World, database: &Database, time: f64) {
    world.time = time;
    world.file_solids(database);
    world.recheck_forces(database);
}

fn place(world: &World, id: u32) -> usize {
    world.place_of(id).unwrap()
}

#[test]
fn a_force_set_off_a_hair_after_its_frame_by_rounding_is_looked_at_and_its_ships_have_not_reached_their_new_spots() {
    let database = database("");
    let mut world = world(&database);
    world.time = 7.0 / 30.0;
    let mark = spawn(&mut world, &database, "Mark", 2, 3000.0, 0.0);
    let ships =
        [spawn(&mut world, &database, "Raider", 1, 0.0, 0.0), spawn(&mut world, &database, "Raider", 1, 0.0, 200.0)];
    sent(&mut world, &database, &ships, mark);
    assert_eq!(forces(&world), [(1, vec![2, 3], 0.366_666_666_666_666_7, 0)]);
    let at = place(&world, mark);
    world.units[at].x = 9000.0;
    for id in ships {
        let at = place(&world, id);
        world.units[at].order.reached = true;
    }
    recheck(&mut world, &database, 11.0 / 30.0);
    assert_eq!(forces(&world), [(1, vec![2, 3], 0.5, 1)]);
    assert_eq!(
        attacks(&world, &ships),
        [
            (
                Some([-377.114_384_030_534, -25.860_033_976_605_01]),
                Some(1.0),
                Some(71.866_666_666_666_66),
                Some(0.366_666_666_666_666_64),
                false
            ),
            (
                Some([-366.168_279_305_431_5, 93.833_849_065_778_67]),
                Some(1.0),
                Some(71.866_666_666_666_66),
                Some(0.433_333_333_333_333_3),
                false
            ),
        ]
    );
}

#[test]
fn a_force_whose_target_has_died_but_is_not_yet_let_go_is_not_looked_at_again() {
    for squadron in [false, true] {
        let database = database("");
        let mut world = world(&database);
        let target = if squadron {
            spawn(&mut world, &database, "Wing_Squadron", 2, 3000.0, 0.0)
        } else {
            spawn(&mut world, &database, "Mark", 2, 3000.0, 0.0)
        };
        let fighters = world.squad(target).map(|squad| squad.fighters.clone()).unwrap_or_default();
        for &fighter in &fighters {
            let at = place(&world, fighter);
            world.units[at].speed = 0.0;
        }
        let first = 2 + 2 * u32::from(squadron);
        let ships = [
            spawn(&mut world, &database, "Raider", 1, 0.0, 0.0),
            spawn(&mut world, &database, "Raider", 1, 0.0, 200.0),
        ];
        assert_eq!(ships, [first, first + 1]);
        sent(&mut world, &database, &ships, target);
        let set_off = (1, vec![first, first + 1], 0.133_333_333_333_333_33, 0);
        assert_eq!(forces(&world), std::slice::from_ref(&set_off));
        if squadron {
            let at = world.squad_place(target).unwrap();
            world.squads[at].dead = true;
            for fighter in fighters {
                let at = place(&world, fighter);
                world.units[at].x += 6000.0;
            }
        } else {
            world.kill(&database, target, None);
            let at = place(&world, target);
            world.units[at].x += 6000.0;
        }
        recheck(&mut world, &database, 11.0 / 30.0);
        assert_eq!(forces(&world), [set_off], "{squadron}");
        assert_eq!(
            attacks(&world, &ships),
            [
                (
                    Some([-377.595_685_702_550_3, -17.478_505_051_080_44]),
                    Some(0.996_521_028_659_130_2),
                    Some(21.5),
                    Some(0.0),
                    false
                ),
                (
                    Some([-363.994_057_206_492_47, 101.942_760_009_510_61]),
                    Some(1.0),
                    Some(21.5),
                    Some(0.066_666_666_666_666_67),
                    false
                ),
            ]
        );
    }
}

#[test]
fn a_ship_at_its_very_reach_of_its_target_is_left_where_it_stands() {
    let database = database("");
    let mut world = world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
    let ships = [spawn(&mut world, &database, "Raider", 1, 580.0, 0.0)];
    sent(&mut world, &database, &ships, mark);
    let unmoved = (Some([-420.0, 0.0]), None, Some(0.0), Some(0.0), false);
    assert_eq!(
        (forces(&world), attacks(&world, &ships)),
        (vec![(1, vec![2], 0.066_666_666_666_666_67, 0)], vec![unmoved])
    );
    recheck(&mut world, &database, 11.0 / 30.0);
    assert_eq!(
        (forces(&world), attacks(&world, &ships)),
        (vec![(1, vec![2], 0.066_666_666_666_666_67, 0)], vec![unmoved])
    );
}

#[test]
fn a_force_whose_squadron_target_is_set_on_a_ship_of_it_that_has_died_is_looked_at_again() {
    let database = database("");
    let mut world = world(&database);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 2, 2500.0, 1500.0);
    let ships =
        [spawn(&mut world, &database, "Raider", 1, 0.0, 0.0), spawn(&mut world, &database, "Raider", 1, 0.0, 300.0)];
    sent(&mut world, &database, &ships, squadron);
    let at = world.squad_place(squadron).unwrap();
    world.set_squad_order(at, Order { target: Some(ships[1]), ..Order::of(Attack) }, false);
    assert_eq!(
        (world.squads[at].target, forces(&world)),
        (Some(5), vec![(1, vec![4, 5], 0.133_333_333_333_333_33, 0)])
    );
    world.kill(&database, ships[1], None);
    for fighter in world.squads[at].fighters.clone() {
        let at = place(&world, fighter);
        world.units[at].x += 4000.0;
    }
    recheck(&mut world, &database, 11.0 / 30.0);
    assert_eq!(forces(&world), [(1, vec![4], 0.433_333_333_333_333_3, 1)]);
    assert_eq!(
        attacks(&world, &ships),
        [
            (
                Some([-368.319_871_972_566_03, -84.996_893_532_130_8]),
                Some(1.0),
                Some(0.366_666_666_666_666_64),
                Some(0.366_666_666_666_666_64),
                false
            ),
            (
                Some([-365.740_148_324_580_33, -95.488_972_680_167_99]),
                Some(0.949_867_029_975_279_5),
                Some(0.0),
                Some(0.0),
                false
            ),
        ]
    );
}

#[test]
fn an_attack_at_a_reach_closes_to_it_from_its_hardpoint_while_that_lives_and_is_of_its_target() {
    for (case, expected) in [("live", (false, 690.72)), ("dead", (true, 690.0)), ("another", (true, 690.0))] {
        let database = database("");
        let mut world = world(&database);
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        let other = spawn(&mut world, &database, "Mark", 2, 1000.0, 3000.0);
        let raider = spawn(&mut world, &database, "Raider", 1, 690.0, 0.0);
        let at = place(&world, raider);
        world.set_order(at, Order { target: Some(mark), reach: 300.0, ..Order::of(Attack) }, false);
        world.units[at].target = Some(mark);
        world.units[at].target_hp = Some((if case == "another" { other } else { mark }, 0));
        if case == "dead" {
            let marked = place(&world, mark);
            (world.units[marked].hardpoints[0].alive, world.units[marked].hardpoints[0].health) = (false, 0.0);
        }
        world.time += 0.1;
        world.file_solids(&database);
        world.update_ship(&database, at, 0.1);
        let unit = &world.units[at];
        assert_eq!((unit.order.reached, unit.x, unit.y), (expected.0, expected.1, 0.0), "{case}");
    }
}
