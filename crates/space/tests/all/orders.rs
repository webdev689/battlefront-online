//! Orders given to groups, on a database built here: a group moved to a point in formation, at paces that bring it in
//! together and setting off in turn; moves added after those under way; a rush; points of the player's own; guards
//! and stops. Every value expected is the reference's own: its `orders.js` on the same units.

use std::collections::BTreeMap;

use xml::Database;

use crate::moving::world;
use space::{MoveOptions, Order, OrderKind, World};

pub(super) const UNITS: &str = r#"<Units>
<SpaceUnit Name="Frigate"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Frigate</Space_Layer>
<Max_Speed>4</Max_Speed><Max_Rate_Of_Turn>2</Max_Rate_Of_Turn></SpaceUnit>
<SpaceUnit Name="Capital"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Capital</Space_Layer>
<Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn></SpaceUnit>
<SpaceUnit Name="Drifter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Max_Speed>3</Max_Speed></SpaceUnit>
<SpaceUnit Name="Buoy"><Space_Layer>StaticObject</Space_Layer></SpaceUnit>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>1</Min_Speed>
<Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Fast"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>9</Max_Speed><Min_Speed>8</Min_Speed>
</SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<SpaceUnit Name="Crawl"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>0.00001</Max_Speed></SpaceUnit>
<Squadron Name="Crawl_Squadron"><Squadron_Units>Crawl, Crawl</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<Squadron Name="Fast_Squadron"><Squadron_Units>Fast, Fast</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
</Units>"#;

pub(super) fn database() -> Database {
    database_with("")
}

/// The orders tests' database, with game constants given.
fn database_with(constants: &str) -> Database {
    let constants = format!("<GameConstants>{constants}</GameConstants>");
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", constants.as_str()),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("Units.xml", UNITS),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// What an order is: its kind, point, target, pace, start, how many it moved, wing, the ship kept to guard, facing
/// and the fields it passes through.
pub(super) type Given = (
    OrderKind,
    Option<[f64; 2]>,
    Option<u32>,
    Option<f64>,
    Option<f64>,
    f64,
    Option<u32>,
    Option<u32>,
    Option<f64>,
    u32,
);

pub(super) fn given(order: &Order) -> Given {
    let Order { kind, point, target, pace, start_at, group, wing, guard, face, through, .. } = *order;
    (kind, point, target, pace, start_at, group, wing, guard, face, through)
}

/// A unit or squadron of a type for a player, by its number.
pub(super) fn spawn(world: &mut World, database: &Database, name: &str, player: i32, x: f64, y: f64) -> u32 {
    let id = world.spawn(database, &database.object_type(name).unwrap(), player, [x, y, 0.0]).unwrap();
    if let Some(place) = world.place_of(id) {
        world.units[place].z = 0.0;
    }
    id
}

/// The order of a unit or squadron, by its number.
pub(super) fn order(world: &World, id: u32) -> Given {
    match world.place_of(id) {
        Some(place) => given(&world.units[place].order),
        None => given(&world.squads[world.squad_place(id).unwrap()].order),
    }
}

pub(super) fn queue(world: &World, id: u32) -> Vec<Given> {
    match world.place_of(id) {
        Some(place) => world.units[place].queue.iter().map(given).collect(),
        None => world.squads[world.squad_place(id).unwrap()].queue.iter().map(given).collect(),
    }
}

use OrderKind::{AttackMove, Guard, Idle, Move};

#[test]
fn a_group_moves_in_formation_at_paces_that_bring_it_in_together_its_ships_setting_off_in_turn() {
    let database = database();
    let mut world = world(&database);
    let spawned: Vec<u32> = [
        ("Frigate", 0.0, 0.0),
        ("Frigate", 100.0, 0.0),
        ("Frigate", 0.0, 150.0),
        ("Capital", -200.0, 50.0),
        ("Drifter", 300.0, 300.0),
        ("Buoy", 0.0, -500.0),
        ("Wing_Squadron", 50.0, -300.0),
        ("Wing_Squadron", 400.0, -300.0),
    ]
    .into_iter()
    .map(|(name, x, y)| spawn(&mut world, &database, name, 1, x, y))
    .collect();
    assert_eq!(spawned, [1, 2, 3, 4, 5, 6, 7, 10]);
    let frigate = &world.units[0];
    assert_eq!((frigate.radius, frigate.max_speed, frigate.turn_rate), (30.0, 120.0, 1.047_197_551_196_597_6));
    world.time = 3.0;
    assert_eq!(world.order_move(&database, &spawned, [2000.0, 1000.0], MoveOptions::default()), 7);
    let moved = |point: [f64; 2], pace: f64, start: Option<f64>, wing: Option<u32>| {
        (Move, Some(point), None, Some(pace), start, 7.0, wing, None, None, 0)
    };
    let orders: Vec<Given> = spawned.iter().map(|&id| order(&world, id)).collect();
    assert_eq!(
        orders,
        [
            moved(
                [1_967.318_000_880_378_1, 950.977_001_320_567_1],
                0.467_542_778_492_364_8,
                Some(3.133_333_333_333_333_3),
                None
            ),
            moved([2120.0, 910.0], 0.449_403_509_102_179_97, Some(3.0), None),
            moved(
                [1_968.377_223_398_316_3, 1_094.868_329_805_051_4],
                0.453_806_372_264_518_14,
                Some(3.066_666_666_666_667),
                None
            ),
            moved([2000.0, 1000.0], 1.0, Some(3.0), None),
            moved([2000.0, 1000.0], 0.515_778_113_096_979_5, None, None),
            (Idle, None, None, None, None, 0.0, None, None, None, 0),
            moved([1928.0, 1000.0], 1.0, None, Some(1)),
            moved([2100.0, 1000.0], 1.0, None, Some(1)),
        ]
    );
    let wing = &world.wings[0];
    assert_eq!((world.wing_seq, world.wings.len(), wing.id, wing.squads.clone()), (1, 1, 1, vec![10, 7]));
    assert_eq!(
        (wing.kind, wing.to, wing.target, wing.escort, wing.escorted),
        (Move, [2000.0, 1000.0], None, Some(2), None)
    );
    assert_eq!(
        (wing.at, wing.follow, wing.reached, wing.check),
        (Some([100.0, 0.0]), false, false, 4.066_666_666_666_666)
    );
    assert_eq!((wing.still, wing.speed, wing.speed_at), (0, 0.0, -1.0));
}

#[test]
fn moves_added_after_those_under_way_are_queued_from_where_each_will_be() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Frigate", 1, 300.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -300.0);
    world.set_order(0, Order { point: Some([500.0, 0.0]), ..Order::of(Move) }, false);
    let place = world.squad_place(squadron).unwrap();
    world.set_squad_order(place, Order { point: Some([0.0, 900.0]), ..Order::of(Move) }, false);
    world.squads[place].queue = vec![Order { point: Some([100.0, 900.0]), ..Order::of(Move) }];
    let options = MoveOptions { attack_move: true, waypoint: true, through: 4, ..MoveOptions::default() };
    assert_eq!(world.order_move(&database, &[first, second, squadron], [1000.0, 1000.0], options), 3);
    let plain = |point: [f64; 2]| (Move, Some(point), None, None, None, 0.0, None, None, None, 0);
    let leg = |point: [f64; 2], pace: f64| (AttackMove, Some(point), None, Some(pace), None, 3.0, None, None, None, 4);
    assert_eq!(
        (order(&world, first), queue(&world, first)),
        (plain([500.0, 0.0]), vec![leg([1_058.918_311_805_232_9, 1000.0], 0.926_160_307_364_057)])
    );
    assert_eq!((order(&world, second), queue(&world, second)), (leg([900.0, 1000.0], 1.0), vec![]));
    assert_eq!(
        (order(&world, squadron), queue(&world, squadron)),
        (plain([0.0, 900.0]), vec![plain([100.0, 900.0]), leg([1000.0, 1000.0], 1.0)])
    );
    assert!(world.wings.is_empty());
}

#[test]
fn a_rush_goes_at_full_speed_without_wings_and_one_alone_goes_to_the_point_itself() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Frigate", 1, 100.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -300.0);
    world.time = 1.0;
    let rush = MoveOptions { safe: true, rush: true, ..MoveOptions::default() };
    world.order_move(&database, &[first, second, squadron], [-1000.0, 500.0], rush);
    let rushed =
        |point: [f64; 2], start: Option<f64>| (Move, Some(point), None, Some(1.0), start, 3.0, None, None, None, 0);
    assert_eq!(order(&world, first), rushed([-1_058.918_311_805_232_9, 500.0], Some(1.0)));
    assert_eq!(order(&world, second), rushed([-900.0, 500.0], Some(1.066_666_666_666_666_7)));
    assert_eq!(order(&world, squadron), rushed([-1000.0, 500.0], None));
    assert!(world.wings.is_empty());
    let alone = spawn(&mut world, &database, "Capital", 1, 50.0, 50.0);
    world.order_move(&database, &[alone], [700.0, 700.0], MoveOptions::default());
    assert_eq!(
        order(&world, alone),
        (Move, Some([700.0, 700.0]), None, Some(1.0), Some(1.0), 1.0, None, None, None, 0)
    );
}

#[test]
fn each_goes_to_its_own_point_ships_facing_the_way_given_at_paces_from_the_points_middle() {
    let database = database();
    let mut world = world(&database);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let capital = spawn(&mut world, &database, "Capital", 1, 500.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -300.0);
    let placed = [(frigate, [100.0, 100.0]), (squadron, [200.0, 200.0]), (capital, [-100.0, 300.0])];
    assert_eq!(world.order_placed(&database, &placed, Some(1.5), true), 3);
    let at = |point: [f64; 2], pace: f64, start: Option<f64>, wing: Option<u32>, face: Option<f64>| {
        (AttackMove, Some(point), None, Some(pace), start, 3.0, wing, None, face, 0)
    };
    assert_eq!(order(&world, frigate), at([100.0, 100.0], 0.223_233_208_017_620_34, Some(0.0), None, Some(1.5)));
    assert_eq!(order(&world, capital), at([-100.0, 300.0], 1.0, Some(0.0), None, Some(1.5)));
    assert_eq!(order(&world, squadron), at([200.0, 200.0], 1.0, None, Some(1), None));
    let wing = &world.wings[0];
    assert_eq!(
        (wing.squads.clone(), wing.kind, wing.to, wing.escort, wing.at, wing.check),
        (
            vec![squadron],
            AttackMove,
            [66.666_666_666_666_67, 200.0],
            Some(frigate),
            Some([0.0, 0.0]),
            1.066_666_666_666_666_7
        )
    );
}

#[test]
fn a_group_guards_a_unit_or_its_spots_about_a_point_and_stops() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Frigate", 1, 100.0, 0.0);
    let capital = spawn(&mut world, &database, "Capital", 1, 500.0, 0.0);
    let buoy = spawn(&mut world, &database, "Buoy", 1, 0.0, 0.0);
    let squadron = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -300.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 900.0, 0.0);
    assert_eq!((buoy, squadron, enemy), (4, 5, 8));
    assert_eq!(world.order_guard(&database, &[first, squadron, buoy], Some(capital), [0.0, 0.0], 4), 2);
    let guarding = (Guard, None, Some(capital), None, None, 0.0, None, None, None, 4);
    let idle = (Idle, None, None, None, None, 0.0, None, None, None, 0);
    assert_eq!([first, squadron, buoy].map(|id| order(&world, id)), [guarding, guarding, idle]);
    assert_eq!(world.order_guard(&database, &[first, second, squadron], None, [-400.0, 400.0], 0), 3);
    let spot = |point: [f64; 2]| (Guard, Some(point), None, None, None, 0.0, None, None, None, 0);
    assert_eq!(
        [first, second, squadron].map(|id| order(&world, id)),
        [spot([-458.918_311_805_232_9, 400.0]), spot([-300.0, 400.0]), spot([-400.0, 400.0])]
    );
    let buoy_place = world.place_of(buoy).unwrap();
    (world.units[0].target, world.units[buoy_place].target) = (Some(enemy), Some(enemy));
    world.set_order(buoy_place, Order { target: Some(enemy), ..Order::of(OrderKind::Attack) }, false);
    world.order_stop(&[first, buoy, squadron]);
    let attacking = (OrderKind::Attack, None, Some(enemy), None, None, 0.0, None, None, None, 0);
    assert_eq!([first, buoy, squadron].map(|id| order(&world, id)), [idle, attacking, idle]);
    assert_eq!((world.units[0].target, world.units[buoy_place].target), (None, None));
}

#[test]
fn ships_standing_on_the_point_itself_are_placed_out_along_the_first_way_and_go_at_full_pace() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let second = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    world.order_move(&database, &[first, second], [0.0, 0.0], MoveOptions::default());
    let moved =
        |point: [f64; 2], start: f64| (Move, Some(point), None, Some(1.0), Some(start), 2.0, None, None, None, 0);
    assert_eq!(order(&world, first), moved([58.918_311_805_232_93, 0.0], 0.0));
    assert_eq!(order(&world, second), moved([200.0, 0.0], 0.066_666_666_666_666_67));
}

#[test]
fn a_ship_near_the_point_goes_no_slower_than_the_idle_movement_speed() {
    let database = database_with("<SpaceIdleMovementSpeed>60</SpaceIdleMovementSpeed>");
    let mut world = world(&database);
    let far = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let near = spawn(&mut world, &database, "Frigate", 1, 900.0, 0.0);
    world.order_move(&database, &[far, near], [1000.0, 0.0], MoveOptions::default());
    let moved = |point: [f64; 2], pace: f64, start: f64| {
        (Move, Some(point), None, Some(pace), Some(start), 2.0, None, None, None, 0)
    };
    assert_eq!(order(&world, far), moved([941.081_688_194_767, 0.0], 1.0, 0.066_666_666_666_666_67));
    assert_eq!(order(&world, near), moved([1100.0, 0.0], 0.5, 0.0));
}

#[test]
fn a_guard_is_kept_from_a_move_that_kept_one_and_on_a_waypoint_but_not_of_a_dead_ship() {
    let database = database();
    let mut world = world(&database);
    let first = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let guarding = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, -200.0);
    let place = world.squad_place(guarding).unwrap();
    world.set_squad_order(place, Order { target: Some(first), ..Order::of(Guard) }, false);
    let rush = MoveOptions { rush: true, ..MoveOptions::default() };
    world.order_move(&database, &[first, guarding], [800.0, 0.0], rush);
    world.order_move(&database, &[first, guarding], [1600.0, 0.0], rush);
    let second = spawn(&mut world, &database, "Frigate", 1, 0.0, 1000.0);
    let queued = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 800.0);
    let ship = world.place_of(second).unwrap();
    world.set_order(ship, Order { point: Some([500.0, 1000.0]), ..Order::of(Move) }, false);
    let place = world.squad_place(queued).unwrap();
    world.set_squad_order(place, Order { target: Some(second), ..Order::of(Guard) }, false);
    let waypoint = MoveOptions { waypoint: true, ..MoveOptions::default() };
    world.order_move(&database, &[second, queued], [2000.0, 1000.0], waypoint);
    let third = spawn(&mut world, &database, "Frigate", 1, 0.0, 2000.0);
    let bereft = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 1800.0);
    let place = world.squad_place(bereft).unwrap();
    world.set_squad_order(place, Order { target: Some(third), ..Order::of(Guard) }, false);
    world.kill(&database, third, None);
    world.order_move(&database, &[third, bereft], [800.0, 2000.0], MoveOptions::default());
    assert_eq!([first, guarding, second, queued, third, bereft], [1, 2, 5, 6, 9, 10]);
    let moved = |point: [f64; 2], wing: Option<u32>, guard: Option<u32>| {
        (Move, Some(point), None, Some(1.0), None, 2.0, wing, guard, None, 0)
    };
    assert_eq!(order(&world, guarding), moved([1600.0, 0.0], None, Some(1)));
    assert_eq!(order(&world, queued), moved([2000.0, 1000.0], None, Some(5)));
    let plain = (Move, Some([500.0, 1000.0]), None, None, None, 0.0, None, None, None, 0);
    assert_eq!((order(&world, second), queue(&world, second)), (plain, vec![moved([2000.0, 1000.0], None, None)]));
    assert_eq!(order(&world, bereft), moved([800.0, 2000.0], Some(1), None));
}
