//! Attacks given to a group and the forces they send at their target, on a database built here: ships sent to spots
//! off the target in rings, set off in turn, those within reach keeping theirs; squadrons flown in wings; a force
//! looked at again every tenth frame by its number once its ships have all set off; a ship late for its meeting
//! leaving the target's course as it was. Every value expected is the reference's own: its `orders.js`
//! (`orderAttack`, `attackSlots`, `recheckForces`, `leadPoint`) and `sim.js`'s `updateShip` on the same units and
//! times.

use std::collections::BTreeMap;

use xml::Database;

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Raider"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>4</Max_Speed><Max_Rate_Of_Turn>2</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Lancer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>3</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn>
<HardPoints>HP_Gun</HardPoints><Targeting_Max_Attack_Distance>600</Targeting_Max_Attack_Distance>
<Targeting_Min_Attack_Distance>250</Targeting_Min_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Capital</Space_Layer><Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn>
<HardPoints>HP_Gun, HP_Gun</HardPoints><Targeting_Max_Attack_Distance>800</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Battery"><Tactical_Health>100</Tactical_Health><HardPoints>HP_Gun</HardPoints>
<Targeting_Max_Attack_Distance>500</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Hauler"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>3</Max_Speed></SpaceUnit>
<SpaceUnit Name="Mark"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Space_Layer>Frigate</Space_Layer><Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>1</Max_Rate_Of_Turn>
<HardPoints>HP_Engine, HP_Engine</HardPoints></SpaceUnit>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health>
<Max_Speed>5</Max_Speed><Min_Speed>1</Min_Speed><Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance>
<Projectile_Types>Bolt</Projectile_Types></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<Projectile Name="Bolt"><AI_Combat_Power>10</AI_Combat_Power></Projectile>
</Units>
"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fire_Cone_Width>120</Fire_Cone_Width></HardPoint>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type><Health>50</Health></HardPoint>
</HardPoints>
"#;

use space::{Force, Order, OrderKind, World};

use crate::moving::world;
use crate::orders::spawn;

use OrderKind::{Attack, Idle};

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants/>"),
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

/// A hardpoint, by its unit's number and place.
type Aim = Option<(u32, usize)>;

/// What an order is: its kind, target, offset from the target, pace, when its ships meet and when it sets off, its
/// force, the fields it passes through and the hardpoint it aims at.
type Given = (OrderKind, Option<u32>, Option<[f64; 2]>, Option<f64>, Option<f64>, Option<f64>, Option<u32>, u32, Aim);

/// What a unit was sent to do: its order, the hardpoint it aims at and what it is set on.
type Ship = (Given, Aim, Option<u32>);

fn ship(world: &World, id: u32) -> Ship {
    let unit = world.unit(id).unwrap();
    let Order { kind, target, offset, pace, meet_at, start_at, force, through, hardpoint, .. } = unit.order;
    ((kind, target, offset, pace, meet_at, start_at, force, through, hardpoint), unit.target_hp, unit.target)
}

fn ships(world: &World, ids: &[u32]) -> Vec<Ship> {
    ids.iter().map(|&id| ship(world, id)).collect()
}

/// A ship sent by a force at a target, through fields, aiming at a hardpoint and set on a unit: given its offset from
/// the target, its pace, when its ships meet and when it sets off.
fn sent(target: u32, force: u32, through: u32, aim: Aim, on: u32) -> impl Fn([f64; 2], Option<f64>, f64, f64) -> Ship {
    move |offset, pace, meet, start| {
        ((Attack, Some(target), Some(offset), pace, Some(meet), Some(start), Some(force), through, None), aim, Some(on))
    }
}

/// A squadron's order: its kind, target, the hardpoint it aims at, its wing, force and the fields it passes through.
fn squad(world: &World, id: u32) -> (OrderKind, Option<u32>, Aim, Option<u32>, Option<u32>, u32) {
    let order = &world.squad(id).unwrap().order;
    (order.kind, order.target, order.hardpoint, order.wing, order.force, order.through)
}

/// A force: its number; target, hardpoint and fields; ships and squadrons; when its ships have set off and how many
/// times their spots were worked out again.
fn force(
    id: u32,
    (target, hardpoint, through): (u32, Aim, u32),
    (ships, squads): (&[u32], &[u32]),
    (stagger_end, replans): (f64, u32),
) -> Force {
    Force { id, target, hardpoint, through, ships: ships.to_vec(), squads: squads.to_vec(), stagger_end, replans }
}

/// The forces looked at again at a time, the units in ships' way filed first, as the step does.
fn recheck(world: &mut World, database: &Database, time: f64) {
    world.time = time;
    world.file_solids(database);
    world.recheck_forces(database);
}

/// The first group: four raiders (the last within reach), a lancer, a hulk, a battery, a hauler and a squadron of
/// player 1 sent at a mark of player 2's (1) at 3000, 0, aiming at its second hardpoint, through fields of bit 4.
fn first_group(database: &Database) -> World {
    let mut world = world(database);
    spawn(&mut world, database, "Mark", 2, 3000.0, 0.0);
    for [x, y] in [[0.0, 0.0], [0.0, 200.0], [0.0, -200.0], [2700.0, 200.0]] {
        spawn(&mut world, database, "Raider", 1, x, y);
    }
    spawn(&mut world, database, "Lancer", 1, -300.0, 100.0);
    spawn(&mut world, database, "Hulk", 1, -500.0, 0.0);
    spawn(&mut world, database, "Battery", 1, 2700.0, -100.0);
    spawn(&mut world, database, "Hauler", 1, 0.0, 400.0);
    spawn(&mut world, database, "Wing_Squadron", 1, -200.0, 300.0);
    world.file_solids(database);
    assert_eq!(world.order_attack(database, &[2, 3, 4, 5, 6, 7, 8, 9, 10], 1, Some(1), 4), 8);
    world
}

#[test]
fn a_group_sent_at_a_unit_goes_to_spots_as_one_force_and_its_squadron_in_a_wing() {
    let database = database();
    let world = first_group(&database);
    assert_eq!(world.forces, [force(1, (1, Some((1, 1)), 4), (&[2, 3, 4, 5, 6, 7], &[10]), (1.0 / 3.0, 0))]);
    assert_eq!(world.force_seq, 1);
    let spot = sent(1, 1, 4, Some((1, 1)), 1);
    assert_eq!(
        ships(&world, &[2, 3, 4, 5, 6, 7, 8]),
        [
            spot([-377.41226707812893, -21.070848557832523], Some(0.42857142857142855), 0.0, 0.06666666666666667),
            spot([-364.9476464042855, 98.47444025721832], Some(0.43006762150126754), 0.0, 0.13333333333333333),
            spot([-260.089665274189, 6.192611077956877], Some(0.43006762150126754), 0.0, 0.0),
            spot([-300.0, 200.0], None, 0.0, 0.0),
            spot([-557.8419039492283, 13.281950094029238], Some(0.6293558782337577), 0.0, 0.2),
            spot([-738.0, 0.0], Some(1.0), 44.66666666666667, 0.0),
            ((Attack, Some(1), None, None, None, None, None, 4, None), Some((1, 1)), Some(1)),
        ]
    );
    assert_eq!(ship(&world, 9), ((Idle, None, None, None, None, None, None, 0, None), None, None));
    assert_eq!(squad(&world, 10), (Attack, Some(1), Some((1, 1)), Some(1), Some(1), 4));
    let wings: Vec<_> = world.wings.iter().map(|wing| (wing.id, wing.squads.clone(), wing.kind, wing.target)).collect();
    assert_eq!(wings, [(1, vec![10], Attack, Some(1))]);
}

/// The first group's force looked at again: before its ships have set off, at another's frame, then at its own
/// twice, the mark gone on to 9000, 0.
fn rechecked(world: &mut World, database: &Database) {
    let mark = world.place_of(1).unwrap();
    world.units[mark].x = 9000.0;
    for frame in [1.0, 12.0, 11.0, 21.0] {
        recheck(world, database, frame / 30.0);
    }
}

#[test]
fn a_force_is_looked_at_again_at_its_own_frames_once_its_ships_have_set_off() {
    let database = database();
    let mut world = first_group(&database);
    let mark = world.place_of(1).unwrap();
    world.units[mark].x = 9000.0;
    let unchanged = [force(1, (1, Some((1, 1)), 4), (&[2, 3, 4, 5, 6, 7], &[10]), (1.0 / 3.0, 0))];
    recheck(&mut world, &database, 1.0 / 30.0);
    assert_eq!(world.forces, unchanged);
    recheck(&mut world, &database, 12.0 / 30.0);
    assert_eq!(world.forces, unchanged);
    recheck(&mut world, &database, 11.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, Some((1, 1)), 4), (&[2, 3, 4, 5, 6, 7], &[10]), (0.7, 2))]);
    let spot = sent(1, 1, 4, Some((1, 1)), 1);
    assert_eq!(
        ships(&world, &[2, 3, 4, 5, 6, 7]),
        [
            spot([-355.89935379409326, -127.35638958822258], Some(1.0), 49.393115031064745, 0.5),
            spot([-354.0703920608594, 132.35617653086308], Some(1.0), 49.393115031064745, 0.5666666666666667),
            spot([-297.92688313082, -232.64473410751216], Some(1.0), 49.393115031064745, 0.4333333333333333),
            spot([-294.6208103188783, 236.81760518814386], Some(1.0), 49.393115031064745, 0.36666666666666664),
            spot([-377.9906272083699, 2.6619058254110533], Some(1.0), 49.393115031064745, 0.6333333333333333),
            spot([-738.0, 0.0], Some(1.0), 145.03333333333336, 0.36666666666666664),
        ]
    );
    assert_eq!(squad(&world, 10), (Attack, Some(1), Some((1, 1)), Some(1), Some(1), 4));
    recheck(&mut world, &database, 21.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, Some((1, 1)), 4), (&[2, 3, 4, 5, 6, 7], &[10]), (1.0333333333333332, 4))]);
    assert_eq!(
        ships(&world, &[2, 3, 4, 5, 6, 7]),
        [
            spot([-355.89935379409326, -127.35638958822258], Some(1.0), 49.72644836439808, 0.8333333333333333),
            spot([-354.0703920608594, 132.35617653086308], Some(1.0), 49.72644836439808, 0.8999999999999999),
            spot([-297.92688313082, -232.64473410751216], Some(1.0), 49.72644836439808, 0.7666666666666666),
            spot([-294.6208103188783, 236.81760518814386], Some(1.0), 49.72644836439808, 0.7),
            spot([-377.9906272083699, 2.6619058254110533], Some(1.0), 49.72644836439808, 0.9666666666666666),
            spot([-738.0, 0.0], Some(1.0), 145.36666666666667, 0.7),
        ]
    );
}

#[test]
fn a_force_aims_anew_once_its_hardpoint_is_lost_and_goes_once_none_are_left_in_it() {
    let database = database();
    let mut world = first_group(&database);
    rechecked(&mut world, &database);
    let mark = world.place_of(1).unwrap();
    (world.units[mark].hardpoints[1].alive, world.units[mark].hardpoints[1].health) = (false, 0.0);
    recheck(&mut world, &database, 31.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, Some((1, 0)), 4), (&[2, 3, 4, 5, 6, 7], &[10]), (1.3666666666666667, 6))]);
    let spot = sent(1, 1, 4, Some((1, 0)), 1);
    assert_eq!(
        ships(&world, &[2, 3, 4, 5, 6, 7]),
        [
            spot([-355.89935379409326, -127.35638958822258], Some(1.0), 50.05978169773141, 1.1666666666666667),
            spot([-354.0703920608594, 132.35617653086308], Some(1.0), 50.05978169773141, 1.2333333333333334),
            spot([-297.92688313082, -232.64473410751216], Some(1.0), 50.05978169773141, 1.1),
            spot([-294.6208103188783, 236.81760518814386], Some(1.0), 50.05978169773141, 1.0333333333333334),
            spot([-377.9906272083699, 2.6619058254110533], Some(1.0), 50.05978169773141, 1.3),
            spot([-738.0, 0.0], Some(1.0), 145.70000000000002, 1.0333333333333334),
        ]
    );
    assert_eq!(squad(&world, 10), (Attack, Some(1), Some((1, 0)), Some(1), Some(1), 4));
    world.kill(&database, 2, None);
    let place = world.place_of(3).unwrap();
    world.set_order(place, Order::of(Idle), false);
    recheck(&mut world, &database, 41.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, Some((1, 0)), 4), (&[4, 5, 6, 7], &[10]), (1.5666666666666667, 8))]);
    for id in [4, 5, 6, 7] {
        let place = world.place_of(id).unwrap();
        world.set_order(place, Order::of(Idle), false);
    }
    recheck(&mut world, &database, 51.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, Some((1, 0)), 4), (&[], &[10]), (1.5666666666666667, 8))]);
    let place = world.squad_place(10).unwrap();
    world.set_squad_order(place, Order::of(Idle), false);
    recheck(&mut world, &database, 61.0 / 30.0);
    assert_eq!((world.forces.len(), world.force_seq), (0, 1));
}

#[test]
fn ships_sent_at_a_squadron_are_set_on_its_first_fighter_and_wait_while_it_attacks_them() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Wing_Squadron", 2, 2500.0, 1500.0);
    spawn(&mut world, &database, "Raider", 1, 0.0, 0.0);
    spawn(&mut world, &database, "Raider", 1, 0.0, 300.0);
    spawn(&mut world, &database, "Lancer", 1, 100.0, -200.0);
    world.file_solids(&database);
    assert_eq!(world.squad(1).unwrap().fighters, [2, 3]);
    assert_eq!(world.order_attack(&database, &[4, 5, 6], 1, None, 0), 3);
    assert_eq!(world.forces, [force(1, (1, None, 0), (&[4, 5, 6], &[]), (0.2, 0))]);
    let spot = sent(1, 1, 0, None, 2);
    assert_eq!(
        ships(&world, &[4, 5, 6]),
        [
            spot([-321.87892029517843, -198.1866813628253], Some(0.7380725263945311), 0.0, 0.06666666666666667),
            spot([-367.82321182531405, -87.12109298275732], Some(0.7010707585527243), 0.0, 0.0),
            spot([-234.2025316319132, -296.7038492793829], Some(1.0), 0.0, 0.13333333333333333),
        ]
    );
    // Attacking a ship of the force, it is not looked at again however far it flies.
    let place = world.squad_place(1).unwrap();
    world.set_squad_order(place, Order { target: Some(5), ..Order::of(Attack) }, false);
    let fly = |world: &mut World, by: f64| {
        for fighter in [2, 3] {
            let at = world.place_of(fighter).unwrap();
            world.units[at].x += by;
        }
    };
    fly(&mut world, 4000.0);
    recheck(&mut world, &database, 21.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, None, 0), (&[4, 5, 6], &[]), (0.2, 0))]);
    // Attacking another, it is.
    spawn(&mut world, &database, "Hauler", 1, -3000.0, 0.0);
    world.set_squad_order(place, Order { target: Some(7), ..Order::of(Attack) }, false);
    recheck(&mut world, &database, 31.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, None, 0), (&[4, 5, 6], &[]), (1.2333333333333334, 1))]);
    assert_eq!(
        ships(&world, &[4, 5, 6]),
        [
            spot([-367.3008018859873, -89.29793353662217], Some(1.0), 1.0333333333333334, 1.1666666666666667),
            spot([-376.7657054774527, 30.522175153117132], Some(1.0), 1.0333333333333334, 1.0333333333333334),
            spot([-314.26792676583864, -210.04682860329353], Some(1.0), 1.0333333333333334, 1.1),
        ]
    );
    // In the fog, not while its team does not see it.
    world.fog = true;
    fly(&mut world, -6000.0);
    let see = |world: &mut World, seen: i32| {
        for fighter in [2, 3] {
            let at = world.place_of(fighter).unwrap();
            world.units[at].seen_by = seen;
        }
    };
    see(&mut world, 0);
    recheck(&mut world, &database, 41.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, None, 0), (&[4, 5, 6], &[]), (1.2333333333333334, 1))]);
    see(&mut world, 1);
    recheck(&mut world, &database, 51.0 / 30.0);
    assert_eq!(world.forces, [force(1, (1, None, 0), (&[4, 5, 6], &[]), (1.9, 2))]);
    assert_eq!(
        ships(&world, &[4, 5, 6]),
        [
            spot([-109.02822380857822, -361.93486487646715], Some(1.0), 1.7, 1.7666666666666666),
            spot([-217.13782590096753, -309.41099618953604], Some(1.0), 1.7, 1.7),
            spot([21.948020641649464, -377.36227208070727], Some(1.0), 1.7, 1.8333333333333333),
        ]
    );
}

#[test]
fn a_crowd_goes_in_rings_set_off_in_turn_and_a_second_force_keeps_off_the_first() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Mark", 2, 0.0, 0.0);
    for k in 0..12 {
        let (column, row) = (f64::from(k % 4), f64::from(k / 4));
        spawn(&mut world, &database, "Raider", 1, -3000.0 + 60.0 * column, -300.0 + 200.0 * row);
    }
    world.file_solids(&database);
    let first: Vec<u32> = (2..14).collect();
    world.order_attack(&database, &first, 1, None, 0);
    assert_eq!(world.forces, [force(1, (1, None, 0), (&first, &[]), (0.8, 0))]);
    let spot = sent(1, 1, 0, None, 1);
    let meet = 21.624689052802225;
    assert_eq!(
        ships(&world, &first),
        [
            spot([-354.60381287405585, -130.92034179294507], Some(1.0), meet, 0.7333333333333333),
            spot([-295.5780131091869, -235.6218117374225], Some(0.9802757708345572), meet, 0.5333333333333333),
            spot([-206.6674755637456, -316.5004811119702], Some(0.9605572789529648), meet, 0.3333333333333333),
            spot([-132.46909371472836, -223.91275449335382], Some(0.9408448862253204), meet, 0.13333333333333333),
            spot([-362.7546441529996, 106.26884842431772], Some(0.9943396979752069), meet, 0.6666666666666666),
            spot([-377.77700691815494, -12.982027729146218], Some(0.9745007160078367), meet, 0.4666666666666667),
            spot([-258.75325003413076, -27.050656390871808], Some(0.9546627388007601), meet, 0.26666666666666666),
            spot([-218.98036893615702, -140.47270352273776], Some(0.9348258303956162), meet, 0.06666666666666667),
            spot([-227.90689601123879, 301.56665391008073], Some(0.9943396979752069), meet, 0.6),
            spot([-311.05557697007504, 214.77529661442384], Some(0.9745007160078367), meet, 0.4),
            spot([-175.9154342093616, 191.67353083129188], Some(0.9546627388007601), meet, 0.2),
            spot([-243.2987541778446, 92.1449870036953], Some(0.9348258303956162), meet, 0.0),
        ]
    );
    for k in 0..3 {
        spawn(&mut world, &database, "Raider", 3, -2800.0, 600.0 + 150.0 * f64::from(k));
    }
    world.file_solids(&database);
    world.order_attack(&database, &[14, 15, 16], 1, None, 0);
    let spot = sent(1, 2, 0, None, 1);
    let meet = 20.36303510546059;
    assert_eq!(
        ships(&world, &[14, 15, 16]),
        [
            spot([-137.48024952372512, 36.82506683671209], Some(0.9718652361512388), meet, 0.0),
            spot([-67.35681927318105, 251.29274026879978], Some(0.9847222525914671), meet, 0.06666666666666667),
            spot([-123.09545788927689, 357.39545079229714], Some(1.0), meet, 0.13333333333333333),
        ]
    );
    let forces: Vec<_> = world.forces.iter().map(|force| (force.id, force.target)).collect();
    assert_eq!(forces, [(1, 1), (2, 1)]);
}

#[test]
fn a_ship_standing_where_a_spot_would_be_keeps_the_ring_off_it() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Mark", 2, 0.0, 0.0);
    spawn(&mut world, &database, "Hauler", 1, -360.0, 0.0);
    spawn(&mut world, &database, "Raider", 1, -2000.0, 0.0);
    spawn(&mut world, &database, "Raider", 1, -2000.0, 100.0);
    world.file_solids(&database);
    world.order_attack(&database, &[3, 4], 1, None, 0);
    let spot = sent(1, 1, 0, None, 1);
    assert_eq!(
        ships(&world, &[3, 4]),
        [
            spot([-248.21476478261292, 77.93852037545066], Some(0.9973267431193631), 13.166666666666668, 0.0),
            spot([-351.86178067157, 138.12055351261782], Some(1.0), 13.166666666666668, 0.06666666666666667),
        ]
    );
}

/// A ship late for its meeting leads its target at the target's place without asking for the target's course, so
/// the courses are not worked out afresh for it; a ship sent at the target later has them worked out then, and its
/// spot follows them (`leadPoint` returning before `trackOf`). A raider turned away is late; the mark turns as it
/// goes, so courses worked out at different times lead it to different places.
#[test]
fn a_ship_late_for_its_meeting_leaves_the_targets_course_to_be_worked_out_when_next_asked() {
    let database = database();
    let mut world = world(&database);
    spawn(&mut world, &database, "Mark", 2, 0.0, 0.0);
    spawn(&mut world, &database, "Raider", 1, -600.0, 300.0);
    spawn(&mut world, &database, "Lancer", 1, 1500.0, 300.0);
    let [mark, raider, lancer] = [1, 2, 3].map(|id| world.place_of(id).unwrap());
    world.units[raider].heading = core::f64::consts::PI;
    world.set_order(mark, Order { point: Some([0.0, 4000.0]), ..Order::of(OrderKind::Move) }, false);
    let step = |world: &mut World, places: &[usize]| {
        world.time += 0.1;
        world.file_solids(&database);
        for &place in places {
            world.update_ship(&database, place, 0.1);
        }
    };
    for _ in 0..2 {
        step(&mut world, &[mark]);
    }
    assert_eq!(world.order_attack(&database, &[2], 1, None, 0), 1);
    assert_eq!(world.units[raider].order.meet_at, Some(4.073504173385133));
    for _ in 0..45 {
        step(&mut world, &[mark, raider]);
    }
    assert_eq!(world.order_attack(&database, &[3], 1, None, 0), 1);
    let order = &world.units[lancer].order;
    assert_eq!(
        (order.offset, order.meet_at, order.start_at),
        (Some([517.0384494410685, -209.84575716362644]), Some(16.473960993118247), Some(4.699999999999999))
    );
    step(&mut world, &[mark, raider, lancer]);
    assert_eq!(world.paths.slot_of(3), Some([555.3936129049705, 683.3789203411018]));
}
