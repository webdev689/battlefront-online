//! Ships' orders and movement on a database built here; every value expected is the reference's own `World`'s, its
//! `setOrder` and `updateShip` run on the same units, with `updateBegin`'s filing for the path finder before each.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

use xml::Database;

use crate::moving::side_firepower;
use crate::{Order, OrderKind, PlayerEntry, Setup, TeamSetup, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Cruiser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>2</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration>
<Bank_Turn_Angle>20</Bank_Turn_Angle><Max_Rate_Of_Roll>1</Max_Rate_Of_Roll><Space_Layer>Frigate</Space_Layer>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Idle_Chase_Range>300</Idle_Chase_Range></SpaceUnit>
<SpaceUnit Name="Chaser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>2</Max_Speed><Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Idle_Chase_Range>300</Idle_Chase_Range></SpaceUnit>
<SpaceUnit Name="Hunter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>2</Max_Speed><Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>HUNT</Type>
<Active_By_Default>Yes</Active_By_Default></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Gunship"><Behavior>STARSHIP_LOCOMOTOR, UNIT_AI</Behavior><Tactical_Health>100</Tactical_Health>
<AI_Combat_Power>100</AI_Combat_Power><HardPoints>HP_Gun, HP_Gun, HP_Dud</HardPoints></SpaceUnit>
<SpaceUnit Name="Broadside"><Behavior>STARSHIP_LOCOMOTOR, UNIT_AI</Behavior><Tactical_Health>100</Tactical_Health>
<AI_Combat_Power>90</AI_Combat_Power><HardPoints>HP_Wide, HP_Half, HP_Gun</HardPoints></SpaceUnit>
<SpaceUnit Name="Corvette"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Rate_Of_Turn>2</Max_Rate_Of_Turn><Space_Layer>Corvette</Space_Layer></SpaceUnit>
<SpaceUnit Name="Capital"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Rate_Of_Turn>2</Max_Rate_Of_Turn><Space_Layer>Capital</Space_Layer></SpaceUnit>
<SpaceUnit Name="Base"><Behavior>SPACE_OBSTACLE</Behavior><Tactical_Health>100</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Rock"><Behavior>SPACE_OBSTACLE</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Obstacle_Radius>300</Space_Obstacle_Radius></SpaceUnit>
<Projectile Name="Bolt"><AI_Combat_Power>10</AI_Combat_Power></Projectile>
<Projectile Name="Flare"><AI_Combat_Power>30</AI_Combat_Power><Projectile_Does_Hitpoint_Damage>No</Projectile_Does_Hitpoint_Damage></Projectile>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fire_Cone_Width>120</Fire_Cone_Width></HardPoint>
<HardPoint Name="HP_Dud"><Type>HARD_POINT_WEAPON_TORPEDO</Type><Fire_Projectile_Type>Flare</Fire_Projectile_Type><Fire_Cone_Width>120</Fire_Cone_Width></HardPoint>
<HardPoint Name="HP_Wide"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fire_Cone_Width>300</Fire_Cone_Width></HardPoint>
<HardPoint Name="HP_Half"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fire_Cone_Width>180</Fire_Cone_Width></HardPoint>
</HardPoints>"#;

fn database_with(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
        ("HardPoints.xml", HARDPOINTS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The Empire's players 1 and 3, allies, and the Rebels' player 2, the fog off.
fn world(database: &Database) -> World {
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1), player(3, 0)],
        ..Setup::default()
    };
    let mut world = World::set_up(database, &setup).unwrap();
    world.fog = false;
    world
}

/// A unit of a type for a player, where it stands and heads, by its place.
fn unit(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) -> usize {
    let kind = database.object_type(name).unwrap();
    let id = world.spawn(database, &kind, player, at).unwrap();
    let place = world.place_of(id).unwrap();
    world.units[place].z = 0.0;
    place
}

/// Steps of a tenth of a second: the units in ships' way filed, then the ship's movement.
fn steps(world: &mut World, database: &Database, place: usize, count: usize) {
    for _ in 0..count {
        world.time += 0.1;
        world.file_solids(database);
        world.update_ship(database, place, 0.1);
    }
}

/// Where a unit is, the way it heads, its speed and its roll.
fn state(world: &World, place: usize) -> [f64; 5] {
    let unit = &world.units[place];
    [unit.x, unit.y, unit.heading, unit.speed, unit.roll]
}

fn moving_to(x: f64, y: f64) -> Order {
    Order { point: Some([x, y]), ..Order::of(OrderKind::Move) }
}

fn attack(target: u32) -> Order {
    Order { target: Some(target), ..Order::of(OrderKind::Attack) }
}

/// Where the path finder last steered a unit.
fn route_goal(world: &World, place: usize) -> Option<[f64; 2]> {
    world.paths.route(u64::from(world.units[place].id)).map(|route| route.goal)
}

#[test]
fn a_move_is_held_within_the_map_and_an_order_drops_those_queued_unless_kept() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    world.set_order(cruiser, moving_to(25_000.0, -30_000.0), false);
    let first = world.units[cruiser].order;
    assert_eq!(first.point, Some([19_900.0, -19_900.0]));
    world.units[cruiser].queue = vec![moving_to(1.0, 2.0)];
    world.set_order(cruiser, Order { point: Some([5.0, 6.0]), ..Order::of(OrderKind::AttackMove) }, true);
    assert_eq!(world.units[cruiser].queue.len(), 1);
    assert_ne!(world.units[cruiser].order.id, first.id);
    world.set_order(cruiser, Order { point: Some([25_000.0, 0.0]), ..Order::of(OrderKind::Guard) }, false);
    assert_eq!(world.units[cruiser].order.point, Some([25_000.0, 0.0]));
    assert!(world.units[cruiser].queue.is_empty());
}

#[test]
#[expect(clippy::approx_constant, reason = "the reference's heading, a hair past a third of a half turn")]
fn a_ship_turns_and_speeds_toward_its_point_banking_then_arrives_on_its_facing_and_takes_the_next_order() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let ship = &world.units[cruiser];
    let handling = [ship.max_speed, ship.turn_rate, ship.acceleration, ship.bank_angle, ship.roll_rate];
    assert_eq!(handling, [60.0, 1.047_197_551_196_597_6, 180.0, 0.349_065_850_398_865_9, 0.523_598_775_598_298_8]);
    world.set_order(cruiser, Order { face: Some(1.0), ..moving_to(0.0, 1000.0) }, false);
    world.units[cruiser].queue = vec![Order { face: Some(-2.0), ..moving_to(500.0, 1000.0) }];
    steps(&mut world, &database, cruiser, 1);
    let after_one =
        [1.790_139_411_662_892, 0.188_151_233_881_776_24, 0.104_719_755_119_659_77, 18.0, 0.052_359_877_559_829_88];
    assert_eq!(state(&world, cruiser), after_one);
    steps(&mut world, &database, cruiser, 9);
    let after_ten = [
        20.114_008_874_571_27,
        16.757_756_963_794_282,
        1.047_197_551_196_597_9,
        47.827_257_257_759_385,
        0.349_065_850_398_865_9,
    ];
    assert_eq!(state(&world, cruiser), after_ten);
    let mut count = 10;
    while world.units[cruiser].order.point == Some([0.0, 1000.0]) {
        steps(&mut world, &database, cruiser, 1);
        count += 1;
    }
    assert_eq!(count, 180);
    let arrived =
        [0.874_877_807_354_441_1, 985.872_540_799_675_4, 0.999_999_999_999_999_9, 0.0, -0.183_641_744_774_480_25];
    assert_eq!(state(&world, cruiser), arrived);
    assert_eq!(world.units[cruiser].order.point, Some([500.0, 1000.0]));
    assert!(world.units[cruiser].queue.is_empty());
    while world.units[cruiser].order.kind != OrderKind::Idle {
        steps(&mut world, &database, cruiser, 1);
        count += 1;
    }
    assert_eq!(count, 279);
    let idle = [486.480_084_338_616_85, 1_004.129_222_773_477_4, -1.525_462_445_536_248_7, 0.0, -0.296_705_972_839_036];
    assert_eq!(state(&world, cruiser), idle);
    assert_eq!(world.units[cruiser].order.face, Some(-2.0));
    assert!(!world.units[cruiser].going);
}

#[test]
fn a_ship_holds_its_speed_until_its_move_sets_off() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    world.units[cruiser].speed = 30.0;
    world.set_order(cruiser, Order { start_at: Some(0.35), ..moving_to(1000.0, 0.0) }, false);
    steps(&mut world, &database, cruiser, 2);
    assert_eq!(state(&world, cruiser), [6.0, 0.0, 0.0, 30.0, 0.0]);
    assert!(world.units[cruiser].going);
    steps(&mut world, &database, cruiser, 2);
    assert_eq!(state(&world, cruiser), [13.8, 0.0, 0.0, 48.0, 0.0]);
}

#[test]
fn an_attack_closes_to_its_reach_then_holds_follows_a_target_moved_off_and_ends_on_a_friend() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [1000.0, 600.0, 0.0]);
    let (ship, other) = (&world.units[cruiser], &world.units[target]);
    assert_eq!([ship.engage_range, ship.max_range, other.hit_radius], [400.0, 400.0, 20.0]);
    world.set_order(cruiser, attack(world.units[target].id), false);
    let mut count = 0;
    while !world.units[cruiser].order.reached {
        steps(&mut world, &database, cruiser, 1);
        count += 1;
    }
    assert_eq!(count, 135);
    let reached = [677.253_673_775_195_4, 404.833_852_841_162_07, 0.543_871_493_338_170_4, 0.0, 0.0];
    assert_eq!(state(&world, cruiser), reached);
    steps(&mut world, &database, cruiser, 5);
    assert_eq!(state(&world, cruiser), reached);
    assert_eq!(world.units[cruiser].tip, None);
    world.units[target].x = 2000.0;
    steps(&mut world, &database, cruiser, 1);
    let after =
        [678.882_876_537_707_3, 405.599_162_163_347_3, 0.439_151_738_218_510_67, 18.0, -0.052_359_877_559_829_88];
    assert_eq!(state(&world, cruiser), after);
    assert!(!world.units[cruiser].order.reached);
    assert_eq!(route_goal(&world, cruiser), Some([2000.0, 600.0]));
    let friend = unit(&mut world, &database, "Cruiser", 3, [0.0, 500.0, 0.0]);
    world.set_order(cruiser, attack(world.units[friend].id), false);
    steps(&mut world, &database, cruiser, 1);
    assert_eq!(world.units[cruiser].order.kind, OrderKind::Idle);
    assert_eq!(state(&world, cruiser), [after[0], after[1], after[2], 0.0, 0.0]);
}

#[test]
fn a_formation_attack_makes_for_its_place_off_where_the_target_will_be_met() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [1000.0, 0.0, FRAC_PI_2]);
    world.units[target].speed = 40.0;
    let order = Order { offset: Some([-200.0, 0.0]), meet_at: Some(2.0), ..attack(world.units[target].id) };
    world.set_order(cruiser, order, false);
    steps(&mut world, &database, cruiser, 1);
    let after =
        [1.791_932_068_921_654_5, 0.170_233_546_547_557_18, 0.094_715_745_988_475_79, 18.0, 0.052_359_877_559_829_88];
    assert_eq!(state(&world, cruiser), after);
    assert_eq!(route_goal(&world, cruiser), Some([800.0, 76.0]));
}

#[test]
fn a_guard_keeps_near_its_charge_follows_it_at_its_pace_and_stops_when_it_dies() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    let charge = unit(&mut world, &database, "Cruiser", 3, [2000.0, 0.0, 0.0]);
    let charge_id = world.units[charge].id;
    world.set_order(cruiser, Order { target: Some(charge_id), ..Order::of(OrderKind::Guard) }, false);
    steps(&mut world, &database, cruiser, 1);
    let ship = &world.units[cruiser];
    assert_eq!((ship.guard_at, ship.guard_of, ship.guard_follow), (Some([2000.0, 0.0]), Some(charge_id), None));
    assert_eq!((state(&world, cruiser), world.units[cruiser].cruise), ([1.8, 0.0, 0.0, 18.0, 0.0], 60.0));
    world.set_order(charge, moving_to(2000.0, 3000.0), false);
    world.units[cruiser].x = 1900.0;
    steps(&mut world, &database, cruiser, 1);
    let follow =
        [1_900.596_713_137_221, 0.062_717_077_960_592_07, 0.104_719_755_119_659_77, 6.0, 0.052_359_877_559_829_88];
    assert_eq!(world.units[cruiser].guard_follow, Some(charge_id));
    assert_eq!((state(&world, cruiser), world.units[cruiser].cruise), (follow, 20.0));
    assert_eq!(route_goal(&world, cruiser), Some([2000.0, 0.0]));
    world.units[charge].dead = true;
    steps(&mut world, &database, cruiser, 1);
    assert_eq!(world.units[cruiser].order.kind, OrderKind::Idle);
    assert_eq!(state(&world, cruiser), [follow[0], follow[1], follow[2], 0.0, 0.0]);
}

#[test]
fn an_idle_ship_keeps_its_home_and_goes_back_once_it_strays() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    steps(&mut world, &database, cruiser, 1);
    assert_eq!((world.units[cruiser].home, state(&world, cruiser)), ([0.0; 2], [0.0; 5]));
    world.units[cruiser].x = 400.0;
    steps(&mut world, &database, cruiser, 1);
    let after =
        [401.790_139_411_662_9, 0.188_151_233_881_776_24, 0.104_719_755_119_659_77, 18.0, 0.052_359_877_559_829_88];
    assert_eq!(state(&world, cruiser), after);
    assert_eq!(route_goal(&world, cruiser), Some([0.0; 2]));
    assert!(world.units[cruiser].going);
}

#[test]
fn an_idle_ship_chases_its_target_within_reach_of_home_and_no_farther() {
    let database = database_with("");
    let mut world = world(&database);
    let chaser = unit(&mut world, &database, "Chaser", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [600.0, 0.0, 0.0]);
    let ship = &world.units[chaser];
    assert_eq!((ship.engage_range, ship.max_range, ship.attack_move_stops), (400.0, 400.0, true));
    world.units[chaser].has_weapons = true;
    world.units[chaser].target = Some(world.units[target].id);
    steps(&mut world, &database, chaser, 1);
    assert_eq!(state(&world, chaser), [0.360_000_000_000_000_04, 0.0, 0.0, 3.6, 0.0]);
    assert_eq!((route_goal(&world, chaser), world.units[chaser].home), (Some([600.0, 0.0]), [0.0; 2]));
    assert!(world.units[chaser].going);
    steps(&mut world, &database, chaser, 20);
    assert_eq!(state(&world, chaser), [78.960_000_000_000_01, 0.0, 0.0, 60.0, 0.0]);
    world.units[target].x = 2000.0;
    steps(&mut world, &database, chaser, 1);
    assert_eq!(state(&world, chaser), [84.420_000_000_000_02, 0.0, 0.0, 54.6, 0.0]);
    assert!(!world.units[chaser].going);
}

#[test]
fn a_hunter_searches_then_attacks_the_nearest_enemy_seen_counting_a_structure_twice_as_far() {
    let database = database_with("");
    let mut world = world(&database);
    let hunter = unit(&mut world, &database, "Hunter", 1, [0.0; 3]);
    world.use_ability(&database, world.units[hunter].id, "HUNT", true, None).unwrap();
    steps(&mut world, &database, hunter, 1);
    let search = world.units[hunter].order;
    assert_eq!((search.kind, search.hunt), (OrderKind::AttackMove, true));
    assert_eq!(search.point, Some([11_848.276_347_387_582, -6_489.264_642_354_101]));
    assert_eq!(world.units[hunter].hunt_timer, 1.0);
    let far = unit(&mut world, &database, "Cruiser", 2, [900.0, 0.0, 0.0]);
    let base = unit(&mut world, &database, "Base", 2, [0.0, 600.0, 0.0]);
    world.units[far].seen_by = 1;
    world.units[base].seen_by = 1;
    steps(&mut world, &database, hunter, 9);
    assert_eq!(world.units[hunter].order.kind, OrderKind::AttackMove);
    assert_eq!(world.units[hunter].hunt_timer, 0.100_000_000_000_000_14);
    steps(&mut world, &database, hunter, 2);
    let (far_id, base_id) = (world.units[far].id, world.units[base].id);
    let prey = world.units[hunter].order;
    assert_eq!((prey.kind, prey.target, prey.hunt), (OrderKind::Attack, Some(far_id), true));
    assert_eq!((world.units[hunter].target, world.units[hunter].hunt_timer), (Some(far_id), 1.0));
    world.units[far].x = 1300.0;
    steps(&mut world, &database, hunter, 10);
    assert_eq!(world.units[hunter].order.target, Some(far_id));
    let after = [80.935_193_510_198_27, -19.514_548_691_234_257, 0.016_006_435_406_524_855, 60.0, 0.0];
    assert_eq!(state(&world, hunter), after);
    world.units[far].dead = true;
    steps(&mut world, &database, hunter, 10);
    let next = world.units[hunter].order;
    assert_eq!((next.kind, next.target, next.hunt), (OrderKind::Attack, Some(base_id), true));
}

#[test]
fn a_route_goes_round_a_rock_in_the_way() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    unit(&mut world, &database, "Rock", -1, [1500.0, 0.0, 0.0]);
    world.set_order(cruiser, moving_to(3000.0, 0.0), false);
    steps(&mut world, &database, cruiser, 1);
    let route = world.paths.route(u64::from(world.units[cruiser].id)).unwrap();
    let points = route.points.as_ref().unwrap();
    assert_eq!((points.len(), route.next), (12, 1));
    assert_eq!([points[0].x, points[0].y], [10.0, 0.0]);
    assert_eq!([points[5].x, points[5].y], [858.263_132_027_204_4, -307.676_178_925_121]);
    assert_eq!(state(&world, cruiser), [1.8, 0.0, 0.0, 18.0, 0.0]);
    steps(&mut world, &database, cruiser, 40);
    assert_eq!(state(&world, cruiser), [238.8, 0.0, 0.0, 60.0, 0.0]);
    steps(&mut world, &database, cruiser, 60);
    let round = [565.063_556_493_004_2, -142.001_659_482_170_9, -0.514_329_868_622_240_7, 60.0, 0.0];
    assert_eq!(state(&world, cruiser), round);
}

#[test]
fn a_ship_whose_guns_fire_to_its_sides_turns_its_heaviest_broadside_to_its_target() {
    let database = database_with("");
    let mut world = world(&database);
    let gunship = unit(&mut world, &database, "Gunship", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Cruiser", 2, [0.0, 800.0, 0.0]);
    world.units[gunship].hardpoints[0].fire_yaw = -FRAC_PI_2;
    world.units[gunship].hardpoints[1].fire_yaw = FRAC_PI_2;
    assert_eq!(side_firepower(&database, &world.units[gunship]), [0.0, 20.0, 20.0, 0.0]);
    world.units[gunship].hardpoints[0].fire_yaw = FRAC_PI_2;
    assert_eq!(side_firepower(&database, &world.units[gunship]), [0.0, 40.0, 0.0, 0.0]);
    assert_eq!(world.attack_facing(&database, gunship, target), 0.0);
    world.units[gunship].sides = None;
    world.units[gunship].hardpoints[0].fire_yaw = 0.0;
    world.units[gunship].hardpoints[1].fire_yaw = 0.0;
    assert_eq!(world.attack_facing(&database, gunship, target), FRAC_PI_2);
}

#[test]
fn a_ship_turns_where_it_stands_more_slowly_the_larger_its_layer() {
    let database = database_with("");
    let mut world = world(&database);
    let names = ["Corvette", "Cruiser", "Capital", "Chaser"];
    let ships: Vec<usize> =
        (0..4).map(|index| unit(&mut world, &database, names[index], 1, [0.0, 3000.0 * index as f64, 0.0])).collect();
    for &ship in &ships {
        world.set_order(ship, Order { face: Some(1.0), ..Order::of(OrderKind::Idle) }, false);
    }
    for &ship in &ships {
        steps(&mut world, &database, ship, 1);
    }
    let turned: Vec<[f64; 3]> = ships
        .iter()
        .map(|&ship| [f64::from(world.units[ship].layer), world.units[ship].turn_rate, world.units[ship].heading])
        .collect();
    let rate = 1.047_197_551_196_597_6;
    let expected = [
        [1.0, rate, 0.052_359_877_559_829_88],
        [2.0, rate, 0.034_906_585_039_886_59],
        [4.0, rate, 0.026_179_938_779_914_94],
        [15.0, 0.523_598_775_598_298_8, 0.052_359_877_559_829_88],
    ];
    assert_eq!(turned, expected);
}

#[test]
fn a_step_of_no_time_leaves_a_ship_as_it_was() {
    let database = database_with("");
    let mut world = world(&database);
    let cruiser = unit(&mut world, &database, "Cruiser", 1, [0.0; 3]);
    world.units[cruiser].roll = 0.2;
    world.set_order(cruiser, moving_to(0.0, 1000.0), false);
    world.file_solids(&database);
    world.update_ship(&database, cruiser, 0.0);
    assert_eq!(state(&world, cruiser), [0.0, 0.0, 0.0, 0.0, 0.2]);
}

#[test]
fn a_fire_cone_reaches_a_side_at_its_very_edge_no_wider_than_a_half_turn_and_a_fallen_hardpoint_none() {
    let database = database_with("");
    let mut world = world(&database);
    let broadside = unit(&mut world, &database, "Broadside", 1, [0.0; 3]);
    let cones: Vec<f64> = world.units[broadside].hardpoints.iter().map(|hardpoint| hardpoint.cone_width).collect();
    assert_eq!(cones, [300.0, 180.0, 120.0]);
    assert_eq!(side_firepower(&database, &world.units[broadside]), [90.0, 0.0, 0.0, 0.0]);
    world.units[broadside].hardpoints[1].fire_yaw = FRAC_PI_2;
    assert_eq!(side_firepower(&database, &world.units[broadside]), [90.0, 30.0, 0.0, 0.0]);
    world.units[broadside].hardpoints[0].fire_yaw = PI;
    world.units[broadside].hardpoints[2].alive = false;
    assert_eq!(side_firepower(&database, &world.units[broadside]), [30.0, 60.0, 0.0, 30.0]);
}
