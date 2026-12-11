//! A squadron's turn at its edges, on the database of `squads_turn`: the hardpoint it aims at and keeps (and the one
//! its attack was ordered at while that lives), squadrons
//! in one dogfight cell, an idle cell found afresh, the dogfight and idle grids at the map's edges and on ties, its
//! routes' ends and ways, a chase's route started afresh, and a home moved. Every value expected is the reference's
//! own: its `World`'s `updateSquad`, `dogChoose` and `dogJoin` on the same units.

use crate::moving::{attack, moving_to, unit, world};
use crate::squads_turn::{about, chase, database, move_unit, route, set_on, ship, squadron, turn};
use space::{About, Order, OrderKind, RouteKey, SquadronMode, World};

use SquadronMode::{Combat, Idle, Move};

#[test]
fn a_squadron_aims_at_the_nearest_live_hardpoint_of_a_unit_whose_hardpoints_carry_its_health_and_keeps_it() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let cruiser = |world: &mut World, x: f64, locals: [[f64; 3]; 2]| {
        let place = unit(world, &database, "Cruiser", 2, [x, 0.0, 0.0]);
        world.units[place].seen_by = 3;
        for (hardpoint, local) in world.units[place].hardpoints.iter_mut().zip(locals) {
            hardpoint.local = local;
        }
        place
    };
    let first = cruiser(&mut world, 250.0, [[60.0, 40.0, 5.0], [-60.0, -40.0, 0.0]]);
    let aimed = |world: &World| {
        let plan = &world.squads[wing].plan;
        (plan.aim_hp, plan.pick, plan.aim)
    };
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    let unit = &world.units[first];
    assert_eq!((unit.id, unit.hardpoints_driven, world.squads[wing].plan.mode), (5, true, Some(Move)));
    let nearest = (Some((5, 1)), Some((5, Some(1))), Some([190.0, -40.0, 0.0]));
    assert_eq!(aimed(&world), nearest);
    move_unit(&mut world, 2, 400.0, 100.0);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), nearest);
    world.units[first].hardpoints[1].alive = false;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), (Some((5, 0)), Some((5, Some(0))), Some([310.0, 40.0, 5.0])));
    let second = cruiser(&mut world, -250.0, [[-60.0, 40.0, 0.0], [60.0, -40.0, 0.0]]);
    move_unit(&mut world, 2, 0.0, 0.0);
    world.units[first].hardpoints[1].alive = true;
    world.set_squad_order(wing, attack(world.units[second].id), false);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), (Some((6, 1)), Some((6, Some(1))), Some([-190.0, -40.0, 0.0])));
    // Its attack ordered at a hardpoint, it aims at that one while it lives, and at the one it picked once it falls.
    world.set_squad_order(wing, Order { hardpoint: Some((6, 0)), ..attack(6) }, false);
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), (Some((6, 0)), Some((6, Some(1))), Some([-310.0, 40.0, 0.0])));
    world.units[second].hardpoints[0].alive = false;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(aimed(&world), (Some((6, 1)), Some((6, Some(1))), Some([-190.0, -40.0, 0.0])));
}

#[test]
fn squadrons_in_the_same_dogfight_cell_fight_there_however_far_apart() {
    let database = database();
    let mut world = world(&database);
    let ours = squadron(&mut world, &database, "Wing_Squadron", 1, [-19_950.0, -19_950.0, 0.0]);
    let theirs = squadron(&mut world, &database, "Wing_Squadron", 2, [-19_650.0, -19_950.0, 0.0]);
    for fighter in world.squads[theirs].fighters.clone() {
        let place = world.place_of(fighter).unwrap();
        world.units[place].seen_by = 3;
    }
    for place in [ours, theirs] {
        world.dog_join(place, 0.0);
    }
    (world.squads[ours].target, world.squads[ours].scan_timer) = (Some(world.squads[theirs].id), 5.0);
    turn(&mut world, &database, ours, 0.1);
    let fights = (OrderKind::Idle, None, true, Some(5), None, Some(Combat), [false; 3]);
    let plan = &world.squads[ours].plan;
    assert_eq!((set_on(&world, ours), plan.dog_key, plan.aim), (fights, 0.0, Some([-19_650.0, -19_950.0, 0.0])));
}

#[test]
fn a_squadron_idle_again_finds_its_cell_afresh_where_another_took_it_meanwhile() {
    let database = database();
    let mut world = world(&database);
    let first = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    turn(&mut world, &database, first, 0.1);
    world.set_squad_order(first, moving_to(1000.0, 0.0), false);
    turn(&mut world, &database, first, 0.1);
    let second = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    turn(&mut world, &database, second, 0.1);
    assert_eq!(world.squads[first].plan.mode, Some(Move));
    assert_eq!(
        (about(&world, first).0, about(&world, second).0),
        (Some(([-20.0, -20.0], true)), Some(([-20.0, -20.0], true)))
    );
    world.set_squad_order(first, moving_to(0.0, 0.0), false);
    turn(&mut world, &database, first, 0.1);
    assert_eq!(world.squads[first].plan.mode, Some(Idle));
    assert_eq!(about(&world, first), (Some(([100.0, -20.0], true)), Some([0.0, 0.0])));
}

#[test]
fn the_dogfight_and_idle_grids_hold_at_the_map_s_edges_and_on_ties() {
    let database = database();
    let mut world = world(&database);
    assert_eq!((world.dog_choose(-19_600.0, -19_800.0), world.dog_choose(0.0, 20_050.0)), (0.0, 405_553.0));
    let first = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    world.dog_join(first, 4098.0);
    assert_eq!(world.dog_choose(-19_500.0, -19_500.0), 4096.0);
    world.dog_join(first, 0.0);
    let id = world.squads[first].id;
    assert_eq!(
        (world.squads[first].plan.dog_key, world.dog_cells.in_cell(4098.0), world.dog_cells.in_cell(0.0)),
        (0.0, &[][..], &[id][..])
    );
    let points = [[0.0, 19_990.0], [0.0, 19_990.0], [19_990.0, 0.0], [19_990.0, 0.0], [50.0, -20_100.0]];
    let idle: Vec<usize> =
        points.iter().map(|&[x, y]| squadron(&mut world, &database, "Wing_Squadron", 1, [x, y, 0.0])).collect();
    for &place in &idle {
        turn(&mut world, &database, place, 0.1);
    }
    let cells: Vec<_> = idle.iter().map(|&place| about(&world, place).0).collect();
    let expected = [[-20.0, 19_900.0], [100.0, 19_900.0], [19_900.0, -20.0], [19_960.0, 100.0], [-20.0, -19_940.0]];
    assert_eq!(cells, expected.map(|at| Some((at, true))));
    let mut wide = crate::moving::world(&database);
    wide.max = [20_100.0; 2];
    assert_eq!((wide.dog_choose(20_050.0, 0.0), wide.dog_choose(20_090.0, 20_090.0)), (200_803.0, 405_603.0));
    let last = squadron(&mut wide, &database, "Wing_Squadron", 1, [0.0; 3]);
    wide.dog_join(last, 98.0 * 4096.0 + 50.0);
    assert_eq!((wide.squads[last].plan.dog_key, wide.dog_choose(0.0, 20_090.0)), (401_458.0, 401_458.0));
}

#[test]
fn a_route_to_a_point_moved_only_across_starts_afresh() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let lead = world.place_of(world.squads[wing].fighters[0]).unwrap();
    let unit = &mut world.units[lead];
    (unit.x, unit.y, unit.heading) = (0.0, 0.0, 0.0);
    world.squad_route(wing, lead, [500.0, 0.0], RouteKey::Chase(1));
    world.units[lead].x = 100.0;
    world.squad_route(wing, lead, [500.0, 0.0], RouteKey::Chase(1));
    assert_eq!(route(&world, wing), Some(([500.0, 0.0], [0.0, 0.0], [1.0, 0.0], false)));
    world.squad_route(wing, lead, [500.0, 300.0], RouteKey::Chase(1));
    assert_eq!(route(&world, wing), Some(([500.0, 300.0], [100.0, 0.0], [0.8, 0.6], false)));
}

#[test]
fn a_route_is_done_short_of_40_or_once_passed_within_a_thousandth_and_heads_the_fighter_s_way_from_its_point() {
    let database = database();
    let mut world = world(&database);
    let forty = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0, 0.0, 0.7]);
    world.set_squad_order(forty, moving_to(40.0, 0.0), false);
    turn(&mut world, &database, forty, 0.1);
    let plan = &world.squads[forty].plan;
    assert_eq!((plan.mode, route(&world, forty)), (Some(Move), Some(([40.0, 0.0], [0.0, 0.0], [1.0, 0.0], false))));
    let there = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0, 1000.0, 0.7]);
    world.set_squad_order(there, moving_to(0.0, 1000.0), false);
    turn(&mut world, &database, there, 0.1);
    let way = [0.764_842_187_284_488_5, 0.644_217_687_237_691];
    assert_eq!((world.squads[there].order.kind, world.squads[there].plan.mode), (OrderKind::Idle, Some(Idle)));
    assert_eq!(route(&world, there), Some(([0.0, 1000.0], [0.0, 1000.0], way, true)));
    let nearly = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0, 2000.0, 0.0]);
    world.set_squad_order(nearly, moving_to(500.0, 2000.0), false);
    turn(&mut world, &database, nearly, 0.1);
    let lead = world.squads[nearly].fighters[0];
    move_unit(&mut world, lead, 499.9995, 2000.0);
    turn(&mut world, &database, nearly, 0.1);
    assert_eq!((world.squads[nearly].order.kind, world.squads[nearly].plan.mode), (OrderKind::Idle, Some(Idle)));
    assert_eq!(route(&world, nearly), Some(([500.0, 2000.0], [0.0, 2000.0], [1.0, 0.0], true)));
}

#[test]
fn a_new_chase_or_a_chase_after_a_move_starts_its_route_afresh_at_the_same_point() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    ship(&mut world, &database, 2, 700.0, 0.0);
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(chase(&world, wing), Some((5, [700.0, 0.0], 1.0)));
    assert_eq!(route(&world, wing), Some(([700.0, 0.0], [0.0, 0.0], [1.0, 0.0], false)));
    world.calm_teams = vec![0];
    turn(&mut world, &database, wing, 0.1);
    world.calm_teams.clear();
    move_unit(&mut world, 2, 100.0, 0.0);
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!((world.squads[wing].target, chase(&world, wing)), (Some(5), Some((5, [700.0, 0.0], 1.0))));
    assert_eq!(route(&world, wing), Some(([700.0, 0.0], [100.0, 0.0], [1.0, 0.0], false)));
    let moving = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0, 3000.0, 0.0]);
    world.set_squad_order(moving, Order { point: Some([1000.0, 3000.0]), ..Order::of(OrderKind::AttackMove) }, false);
    turn(&mut world, &database, moving, 0.1);
    let lead = world.squads[moving].fighters[0];
    move_unit(&mut world, lead, 500.0, 3000.0);
    let target = ship(&mut world, &database, 2, 1000.0, 3000.0);
    world.squads[moving].scan_timer = 0.0;
    turn(&mut world, &database, moving, 0.1);
    assert_eq!((target, world.squads[moving].target, world.squads[moving].plan.mode), (10, Some(10), Some(Move)));
    assert_eq!(route(&world, moving), Some(([1000.0, 3000.0], [500.0, 3000.0], [1.0, 0.0], false)));
}

#[test]
fn an_idle_squadron_finds_its_cell_afresh_where_its_home_moves_only_up_or_down() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    move_unit(&mut world, 2, 0.0, 100.0);
    world.set_squad_order(wing, Order::of(OrderKind::Idle), false);
    world.squads[wing].scan_timer = 0.0;
    turn(&mut world, &database, wing, 0.1);
    assert_eq!(world.squads[wing].plan.home, Some([0.0, 100.0]));
    assert_eq!(about(&world, wing), (Some(([40.0, 100.0], true)), Some([0.0, 100.0])));
}

/// A count as a number.
fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap())
}

/// The centre of an idle cell on a map from the origin, a row's cells shifted half a cell where the row is odd.
fn idle_centre(row: usize, column: usize) -> [f64; 2] {
    let shift = if row % 2 == 1 { 60.0 } else { 0.0 };
    [float(column) * 120.0 + 60.0 + shift, float(row) * 120.0 + 60.0]
}

/// A map's rows and columns, the cell looked from and the cells left free.
type Layout = (usize, usize, [usize; 2], &'static [[usize; 2]]);

#[test]
fn an_idle_squadron_gives_up_on_its_64th_look_though_that_ends_a_ring_with_a_free_cell() {
    let database = database();
    let mut world = world(&database);
    let wing = squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3]);
    let others: Vec<usize> = (0..20).map(|_| squadron(&mut world, &database, "Wing_Squadron", 1, [0.0; 3])).collect();
    let layouts: [Layout; 3] =
        [(2, 9, [0, 3], &[[0, 8]]), (3, 7, [1, 1], &[[0, 6]]), (2, 9, [0, 3], &[[0, 8], [1, 4]])];
    let mut found = Vec::new();
    for (rows, columns, [row, column], free) in layouts {
        (world.min, world.max) = ([0.0; 2], [120.0 * float(columns), 120.0 * float(rows)]);
        let cells = (0..rows).flat_map(|row| (0..columns).map(move |column| [row, column]));
        let mut taking = others.iter();
        for [taken_row, taken_column] in cells.filter(|cell| !free.contains(cell)) {
            let plan = &mut world.squads[*taking.next().unwrap()].plan;
            plan.mode = Some(Idle);
            plan.about = Some(About { at: idle_centre(taken_row, taken_column), cell: true });
        }
        for &rest in taking {
            world.squads[rest].plan.about = None;
        }
        let about = world.idle_cell(wing, idle_centre(row, column));
        found.push((about.at, about.cell));
    }
    assert_eq!(found, [([420.0, 60.0], false), ([240.0, 180.0], false), ([600.0, 180.0], true)]);
}
