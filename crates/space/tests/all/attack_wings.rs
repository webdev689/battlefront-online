//! Squadrons on an attack in wings: wings sent at targets standing at one point join only where the target is the
//! same; and a squadron escorting a ship on an attack keeps what it fires on in passing, and lets go a target of its own
//! that has come over to its side. Every value expected is the reference's own: its `orders.js` (`orderAttack`,
//! `mergeWings`) and `sim.js` (`updateSquad`) on the same units.

use space::{OrderKind, World};

use crate::attack_spots::database;
use crate::moving::world;
use crate::orders::spawn;
use crate::orders_wings::put;

/// A wing: its number, its squadrons, the target they attack and the ship they escort.
type Wing = (u32, Vec<u32>, Option<u32>, Option<u32>);

fn wings(world: &World) -> Vec<Wing> {
    world.wings.iter().map(|wing| (wing.id, wing.squads.clone(), wing.target, wing.escort)).collect()
}

/// A squadron's two fighters, the second 20 back and 20 to the side of the first, at no height.
fn pair(world: &mut World, squad: u32, [x, y]: [f64; 2]) {
    put(world, squad, &[[x, y, 0.0], [x - 20.0, y + 20.0, 0.0]]);
}

#[test]
fn wings_sent_at_targets_standing_at_one_point_join_only_where_the_target_is_the_same() {
    let database = database("");
    let mut world = world(&database);
    let marks = [0, 1].map(|_| spawn(&mut world, &database, "Mark", 2, 3000.0, 0.0));
    let squads = [0.0, 30.0, 60.0].map(|y| spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, y));
    for (&squad, y) in squads.iter().zip([0.0, 30.0, 60.0]) {
        pair(&mut world, squad, [0.0, y]);
    }
    world.file_solids(&database);
    for (squad, mark) in squads.into_iter().zip([marks[0], marks[0], marks[1]]) {
        world.order_attack(&database, &[squad], mark, None, 0);
    }
    let made = [(1, vec![3], Some(1), None), (2, vec![6], Some(1), None), (3, vec![9], Some(2), None)];
    assert_eq!((marks, squads, wings(&world)), ([1, 2], [3, 6, 9], made.to_vec()));
    world.merge_wings(&database);
    assert_eq!(wings(&world), [(1, vec![3, 6], Some(1), None), (3, vec![9], Some(2), None)]);
}

#[test]
fn an_escort_on_an_attack_keeps_what_it_fires_on_in_passing_and_lets_go_a_target_come_over_to_its_side() {
    for fired in [false, true] {
        let database = database("");
        let mut world = world(&database);
        let mark = spawn(&mut world, &database, "Mark", 2, 0.0, 6000.0);
        let other = spawn(&mut world, &database, "Mark", 2, 200.0, 0.0);
        let raider = spawn(&mut world, &database, "Raider", 1, 0.0, 0.0);
        let squad = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -100.0);
        pair(&mut world, squad, [0.0, -100.0]);
        world.file_solids(&database);
        world.order_attack(&database, &[raider, squad], mark, None, 0);
        let place = world.squad_place(squad).unwrap();
        if fired {
            world.squads[place].plan.fire_target = Some(other);
        } else {
            world.squads[place].target = Some(other);
            let at = world.place_of(other).unwrap();
            world.units[at].player = 3;
        }
        world.squads[place].scan_timer = 1.0;
        world.update_squad(&database, place, 0.1);
        let squad_now = &world.squads[place];
        let turned = (squad_now.target, squad_now.plan.fire_target, squad_now.order.kind, squad_now.order.target);
        assert_eq!([mark, other, raider, squad], [1, 2, 3, 4]);
        assert_eq!(wings(&world), [(1, vec![4], Some(1), Some(3))], "{fired}");
        let fires_on = if fired { other } else { mark };
        assert_eq!(turned, (None, Some(fires_on), OrderKind::Attack, Some(mark)), "{fired}");
    }
}
