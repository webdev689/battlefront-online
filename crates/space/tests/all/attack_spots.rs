//! Where ships sent at a target stand off it, at the edges of `attackSlots`: a target that moves (on its course, or
//! all but as fast as its attackers), one stood on, ships at the very edge of their reach, what keeps a spot clear (a
//! dead ship does not, nor a field put down as an object, nor a ship of another layer; a structure does, the room
//! given round it counted, and so does an asteroid field that harms the ship, but where it is sent through, or a nebula
//! but where the ship stands in one, one just on its edge being outside), spots
//! held by other attacks, rings of big ships close in, and the floor on their pace; and two crowds a search of random
//! layouts found, in which rings go on behind the target and a middle ship's first spot is blocked. Every value
//! expected is the reference's own: its `orders.js` on the same units and times.

use std::collections::BTreeMap;

use xml::Database;

use space::World;

use crate::moving::world;
use crate::orders::spawn;

pub(super) const UNITS: &str = r#"<Units>
<SpaceUnit Name="Raider"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>4</Max_Speed><Max_Rate_Of_Turn>2</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Lancer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>3</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>600</Targeting_Max_Attack_Distance>
<Targeting_Min_Attack_Distance>250</Targeting_Min_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Brute"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>6</Max_Speed><Max_Rate_Of_Turn>0.2</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>100</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Capital</Space_Layer><Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>800</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Mark"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn>
<HardPoints>HP_Engine, HP_Engine</HardPoints></SpaceUnit>
<SpaceUnit Name="Racer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>4.00000001</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn></SpaceUnit>
<SpaceUnit Name="Hauler"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>3</Max_Speed></SpaceUnit>
<SpaceUnit Name="Barge"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Capital</Space_Layer><Max_Speed>2</Max_Speed></SpaceUnit>
<SpaceUnit Name="Battery"><Tactical_Health>100</Tactical_Health><HardPoints>HP_Gun</HardPoints>
<Targeting_Max_Attack_Distance>500</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Nebula"><Tactical_Health>100</Tactical_Health><Is_Nebula>Yes</Is_Nebula></SpaceUnit>
<SpaceUnit Name="Storm"><Tactical_Health>100</Tactical_Health><Is_Ion_Storm>Yes</Is_Ion_Storm></SpaceUnit>
<SpaceUnit Name="Rock"><Tactical_Health>100</Tactical_Health><Is_Asteroid_Field>Yes</Is_Asteroid_Field></SpaceUnit>
<SpaceUnit Name="Miner"><Behavior>STARSHIP_LOCOMOTOR, ASTEROID_FIELD_DAMAGE</Behavior>
<Tactical_Health>100</Tactical_Health><Space_Layer>Frigate</Space_Layer><Max_Speed>4</Max_Speed>
<Max_Rate_Of_Turn>2</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceProp Name="Belt"><Is_Asteroid_Field>Yes</Is_Asteroid_Field><Space_Obstacle_Radius>60</Space_Obstacle_Radius>
</SpaceProp>
<SpaceProp Name="Haze"><Is_Nebula>Yes</Is_Nebula><Space_Obstacle_Radius>60</Space_Obstacle_Radius></SpaceProp>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health>
<Max_Speed>5</Max_Speed><Min_Speed>1</Min_Speed><Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance>
<Projectile_Types>Bolt</Projectile_Types></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<Projectile Name="Bolt"><AI_Combat_Power>10</AI_Combat_Power></Projectile>
</Units>
"#;

pub(super) const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fire_Cone_Width>120</Fire_Cone_Width></HardPoint>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type><Health>50</Health></HardPoint>
</HardPoints>
"#;

/// The database, with game constants given.
pub(super) fn database(constants: &str) -> Database {
    let constants = format!("<GameConstants>{constants}</GameConstants>");
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", constants.as_str()),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#,
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>"),
        ("Units.xml", UNITS),
        ("HardPoints.xml", HARDPOINTS),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// A ship's spot: its offset off the target, its pace, when its layer meets the target and when it sets off.
type Spot = (Option<[f64; 2]>, Option<f64>, Option<f64>, Option<f64>);

/// The spot of a ship already within reach: no pace.
fn kept(offset: [f64; 2], meet: f64, start: f64) -> Spot {
    (Some(offset), None, Some(meet), Some(start))
}

/// The spot of a ship set out in a ring.
fn ring(offset: [f64; 2], pace: f64, meet: f64, start: f64) -> Spot {
    (Some(offset), Some(pace), Some(meet), Some(start))
}

/// No spot: the ship found none.
const UNPLACED: Spot = (None, None, None, None);

/// A unit of a type for a player, where it stands and heads.
fn facing(world: &mut World, database: &Database, name: &str, player: i32, [x, y, heading]: [f64; 3]) -> u32 {
    let id = world.spawn(database, &database.object_type(name).unwrap(), player, [x, y, heading]).unwrap();
    if let Some(place) = world.place_of(id) {
        world.units[place].z = 0.0;
    }
    id
}

fn place(world: &World, id: u32) -> usize {
    world.place_of(id).unwrap()
}

/// Ships sent at a target, the units filed for the path finder first: their spots.
fn sent(world: &mut World, database: &Database, ships: &[u32], target: u32) -> Vec<Spot> {
    world.file_solids(database);
    world.order_attack(database, ships, target, None, 0);
    ships
        .iter()
        .map(|&id| {
            let order = world.unit(id).unwrap().order;
            (order.offset, order.pace, order.meet_at, order.start_at)
        })
        .collect()
}

/// Raiders of player 1, where they stand.
fn raiders(world: &mut World, database: &Database, at: &[[f64; 2]]) -> Vec<u32> {
    at.iter().map(|&[x, y]| spawn(world, database, "Raider", 1, x, y)).collect()
}

#[test]
fn a_target_on_its_course_is_met_where_its_course_takes_it() {
    let database = database("");
    let mut world = world(&database);
    let mark = facing(&mut world, &database, "Mark", 2, [2000.0, 500.0, core::f64::consts::PI]);
    let at = place(&world, mark);
    world.units[at].speed = 50.0;
    let ships = raiders(&mut world, &database, &[[0.0, 0.0], [0.0, 150.0], [-100.0, -150.0]]);
    assert_eq!(
        sent(&mut world, &database, &ships, mark),
        [
            ring([-360.18556640461634, -114.67500928182102], 0.9368518620948413, 9.25741990397944, 0.06666666666666667),
            ring([-371.5060772216209, 69.7655687814775], 0.9209327167787424, 9.25741990397944, 0.0),
            ring([-305.9774487807895, -221.94999625501094], 1.0, 9.25741990397944, 0.13333333333333333)
        ]
    );
}

#[test]
fn a_target_all_but_as_fast_as_its_attackers_is_met_as_one_as_fast() {
    let database = database("");
    let mut world = world(&database);
    let mark = facing(&mut world, &database, "Racer", 2, [3000.0, 0.0, core::f64::consts::PI]);
    let at = place(&world, mark);
    world.units[at].speed = 50.0;
    let ships = raiders(&mut world, &database, &[[0.0, 0.0], [0.0, 200.0]]);
    assert_eq!(
        sent(&mut world, &database, &ships, mark),
        [
            ring([-371.2152059065363, 71.29706097566616], 0.9965210286591302, 10.749999973125, 0.0),
            ring([-330.06703770940885, 184.2274426293099], 1.0, 10.749999973125, 0.06666666666666667)
        ]
    );
}

#[test]
fn a_moving_target_stood_on_by_one_of_its_attackers_is_met_at_once() {
    let database = database("");
    let mut world = world(&database);
    let mark = facing(&mut world, &database, "Mark", 2, [1000.0, 0.0, core::f64::consts::FRAC_PI_2]);
    let at = place(&world, mark);
    world.units[at].speed = 50.0;
    let ships = raiders(&mut world, &database, &[[1000.0, 0.0], [-2000.0, 0.0]]);
    assert_eq!(
        sent(&mut world, &database, &ships, mark),
        [
            ring([-376.8037915442186, -30.048339020668962], 0.0, 0.0, 0.0),
            ring([-367.1882123888713, 89.75977207337998], 1.0, 0.0, 0.06666666666666667)
        ]
    );
}

#[test]
fn a_ship_at_its_very_reach_keeps_its_place_and_one_at_its_least_distance_does_not() {
    let database = database("");
    let mut world = world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
    let ships = [
        spawn(&mut world, &database, "Raider", 1, 580.0, 0.0),
        spawn(&mut world, &database, "Lancer", 1, 1000.0, -270.0),
        spawn(&mut world, &database, "Raider", 1, -2000.0, 0.0),
    ];
    assert_eq!(
        sent(&mut world, &database, &ships, mark),
        [
            kept([-420.0, 0.0], 0.0, 0.0),
            ring([-269.9891359357696, -2.4220810590267106], 0.18, 0.0, 0.0),
            ring([-362.40763814619663, -107.44628338521281], 1.0, 0.0, 0.06666666666666667)
        ]
    );
}

#[test]
fn a_spot_is_kept_by_a_structure_and_not_by_the_dead_a_field_put_down_or_a_ship_of_another_layer() {
    let clear = [
        ring([-377.25220469313786, -23.76497536642503], 0.9988096331972787, 21.5, 0.0),
        ring([-365.6414361809898, 95.86626177912167], 1.0, 21.5, 0.06666666666666667),
    ];
    for (name, player, kill, expected) in [
        ("Hauler", 1, true, clear),
        ("Nebula", -1, false, clear),
        ("Storm", -1, false, clear),
        ("Rock", -1, false, clear),
        ("Barge", 1, false, clear),
        (
            "Battery",
            1,
            false,
            [
                ring([-260.12725011339114, 4.335454168556518], 0.9988096331972787, 21.5, 0.0),
                ring([-365.0427395462099, -98.12134479611426], 1.0, 21.5, 0.06666666666666667),
            ],
        ),
    ] {
        let database = database("");
        let mut world = world(&database);
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        let there = spawn(&mut world, &database, name, player, 622.0, 0.0);
        if kill {
            world.kill(&database, there, None);
        }
        let ships = raiders(&mut world, &database, &[[-2000.0, 0.0], [-2000.0, 100.0]]);
        assert_eq!(sent(&mut world, &database, &ships, mark), expected, "{name}");
    }
}

#[test]
fn a_spot_in_an_asteroid_field_is_kept_from_ships_it_harms_but_one_sent_through_it() {
    let clear = [
        ring([-377.25220469313786, -23.76497536642503], 0.9988096331972787, 21.5, 0.0),
        ring([-365.6414361809898, 95.86626177912167], 1.0, 21.5, 0.06666666666666667),
    ];
    for (name, through, kept) in [("Raider", 0, false), ("Miner", 4, false), ("Miner", 0, true)] {
        let database = database("");
        let mut world = world(&database);
        world.fields.extend(space::field_of(&database.object_type("Belt").unwrap(), 622.0, -24.0, 1.0));
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        let ships: Vec<u32> = [[-2000.0, 0.0], [-2000.0, 100.0]]
            .iter()
            .map(|&[x, y]| spawn(&mut world, &database, name, 1, x, y))
            .collect();
        world.file_solids(&database);
        world.order_attack(&database, &ships, mark, None, through);
        let order = world.unit(ships[0]).unwrap().order;
        let first = (order.offset, order.pace, order.meet_at, order.start_at);
        assert_eq!(first != clear[0], kept, "{name} through {through}");
    }
}

#[test]
fn a_ship_just_on_the_edge_of_a_nebula_is_outside_it_and_kept_from_spots_in_one() {
    let first = |edge: f64| {
        let database = database("");
        let mut world = world(&database);
        let haze = database.object_type("Haze").unwrap();
        world.fields.extend(space::field_of(&haze, 622.0, -24.0, 1.0));
        world.fields.extend(space::field_of(&haze, -2000.0, edge, 1.0));
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        let ships: Vec<u32> = [[-2000.0, 0.0], [-2000.0, 100.0]]
            .iter()
            .map(|&[x, y]| spawn(&mut world, &database, "Raider", 1, x, y))
            .collect();
        world.file_solids(&database);
        world.order_attack(&database, &ships, mark, None, 0);
        let order = world.unit(ships[0]).unwrap().order;
        (order.offset, order.pace, order.meet_at, order.start_at)
    };
    let (outside, inside) = (first(-5000.0), first(0.0));
    assert_ne!(outside, inside);
    assert_eq!(first(-60.0), outside);
    assert_eq!(first(-59.0), inside);
}

#[test]
fn a_spot_just_its_room_clear_of_a_structure_or_of_a_ship_on_its_course_is_free() {
    let database = database("");
    let mut world = world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
    let ships = raiders(&mut world, &database, &[[-2000.0, 0.0]]);
    spawn(&mut world, &database, "Battery", 1, 622.0, -88.918_311_805_232_93);
    assert_eq!(sent(&mut world, &database, &ships, mark), [ring([-378.0, 0.0], 1.0, 21.5, 0.0)]);

    let mut world = crate::moving::world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
    let ships = raiders(&mut world, &database, &[[-2000.0, 0.0]]);
    let hauler = spawn(&mut world, &database, "Hauler", 1, 500.0, -58.918_311_805_232_93);
    let at = place(&world, hauler);
    world.units[at].speed = 50.0;
    world.time = 1.0;
    assert_eq!(sent(&mut world, &database, &ships, mark), [ring([-378.0, 0.0], 1.0, 22.5, 1.0)]);
}

#[test]
fn structures_are_given_room_more_across_the_way_than_along_it_and_slow_ships_a_floor_on_their_pace() {
    let constants = "<SpaceStaticObstacleAvoidanceBonusDistance>60</SpaceStaticObstacleAvoidanceBonusDistance>\
                     <SpaceIdleMovementSpeed>100</SpaceIdleMovementSpeed>";
    let database = database(constants);
    for (x, y, expected) in [
        (
            640.0,
            110.0,
            [
                ring(
                    [-375.25336960874176, -45.48525692227173],
                    0.9988096331972787,
                    5.513878188659973,
                    0.13333333333333333,
                ),
                ring([-253.3228692693416, 59.2664012704545], 1.0, 5.513878188659973, 0.06666666666666667),
                ring([-252.92877914119867, -60.92630873887876], 0.8333333333333334, 5.513878188659973, 0.0),
            ],
        ),
        (
            520.0,
            10.0,
            [
                ring(
                    [-375.25336960874176, -45.48525692227173],
                    0.9988096331972787,
                    5.513878188659973,
                    0.13333333333333333,
                ),
                ring([-370.5622422033821, 74.61651729477892], 1.0, 5.513878188659973, 0.06666666666666667),
                ring([-342.0040953107758, -160.9881945692223], 0.8333333333333334, 5.513878188659973, 0.0),
            ],
        ),
    ] {
        let mut world = world(&database);
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        spawn(&mut world, &database, "Battery", 1, x, y);
        let ships = raiders(&mut world, &database, &[[-2000.0, 0.0], [-2000.0, 100.0], [400.0, -900.0]]);
        assert_eq!(sent(&mut world, &database, &ships, mark), expected, "{x}, {y}");
    }
    let database = crate::attack_spots::database(
        "<SpaceStaticObstacleAvoidanceBonusDistance>-2000</SpaceStaticObstacleAvoidanceBonusDistance>",
    );
    let mut world = world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
    spawn(&mut world, &database, "Battery", 1, 622.0, 0.0);
    let ships = raiders(&mut world, &database, &[[-2000.0, 0.0]]);
    assert_eq!(sent(&mut world, &database, &ships, mark), [ring([-378.0, 0.0], 1.0, 21.5, 0.0)]);
}

#[test]
fn spots_held_by_another_live_attack_on_the_same_target_are_kept_clear() {
    for (other_at, kill, first, expected) in [
        (
            None,
            false,
            [ring([-376.1240578993759, 37.61240578993759], 1.0, 21.624689052802225, 0.0)],
            [
                ring([-260.12725011339114, 4.335454168556518], 0.9988096331972787, 21.5, 0.0),
                ring([-365.0427395462099, -98.12134479611426], 1.0, 21.5, 0.06666666666666667),
            ],
        ),
        (
            None,
            true,
            [ring([-376.1240578993759, 37.61240578993759], 1.0, 21.624689052802225, 0.0)],
            [
                ring([-377.25220469313786, -23.76497536642503], 0.9988096331972787, 21.5, 0.0),
                ring([-365.6414361809898, 95.86626177912167], 1.0, 21.5, 0.06666666666666667),
            ],
        ),
        (
            Some([1000.0, 300.0]),
            false,
            [ring([-378.0, 0.0], 1.0, 21.5, 0.0)],
            [
                ring([-377.25220469313786, -23.76497536642503], 0.9988096331972787, 21.5, 0.0),
                ring([-365.6414361809898, 95.86626177912167], 1.0, 21.5, 0.06666666666666667),
            ],
        ),
    ] {
        let database = database("");
        let mut world = world(&database);
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        let other = other_at.map_or(mark, |[x, y]| spawn(&mut world, &database, "Mark", 2, x, y));
        let held = raiders(&mut world, &database, &[[-2000.0, 300.0]]);
        assert_eq!(sent(&mut world, &database, &held, other), first);
        if kill {
            world.kill(&database, held[0], None);
        }
        let ships = raiders(&mut world, &database, &[[-2000.0, 0.0], [-2000.0, 100.0]]);
        assert_eq!(sent(&mut world, &database, &ships, mark), expected, "{other_at:?} {kill}");
    }
}

#[test]
fn a_crowd_rings_round_batteries_on_its_spots_and_goes_behind_its_target_once_the_rings_before_it_are_full() {
    let database = database("");
    let mut world = world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 0.0, 0.0);
    spawn(&mut world, &database, "Battery", 1, -378.0, 0.0);
    spawn(&mut world, &database, "Battery", 1, -330.0, -190.0);
    let at: Vec<[f64; 2]> =
        (0..12).map(|k| [-3000.0 + 60.0 * f64::from(k % 4), -150.0 + 100.0 * f64::from(k / 4)]).collect();
    let ships = raiders(&mut world, &database, &at);
    assert_eq!(
        sent(&mut world, &database, &ships, mark),
        [
            ring([-365.0932546037463, 97.93321930195162], 1.0, 21.53123049312598, 0.7333333333333333),
            ring([-151.42042874813143, -211.5581153539956], 0.9800887717585126, 21.53123049312598, 0.5333333333333333),
            ring([-81.76320461304529, -116.49756618933863], 0.9601794060004156, 21.53123049312598, 0.3333333333333333),
            ring([359.56839684284586, -112.49377472532923], 0.9402720212354809, 21.53123049312598, 0.13333333333333333),
            ring([-260.1249814447725, -4.4695013993947175], 0.99825764389141, 21.53123049312598, 0.6666666666666666),
            ring([-230.3558761354284, -120.91795873352156], 0.9783109217411211, 21.53123049312598, 0.4666666666666667),
            ring([-141.78853586173653, -12.3659069549749], 0.9583645873031779, 21.53123049312598, 0.26666666666666666),
            ring([376.6993338735651, 6.472497145593902], 0.9384186653158858, 21.53123049312598, 0.06666666666666667),
            ring([-158.59894141834042, 206.23132205216618], 0.99825764389141, 21.53123049312598, 0.6),
            ring([-234.37393230745607, 112.93291047848919], 0.9783109217411211, 21.53123049312598, 0.4),
            ring([-100.6957533395423, 100.58464006008123], 0.9583645873031779, 21.53123049312598, 0.2),
            ring([355.4915273850406, 124.78002771893551], 0.9384186653158858, 21.53123049312598, 0.0)
        ]
    );

    let mut world = crate::moving::world(&database);
    let mark = spawn(&mut world, &database, "Mark", 2, 0.0, 0.0);
    spawn(&mut world, &database, "Battery", 1, 60.0, 0.0);
    spawn(&mut world, &database, "Battery", 1, 0.0, 70.0);
    let at: Vec<[f64; 2]> =
        (0..40).map(|k| [-3000.0 + 60.0 * f64::from(k % 8), -300.0 + 100.0 * f64::from(k / 8)]).collect();
    let ships = raiders(&mut world, &database, &at);
    assert_eq!(
        sent(&mut world, &database, &ships, mark),
        [
            ring([-295.22986309195915, -236.0578910748443], 1.0, 18.064502725028873, 1.4),
            ring(
                [-206.20002828980063, -316.80522144258515],
                0.9802757708345572,
                18.064502725028873,
                1.0666666666666667
            ),
            ring(
                [-147.44951218519702, -214.34463783997455],
                0.9605572789529648,
                18.064502725028873,
                0.7333333333333333
            ),
            ring([309.8912571799121, -214.27013343800604], 0.9408448862253204, 18.064502725028873, 0.4),
            ring([226.63980821397877, -300.9629191326039], 0.9211389855074468, 18.064502725028873, 0.06666666666666667),
            UNPLACED,
            UNPLACED,
            UNPLACED,
            ring([-377.7574310546437, -13.539692869342067], 0.9966232928816879, 18.064502725028873, 1.3333333333333333),
            ring([-354.41016020121, -131.44366985957393], 0.9768307500684439, 18.064502725028873, 1.0),
            ring([-228.06126263544888, -125.19202410508117], 0.957041136394254, 18.064502725028873, 0.6666666666666666),
            ring([376.51316544918666, 13.49509553581314], 0.9372546378080505, 18.064502725028873, 0.3333333333333333),
            ring([361.6033845715091, -105.76990888961122], 0.9174714563146612, 18.064502725028873, 0.0),
            UNPLACED,
            UNPLACED,
            UNPLACED,
            ring([-362.91112433787976, 105.73322955351337], 0.9943396979752069, 18.064502725028873, 1.2666666666666666),
            ring([-259.99642518363163, -9.318868286151671], 0.9745007160078367, 18.064502725028873, 0.9333333333333333),
            ring([-79.57684280032274, -118.00182475947885], 0.9546627388007601, 18.064502725028873, 0.6),
            ring([353.1031501824413, 131.38663056538005], 0.9348258303956162, 18.064502725028873, 0.26666666666666666),
            UNPLACED,
            UNPLACED,
            UNPLACED,
            UNPLACED,
            ring([-311.3722921033811, 214.3158783438285], 0.9931560690081093, 18.064502725028873, 1.2),
            ring([-236.4388718780717, 108.54327376409479], 0.973292947627947, 18.064502725028873, 0.8666666666666667),
            ring(
                [-141.53331942818923, -15.007466417493049],
                0.9534298262477849,
                18.064502725028873,
                0.5333333333333333
            ),
            ring([293.7559035660239, 235.90623238947333], 0.9335667048676227, 18.064502725028873, 0.2),
            UNPLACED,
            UNPLACED,
            UNPLACED,
            UNPLACED,
            ring([-228.3518242635714, 301.22988622561843], 0.9943396979752069, 18.064502725028873, 1.1333333333333333),
            ring([-162.41664343460386, 203.23832401847633], 0.9745007160078367, 18.064502725028873, 0.8),
            ring([-102.55369279967901, 98.68963800614075], 0.9546627388007601, 18.064502725028873, 0.4666666666666667),
            ring([204.51151822023058, 316.4163716929698], 0.9348258303956162, 18.064502725028873, 0.13333333333333333),
            UNPLACED,
            UNPLACED,
            UNPLACED,
            UNPLACED
        ]
    );
}

#[test]
fn courses_worked_out_for_one_attack_are_kept_a_third_of_a_second_for_the_next() {
    for (case, first) in [
        ("in reach", [kept([-700.0, 0.0], 1.0, 1.0)]),
        ("squadron", [ring([-660.0872669579379, -330.043633478969], 1.0, 61.86893258332632, 1.0)]),
        ("no fighters", [ring([-643.9875775199395, -321.9937887599697], 1.0, 62.202265916659655, 1.0)]),
    ] {
        let database = database("");
        let mut world = world(&database);
        world.time = 1.0;
        let mark = spawn(&mut world, &database, "Mark", 2, 1000.0, 0.0);
        let hauler = facing(&mut world, &database, "Hauler", 3, [600.0, 50.0, -core::f64::consts::FRAC_PI_2]);
        let on_its_way = place(&world, hauler);
        world.units[on_its_way].speed = 50.0;
        let (hulk, target) = if case == "in reach" {
            (spawn(&mut world, &database, "Hulk", 1, 300.0, 0.0), mark)
        } else {
            let hulk = spawn(&mut world, &database, "Hulk", 1, -3000.0, 0.0);
            let squad = spawn(&mut world, &database, "Wing_Squadron", 2, 1000.0, 2000.0);
            let at = world.squad_place(squad).unwrap();
            for fighter in world.squads[at].fighters.clone() {
                let fighter = place(&world, fighter);
                world.units[fighter].speed = 0.0;
            }
            if case == "no fighters" {
                world.squads[at].fighters.clear();
            }
            (hulk, squad)
        };
        world.file_solids(&database);
        assert_eq!(sent(&mut world, &database, &[hulk], target), first, "{case}");
        world.units[on_its_way].y = -5000.0;
        let ships = raiders(&mut world, &database, &[[-2000.0, 0.0], [-2000.0, 100.0]]);
        let expected = if case == "no fighters" {
            [
                ring([-260.12725011339114, 4.335454168556518], 0.9988096331972787, 22.5, 1.0),
                ring([-361.5701911278188, 110.23156030734806], 1.0, 22.5, 1.0666666666666667),
            ]
        } else {
            [
                ring([-377.25220469313786, -23.76497536642503], 0.9988096331972787, 22.5, 1.0),
                ring([-365.6414361809898, 95.86626177912167], 1.0, 22.5, 1.0666666666666667),
            ]
        };
        assert_eq!(sent(&mut world, &database, &ships, mark), expected, "{case}");
    }
}

/// A unit laid down for a case a search found: its type, player, where it stands and heads, and its speed.
type Laid = (&'static str, i32, f64, f64, f64, f64);

/// Lancers and raiders sent at a mark going away from them: its third ring is behind it.
const BEHIND: [Laid; 15] = [
    ("Mark", 2, 0.0, 0.0, 5.5, 50.0),
    ("Lancer", 1, 1072.0, -1273.0, 4.5, 0.0),
    ("Raider", 1, 1303.0, -1106.0, 4.5, 0.0),
    ("Raider", 1, 1471.0, -1451.0, 1.25, 0.0),
    ("Lancer", 1, 1621.0, -1160.0, 0.5, 0.0),
    ("Raider", 1, 1110.0, -1485.0, 5.0, 0.0),
    ("Raider", 1, 1279.0, -1253.0, 5.0, 0.0),
    ("Lancer", 1, 1600.0, -1458.0, 1.75, 0.0),
    ("Lancer", 1, 1735.0, -1263.0, 2.75, 0.0),
    ("Lancer", 1, 1389.0, -1590.0, 4.5, 0.0),
    ("Lancer", 1, 1201.0, -1095.0, 2.0, 0.0),
    ("Lancer", 1, 1757.0, -1105.0, 2.5, 0.0),
    ("Lancer", 1, 1163.0, -1518.0, 0.75, 0.0),
    ("Lancer", 1, 1464.0, -1436.0, 3.0, 0.0),
    ("Raider", 1, 1551.0, -1344.0, 3.75, 0.0),
];

/// Lancers and raiders sent at a mark among batteries and haulers: the middle ship's first spot is blocked.
const ROUND: [Laid; 23] = [
    ("Mark", 2, 0.0, 0.0, 4.0, 0.0),
    ("Raider", 1, -1600.0, -2320.0, 4.25, 0.0),
    ("Lancer", 1, -959.0, -2054.0, 5.0, 0.0),
    ("Lancer", 1, -1487.0, -1802.0, 0.75, 0.0),
    ("Lancer", 1, -1237.0, -2392.0, 2.5, 0.0),
    ("Raider", 1, -971.0, -1972.0, 5.25, 0.0),
    ("Lancer", 1, -1201.0, -2076.0, 0.5, 0.0),
    ("Lancer", 1, -1259.0, -2011.0, 1.5, 0.0),
    ("Lancer", 1, -1670.0, -2290.0, 5.25, 0.0),
    ("Raider", 1, -1332.0, -2453.0, 5.75, 0.0),
    ("Raider", 1, -1577.0, -2425.0, 4.0, 0.0),
    ("Raider", 1, -1013.0, -1930.0, 3.75, 0.0),
    ("Raider", 1, -1618.0, -1911.0, 2.75, 0.0),
    ("Lancer", 1, -1594.0, -2087.0, 2.0, 0.0),
    ("Lancer", 1, -1450.0, -2192.0, 2.0, 0.0),
    ("Raider", 1, -1609.0, -2227.0, 2.0, 0.0),
    ("Hauler", 1, 60.0, 28.0, 1.25, 0.0),
    ("Hauler", 1, -292.0, -27.0, 1.0, 0.0),
    ("Battery", 1, -265.0, -240.0, 5.75, 50.0),
    ("Battery", 1, 221.0, 338.0, 0.75, 0.0),
    ("Battery", 1, 367.0, 126.0, 1.0, 50.0),
    ("Battery", 1, -184.0, 139.0, 3.5, 0.0),
    ("Hauler", 1, 276.0, 145.0, 5.5, 50.0),
];

/// The units of a case laid down, its ships (all but the first and the last `others`) sent at the first: their spots.
fn laid(database: &Database, units: &[Laid], others: usize) -> Vec<Spot> {
    let mut world = world(database);
    let ids: Vec<u32> = units
        .iter()
        .map(|&(name, player, x, y, heading, speed)| {
            let id = facing(&mut world, database, name, player, [x, y, heading]);
            let at = place(&world, id);
            world.units[at].speed = speed;
            id
        })
        .collect();
    sent(&mut world, database, &ids[1..ids.len() - others], ids[0])
}

#[test]
fn rings_go_on_turning_the_way_they_go_behind_the_target_and_hold_no_more_than_their_depth_lets() {
    let database = database("");
    assert_eq!(
        laid(&database, &BEHIND, 0),
        [
            UNPLACED,
            UNPLACED,
            ring([212.03846628396957, -312.92760954562937], 0.6941694549564776, 8.316276827619804, 0.4666666666666667),
            ring([-161.68230699012693, -216.23790510997446], 0.9416191901560756, 8.316276827619804, 0.2),
            ring([-270.5162518033009, -11.366290610939132], 0.6562725511503662, 8.316276827619804, 0.06666666666666667),
            ring([-139.54091591788813, 232.02708427413404], 0.6327016681349374, 8.316276827619804, 0.0),
            ring([324.735228058757, -193.47100986356327], 0.964998886990528, 8.316276827619804, 0.6666666666666666),
            ring([372.9240962012925, 61.73830636200759], 0.941400665766737, 8.316276827619804, 0.6),
            ring([91.62881107143397, -366.72627528121757], 1.0, 8.316276827619804, 0.5333333333333333),
            UNPLACED,
            ring([235.65601676218148, 131.7810371934537], 0.9049163652818957, 8.316276827619804, 0.26666666666666666),
            ring([-243.7952089776998, 117.78001159568166], 0.8860344242853944, 8.316276827619804, 0.13333333333333333),
            ring([-22.525741049948692, -269.058712905103], 0.9147912704587285, 8.316276827619804, 0.3333333333333333),
            ring([371.4365113364977, -70.13499872511483], 0.6935446669630694, 8.316276827619804, 0.4)
        ]
    );
}

#[test]
fn a_middle_ship_whose_first_spot_is_blocked_looks_to_one_side_and_then_the_other() {
    let database = database("");
    assert_eq!(
        laid(&database, &ROUND, 7),
        [
            ring(
                [-335.95751567414413, -173.25284315721126],
                0.7465617381314584,
                14.817464723287689,
                0.5333333333333333
            ),
            UNPLACED,
            UNPLACED,
            ring([34.648717647613445, -267.76756033055227], 0.936716208512876, 14.817464723287689, 0.3333333333333333),
            UNPLACED,
            ring([266.43222223093494, 48.18823517254948], 0.8140498536578354, 14.817464723287689, 0.06666666666666667),
            ring([170.38713537400912, 210.41972139274006], 0.8038165164685291, 14.817464723287689, 0.0),
            ring([-175.28363318448825, -334.90244540409947], 1.0, 14.817464723287689, 0.6),
            ring([-107.8042504669362, -224.1250384701974], 0.7199048080129494, 14.817464723287689, 0.4666666666666667),
            ring([-49.56168263454568, -374.73676042581224], 0.7652287004881633, 14.817464723287689, 0.6666666666666666),
            UNPLACED,
            ring([-92.34658861493122, 254.5198275638735], 0.6520984843639607, 14.817464723287689, 0.13333333333333333),
            ring([38.84915429072777, 267.95331358812206], 0.9051724355506808, 14.817464723287689, 0.2),
            ring(
                [171.27896759120677, -208.71874678832842],
                0.9039256855986443,
                14.817464723287689,
                0.26666666666666666
            ),
            ring([-200.3199715623187, -147.3963984677957], 0.7010582342036666, 14.817464723287689, 0.4)
        ]
    );
}
