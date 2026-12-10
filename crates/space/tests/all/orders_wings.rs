//! Wings and escorts, on the orders tests' database: squadrons moved together made into wings that escort the nearest
//! ship; wings going the same way joined; a squadron keeping beside the ship its wing escorts, waiting for it, letting
//! it go when it stops short, and guarding what it was guarding before once there. Every value expected is the
//! reference's own: its `orders.js` (`orderMove`, `mergeWings`) and `sim.js` (`updateSquad`, `escortGoal`,
//! `escortOffset`, `escortSpeed`) on the same units and steps.

use space::{GroupWing, MoveOptions, Order, OrderKind, RouteKey, SquadronMode, World};
use xml::Database;

use crate::moving::world;
use crate::orders::{Given, database, order, spawn};

use OrderKind::{Guard, Idle, Move};
use SquadronMode::{Idle as Idling, Move as Moving};

/// A wing as the tests give it: its number, squadrons, order and point, the ship it escorts and the one it let go,
/// where it waits, whether it follows the ship and has reached where it waits, when it next looks, how many looks the
/// ship has been still, and its speed and when that was reckoned; no target.
pub(super) fn wing(
    id: u32,
    squads: Vec<u32>,
    to: [f64; 2],
    (escort, escorted): (Option<u32>, Option<u32>),
    (at, follow, reached): (Option<[f64; 2]>, bool, bool),
    (check, still): (f64, u32),
    (speed, speed_at): (f64, f64),
) -> GroupWing {
    GroupWing {
        id,
        squads,
        kind: Move,
        to,
        target: None,
        escort,
        escorted,
        check,
        follow,
        still,
        at,
        reached,
        speed,
        speed_at,
    }
}

/// The squadrons of each wing, by number.
pub(super) fn members(world: &World) -> Vec<(u32, Vec<u32>)> {
    world.wings.iter().map(|wing| (wing.id, wing.squads.clone())).collect()
}

/// A route: its point, whether it was set for the squadron's order, and the wing it was set for.
pub(super) type Route = Option<([f64; 2], bool, Option<u32>)>;

/// What a squadron's turn left it set on: its order and that order's target, its mode, goal, speed, whether it goes by
/// its route, the route, and where it keeps about.
pub(super) type Plan =
    (OrderKind, Option<u32>, Option<SquadronMode>, Option<[f64; 2]>, Option<f64>, bool, Route, Option<[f64; 2]>);

pub(super) fn plan(world: &World, id: u32) -> Plan {
    let squad = &world.squads[world.squad_place(id).unwrap()];
    let plan = &squad.plan;
    let route = plan.route.map(|route| {
        let wing = if let RouteKey::Wing(wing) = route.key { Some(wing) } else { None };
        (route.goal, route.key == RouteKey::Order(squad.order.id), wing)
    });
    let cruise = (!plan.cruise.is_nan()).then_some(plan.cruise);
    (
        squad.order.kind,
        squad.order.target,
        plan.mode,
        plan.goal_point(),
        cruise,
        plan.routed,
        route,
        plan.about.map(|about| about.at),
    )
}

/// A squadron's place beside its ship: its wing and ship, whether it is fixed, where it starts and ends, and its span.
pub(super) type Place = (u32, u32, bool, [f64; 2], [f64; 2], f64);

pub(super) fn place(world: &World, id: u32) -> Option<Place> {
    let plan = &world.squads[world.squad_place(id).unwrap()].plan;
    plan.escort_place.map(|place| (place.wing, place.ship, place.fixed, place.start, place.end, place.span))
}

pub(super) fn turn(world: &mut World, database: &Database, id: u32) {
    let place = world.squad_place(id).unwrap();
    world.update_squad(database, place, 0.1);
}

/// The first fighter of a squadron, by its place among the world's units.
pub(super) fn lead(world: &World, id: u32) -> usize {
    world.place_of(world.squads[world.squad_place(id).unwrap()].fighters[0]).unwrap()
}

/// Puts a squadron's fighters where given, each `[x, y, z]`.
pub(super) fn put(world: &mut World, id: u32, at: &[[f64; 3]]) {
    for (&fighter, &[x, y, z]) in world.squads[world.squad_place(id).unwrap()].fighters.clone().iter().zip(at) {
        let place = world.place_of(fighter).unwrap();
        (world.units[place].x, world.units[place].y, world.units[place].z) = (x, y, z);
    }
}

/// Moves each squadron alone to a point of its own.
fn each_to(world: &mut World, database: &Database, squads: &[u32], to: &[[f64; 2]]) {
    for (&squad, &at) in squads.iter().zip(to) {
        world.order_move(database, &[squad], at, MoveOptions::default());
    }
}

/// A squadron's two fighters, the second 20 back and 20 to the side of the first, at no height.
fn pair([x, y]: [f64; 2]) -> [[f64; 3]; 2] {
    [[x, y, 0.0], [x - 20.0, y + 20.0, 0.0]]
}

fn moved(point: [f64; 2], group: f64, wing: Option<u32>) -> Given {
    (Move, Some(point), None, Some(1.0), None, group, wing, None, None, 0)
}

#[test]
fn squadrons_moved_together_make_wings_of_those_near_at_one_pace_each_escorting_the_nearest_ship() {
    let database = database();
    let mut world = world(&database);
    let mut ids = vec![
        spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 0.0),
        spawn(&mut world, &database, "Wing_Squadron", 1, 50.0, 0.0),
        spawn(&mut world, &database, "Fast_Squadron", 1, 60.0, 0.0),
        spawn(&mut world, &database, "Wing_Squadron", 1, 3000.0, 0.0),
    ];
    ids.push(spawn(&mut world, &database, "Frigate", 1, 100.0, 100.0));
    ids.push(spawn(&mut world, &database, "Capital", 1, 2500.0, 0.0));
    assert_eq!(ids, [1, 4, 7, 10, 13, 14]);
    world.time = 10.0;
    world.order_move(&database, &ids, [1000.0, 0.0], MoveOptions::default());
    let made = |id, squads, escort, at, check| {
        wing(id, squads, [1000.0, 0.0], (Some(escort), None), (Some(at), false, false), (check, 0), (0.0, -1.0))
    };
    assert_eq!(
        world.wings,
        [
            made(1, vec![7], 13, [100.0, 100.0], 11.066_666_666_666_666),
            made(2, vec![4, 1], 13, [100.0, 100.0], 11.1),
            made(3, vec![10], 14, [2500.0, 0.0], 11.133_333_333_333_333),
        ]
    );
    let orders: Vec<Given> = ids[..4].iter().map(|&id| order(&world, id)).collect();
    assert_eq!(
        orders,
        [
            moved([600.0, 0.0], 6.0, Some(2)),
            moved([750.0, 0.0], 6.0, Some(2)),
            moved([928.0, 0.0], 6.0, Some(1)),
            moved([1100.0, 0.0], 6.0, Some(3)),
        ]
    );
}

#[test]
fn wings_going_the_same_way_with_their_leads_near_join_unless_one_has_orders_queued_or_another_ship() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Wing_Squadron", 1, 3000.0, 0.0);
    let third = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 30.0);
    let fourth = spawn(&mut world, &database, "Wing_Squadron", 1, 3000.0, 3000.0);
    world.order_move(&database, &[first, second], [1500.0, 0.0], MoveOptions::default());
    let made = |id, squads, check| {
        wing(id, squads, [1500.0, 0.0], (None, None), (None, false, false), (check, 0), (0.0, -1.0))
    };
    assert_eq!(world.wings, [made(1, vec![1], 1.066_666_666_666_666_7), made(2, vec![4], 1.1)]);
    world.merge_wings(&database);
    assert_eq!(members(&world), [(1, vec![1]), (2, vec![4])]);
    for id in world.squads[world.squad_place(second).unwrap()].fighters.clone() {
        let place = world.place_of(id).unwrap();
        world.units[place].x -= 2980.0;
    }
    world.merge_wings(&database);
    let speeds: Vec<f64> = world.wings.iter().map(|wing| wing.speed_at).collect();
    assert_eq!((members(&world), speeds), (vec![(1, vec![1, 4])], vec![-1.0]));
    assert_eq!(order(&world, first), moved([1428.0, 0.0], 2.0, Some(1)));
    assert_eq!(order(&world, second), moved([1600.0, 0.0], 2.0, Some(1)));
    world.order_move(&database, &[third], [1500.0, 0.0], MoveOptions::default());
    let place = world.squad_place(third).unwrap();
    world.squads[place].queue = vec![Order { point: Some([0.0, 0.0]), ..Order::of(Move) }];
    world.merge_wings(&database);
    assert_eq!(members(&world), [(1, vec![1, 4]), (3, vec![7])]);
    world.squads[place].queue.clear();
    world.merge_wings(&database);
    assert_eq!(members(&world), [(1, vec![1, 4, 7])]);
    assert_eq!(order(&world, third), moved([1500.0, 0.0], 1.0, Some(1)));
    world.order_move(&database, &[fourth], [1500.0, 0.0], MoveOptions::default());
    for id in world.squads[world.squad_place(fourth).unwrap()].fighters.clone() {
        let place = world.place_of(id).unwrap();
        (world.units[place].x, world.units[place].y) = (0.0, 60.0);
    }
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    world.wings.last_mut().unwrap().escort = Some(frigate);
    world.merge_wings(&database);
    let escorts: Vec<_> = world.wings.iter().map(|wing| (wing.id, wing.squads.clone(), wing.escort)).collect();
    assert_eq!(escorts, [(1, vec![1, 4, 7], None), (4, vec![10], Some(13))]);
    let fighters = world.squads[world.squad_place(first).unwrap()].fighters.clone();
    world.kill(&database, fighters[1], None);
    world.kill(&database, fighters[0], None);
    world.merge_wings(&database);
    assert_eq!(members(&world), [(1, vec![4, 7]), (4, vec![10])]);
    assert!(world.squads[world.squad_place(first).unwrap()].dead);
}

#[test]
fn an_escort_keeps_its_place_by_the_ship_follows_it_waits_for_it_and_lets_it_go_once_it_is_held_still() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, -100.0, -200.0);
    world.order_move(&database, &[frigate, squadron], [3000.0, 0.0], MoveOptions::default());
    let ship = world.place_of(frigate).unwrap();
    assert_eq!(
        order(&world, frigate),
        (Move, Some([3000.0, 0.0]), None, Some(1.0), Some(0.0), 2.0, None, None, None, 0)
    );
    assert_eq!(order(&world, squadron), moved([3000.0, 0.0], 2.0, Some(1)));
    let wing = |at, follow, reached, check, still, speed, speed_at| {
        // Three looks still, the ship is let go and where the wing waited forgotten.
        let (escort, escorted, at) = if still < 3 { (Some(1), None, Some(at)) } else { (None, Some(1), None) };
        wing(1, vec![2], [3000.0, 0.0], (escort, escorted), (at, follow, reached), (check, still), (speed, speed_at))
    };
    assert_eq!(world.wings, [wing([0.0, 0.0], false, false, 1.066_666_666_666_666_7, 0, 0.0, -1.0)]);
    (world.units[ship].going, world.units[ship].speed, world.units[ship].x) = (true, 3.0, 100.0);
    turn(&mut world, &database, squadron);
    let fixed = Some((1, 1, true, [-200.0, -200.0], [0.0, 0.0], 2900.0));
    let back = [-200.0, -200.0];
    let route = |at, ordered, wing| Some((at, ordered, wing));
    assert_eq!(
        (plan(&world, squadron), place(&world, squadron)),
        ((Move, None, Some(Moving), Some(back), Some(150.0), true, route(back, false, Some(1)), None), fixed)
    );
    assert_eq!(world.wings, [wing([0.0, 0.0], false, false, 1.066_666_666_666_666_7, 0, 150.0, 0.0)]);
    world.time = 2.0;
    turn(&mut world, &database, squadron);
    let ahead =
        (Move, None, Some(Moving), Some([2800.0, -200.0]), Some(120.0), false, route(back, false, Some(1)), None);
    assert_eq!((plan(&world, squadron), place(&world, squadron)), (ahead, fixed));
    assert_eq!(world.wings, [wing([0.0, 0.0], true, false, 3.0, 0, 150.0, 2.0)]);
    let fighter = lead(&world, squadron);
    (world.units[fighter].x, world.units[fighter].y) = (20.0, -190.0);
    (world.units[ship].x, world.time) = (600.0, 3.5);
    turn(&mut world, &database, squadron);
    let near = [-165.517_241_379_310_35, -165.517_241_379_310_35];
    let follows = (Move, None, Some(Moving), Some(near), Some(150.0), true, route(near, false, Some(1)), None);
    assert_eq!((plan(&world, squadron), place(&world, squadron)), (follows, fixed));
    assert_eq!(world.wings, [wing([0.0, 0.0], false, false, 4.5, 0, 150.0, 3.5)]);
    world.time = 3.6;
    turn(&mut world, &database, squadron);
    assert_eq!(plan(&world, squadron), follows);
    assert_eq!(world.wings, [wing([0.0, 0.0], false, false, 4.5, 0, 150.0, 3.6)]);
    (world.units[fighter].x, world.units[fighter].y, world.time) = (-2000.0, -2000.0, 5.0);
    turn(&mut world, &database, squadron);
    let waits =
        (Move, None, Some(Idling), Some(near), Some(150.0), false, route(near, false, Some(1)), Some([-200.0, -140.0]));
    assert_eq!(plan(&world, squadron), waits);
    assert_eq!(world.wings, [wing([0.0, 0.0], false, true, 6.0, 0, 150.0, 5.0)]);
    (world.units[fighter].x, world.units[fighter].y, world.time) = (500.0, -400.0, 5.1);
    turn(&mut world, &database, squadron);
    assert_eq!(plan(&world, squadron), waits);
    assert_eq!(world.wings, [wing([0.0, 0.0], false, true, 6.0, 0, 150.0, 5.1)]);
    (world.units[ship].x, world.time) = (2000.0, 6.5);
    turn(&mut world, &database, squadron);
    let on = [1_931.034_482_758_620_7, -68.965_517_241_379_3];
    let about = Some([-200.0, -140.0]);
    assert_eq!(
        plan(&world, squadron),
        (Move, None, Some(Moving), Some(on), Some(150.0), true, route(on, false, Some(1)), about)
    );
    assert_eq!(world.wings, [wing([2000.0, 0.0], false, false, 7.5, 0, 150.0, 6.5)]);
    (world.units[ship].x, world.units[ship].speed, world.time) = (2900.0, 0.5, 7.6);
    let short = [1_993.103_448_275_862, -6.896_551_724_137_936];
    let closing = (Move, None, Some(Moving), Some(short), Some(150.0), true, route(short, false, Some(1)), about);
    for (still, time, check) in [(1, 7.6, 8.6), (2, 8.7, 9.7)] {
        world.time = time;
        turn(&mut world, &database, squadron);
        assert_eq!(plan(&world, squadron), closing);
        assert_eq!(world.wings, [wing([2000.0, 0.0], false, false, check, still, 150.0, time)]);
    }
    world.time = 9.8;
    turn(&mut world, &database, squadron);
    let point = [3000.0, 0.0];
    assert_eq!(
        plan(&world, squadron),
        (Move, None, Some(Moving), Some(point), Some(150.0), true, route(point, true, None), about)
    );
    assert_eq!(world.wings, [wing([0.0, 0.0], false, false, 10.8, 3, 150.0, 9.8)]);
    (world.units[fighter].x, world.units[fighter].y) = (3100.0, -100.0);
    turn(&mut world, &database, squadron);
    let guards = (
        Guard,
        Some(1),
        Some(Idling),
        Some(point),
        Some(150.0),
        false,
        route(point, false, None),
        Some([2980.0, -20.0]),
    );
    assert_eq!(plan(&world, squadron), guards);
    assert_eq!(world.wings, [wing([0.0, 0.0], false, false, 10.8, 3, 150.0, 9.8)]);
    assert!(!world.squads[world.squad_place(squadron).unwrap()].alone);
}

#[test]
fn an_escort_lines_up_by_a_ship_going_to_no_point_and_is_let_go_by_one_that_stops_short_or_dies() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let first = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -200.0);
    let second = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 200.0);
    world.order_move(&database, &[frigate, first, second], [3000.0, 0.0], MoveOptions::default());
    let wing = |escort, escorted, at, check, speed, speed_at| {
        wing(1, vec![2, 5], [3000.0, 0.0], (escort, escorted), (at, false, false), (check, 0), (speed, speed_at))
    };
    assert_eq!(world.wings, [wing(Some(1), None, Some([0.0, 0.0]), 1.066_666_666_666_666_7, 0.0, -1.0)]);
    let ship = world.place_of(frigate).unwrap();
    world.set_order(ship, Order::of(Idle), false);
    turn(&mut world, &database, first);
    turn(&mut world, &database, second);
    let route = |at, ordered, wing| Some((at, ordered, wing));
    let lined = |at| (Move, None, Some(Moving), Some(at), Some(150.0), true, route(at, false, Some(1)), None);
    let loose = Some((1, 1, false, [0.0; 2], [0.0; 2], 0.0));
    assert_eq!((plan(&world, first), place(&world, first)), (lined([-15.0, -70.0]), loose));
    assert_eq!((plan(&world, second), place(&world, second)), (lined([-15.0, 70.0]), loose));
    (world.units[ship].going, world.time) = (false, 2.0);
    turn(&mut world, &database, first);
    let own = |at| (Move, None, Some(Moving), Some(at), Some(150.0), true, route(at, true, None), None);
    assert_eq!(plan(&world, first), own([3000.0, -72.0]));
    assert_eq!(world.wings, [wing(None, Some(1), None, 3.0, 150.0, 2.0)]);
    turn(&mut world, &database, second);
    assert_eq!(plan(&world, second), own([3000.0, 100.0]));
    world.kill(&database, frigate, None);
    let fighter = lead(&world, first);
    (world.units[fighter].x, world.units[fighter].y) = (3100.0, -100.0);
    turn(&mut world, &database, first);
    let idle = [3000.0, -72.0];
    let alone =
        (Idle, None, Some(Idling), Some(idle), Some(150.0), false, route(idle, false, None), Some([2980.0, -20.0]));
    assert_eq!(plan(&world, first), alone);
    assert!(world.squads[world.squad_place(first).unwrap()].alone);
}

#[test]
fn a_squadron_moved_with_the_ship_it_guards_guards_it_again_once_there() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -200.0);
    let place = world.squad_place(squadron).unwrap();
    world.set_squad_order(place, Order { target: Some(frigate), ..Order::of(Guard) }, false);
    let rush = MoveOptions { rush: true, ..MoveOptions::default() };
    world.order_move(&database, &[frigate, squadron], [800.0, 0.0], rush);
    assert_eq!(order(&world, squadron), (Move, Some([800.0, 0.0]), None, Some(1.0), None, 2.0, None, Some(1), None, 0));
    turn(&mut world, &database, squadron);
    let point = [800.0, 0.0];
    let route = |ordered| Some((point, ordered, None));
    assert_eq!(plan(&world, squadron), (Move, None, Some(Moving), Some(point), None, true, route(true), None));
    let fighter = lead(&world, squadron);
    (world.units[fighter].x, world.units[fighter].y) = (900.0, 100.0);
    turn(&mut world, &database, squadron);
    let guards = (Guard, Some(1), Some(Idling), Some(point), None, false, route(false), Some([820.0, -20.0]));
    assert_eq!(plan(&world, squadron), guards);
    assert!(!world.squads[place].alone);
}

#[test]
fn wings_join_only_going_to_the_same_point_on_the_same_order_a_point_of_no_number_counting_as_one() {
    let database = database();
    let mut world = world(&database);
    let squads: Vec<u32> =
        (0..5).map(|k| spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 30.0 * f64::from(k))).collect();
    each_to(&mut world, &database, &squads[..2], &[[1500.0, 0.0], [1500.0, 500.0]]);
    let attack_move = MoveOptions { attack_move: true, ..MoveOptions::default() };
    world.order_move(&database, &[squads[2]], [1500.0, 0.0], attack_move);
    each_to(&mut world, &database, &squads[3..], &[[f64::NAN; 2], [f64::NAN; 2]]);
    for (k, &squad) in (0..5).zip(&squads) {
        put(&mut world, squad, &pair([0.0, 30.0 * f64::from(k)]));
    }
    world.merge_wings(&database);
    assert_eq!(squads, [1, 4, 7, 10, 13]);
    assert_eq!(members(&world), [(1, vec![1]), (2, vec![4]), (3, vec![7]), (4, vec![10, 13])]);
}

#[test]
fn wings_join_by_their_squadrons_boxes_counting_the_fighters_radii_each_way_and_their_heights() {
    let database = database();
    let mut world = world(&database);
    let squads: Vec<u32> = (0..6).map(|_| spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 0.0)).collect();
    let to = [[1500.0, 0.0], [1500.0, 0.0], [0.0, 3000.0], [0.0, 3000.0], [3000.0, 3000.0], [3000.0, 3000.0]];
    each_to(&mut world, &database, &squads, &to);
    for (&squad, at) in squads.iter().zip([[0.0, 0.0], [150.0, 0.0], [0.0, 500.0], [0.0, 650.0], [0.0, 1000.0]]) {
        put(&mut world, squad, &pair(at));
    }
    put(&mut world, squads[5], &[[0.0, 1000.0, 200.0], [-20.0, 1020.0, 200.0]]);
    world.merge_wings(&database);
    let fighter = lead(&world, squads[0]);
    assert_eq!((squads.clone(), world.units[fighter].radius), (vec![1, 4, 7, 10, 13, 16], 30.0));
    assert_eq!(members(&world), [(1, vec![1, 4]), (3, vec![7, 10]), (5, vec![13]), (6, vec![16])]);
}

#[test]
fn a_leader_takes_into_its_wing_those_within_twice_its_box_each_way() {
    let database = database();
    let mut world = world(&database);
    let squads: Vec<u32> =
        (0..3).map(|k| spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 1000.0 * f64::from(k))).collect();
    put(&mut world, squads[0], &[[1000.0, 0.0, 0.0], [800.0, 20.0, 0.0]]);
    put(&mut world, squads[1], &pair([1160.0, 0.0]));
    put(&mut world, squads[2], &pair([910.0, 200.0]));
    world.order_move(&database, &squads, [1000.0, 0.0], MoveOptions::default());
    let made = |id, squads, check| {
        wing(id, squads, [1000.0, 0.0], (None, None), (None, false, false), (check, 0), (0.0, -1.0))
    };
    assert_eq!(squads, [1, 4, 7]);
    assert_eq!(world.wings, [made(1, vec![1, 4], 1.066_666_666_666_666_7), made(2, vec![7], 1.1)]);
}

#[test]
fn a_wing_joins_the_first_going_its_way_that_can_take_it_even_after_one_that_could_not_but_not_one_with_orders_queued()
{
    let database = database();
    let mut world = world(&database);
    let squads: Vec<u32> = (0..8).map(|_| spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 0.0)).collect();
    let to = [[1500.0, 0.0], [1500.0, 0.0], [1500.0, 0.0], [1500.0, 5000.0], [1500.0, 5000.0], [1500.0, 5000.0]];
    each_to(&mut world, &database, &squads, &[to.as_slice(), &[[1500.0, 9000.0]; 2]].concat());
    let at = [[0.0, 0.0], [200.0, 0.0], [100.0, 0.0], [0.0, 3000.0], [3000.0, 3000.0], [3000.0, 3030.0]];
    for (&squad, &at) in squads.iter().zip(&[at.as_slice(), &[[0.0, 6000.0], [0.0, 6030.0]]].concat()) {
        put(&mut world, squad, &pair(at));
    }
    let place = world.squad_place(squads[6]).unwrap();
    world.squads[place].queue = vec![Order { point: Some([0.0, 0.0]), ..Order::of(Move) }];
    world.merge_wings(&database);
    assert_eq!(squads, [1, 4, 7, 10, 13, 16, 19, 22]);
    let joined = [(1, vec![1, 7]), (2, vec![4]), (4, vec![10]), (5, vec![13, 16]), (7, vec![19]), (8, vec![22])];
    assert_eq!(members(&world), joined);
}

#[test]
fn a_squadron_on_an_attack_of_its_own_keeps_its_wing_as_wings_join_and_leaves_it_on_another_order() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 30.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 500.0, 500.0);
    each_to(&mut world, &database, &[first, second], &[[1500.0, 0.0]; 2]);
    put(&mut world, first, &pair([0.0, 0.0]));
    put(&mut world, second, &pair([0.0, 30.0]));
    let place = world.squad_place(second).unwrap();
    world.auto_attack(place, enemy);
    world.merge_wings(&database);
    assert_eq!([first, second, enemy], [1, 4, 7]);
    let squad = &world.squads[place];
    let resumes = squad.plan.resume.and_then(|resume| resume.wing);
    assert_eq!((members(&world), squad.order.kind, resumes), (vec![(1, vec![1, 4])], OrderKind::Attack, Some(1)));
    world.merge_wings(&database);
    assert_eq!(members(&world), [(1, vec![1, 4])]);
    world.set_squad_order(place, Order { point: Some([0.0, 0.0]), ..Order::of(Move) }, false);
    world.merge_wings(&database);
    assert_eq!(members(&world), [(1, vec![1])]);
}

#[test]
fn squadrons_too_slow_to_count_do_not_join() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Crawl_Squadron", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Crawl_Squadron", 1, 0.0, 30.0);
    each_to(&mut world, &database, &[first, second], &[[1500.0, 0.0]; 2]);
    put(&mut world, first, &pair([0.0, 0.0]));
    put(&mut world, second, &pair([0.0, 30.0]));
    world.merge_wings(&database);
    let fighter = lead(&world, first);
    assert_eq!(([first, second], world.units[fighter].max_speed), ([1, 4], 0.000_300_000_000_000_000_03));
    assert_eq!(members(&world), [(1, vec![1]), (2, vec![4])]);
}
