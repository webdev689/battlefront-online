//! Fighters firing once they have flown, a world's turns at a time: a squadron's own weapons' volleys at a ship's
//! hardpoint and at a squadron's nearest fighter, a fighter that fires straight ahead and one whose turret cannot
//! bear, energy spent, a cloaked fighter holding its fire, and fighters' hardpoints. Every value expected is the
//! reference's own: its `World`'s turns as the comparison takes them (`updateSome`, `moveFighters` with its firing,
//! `updateSquad`, `updateProjectiles`), on the same units.

use std::collections::BTreeMap;

use xml::Database;

use crate::moving::{attack, world};
use crate::squads_flight::turn_between;
use space::World;

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Gnat"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<Projectile_Types>Bolt</Projectile_Types><Projectile_Fire_Pulse_Count>2</Projectile_Fire_Pulse_Count>
<Projectile_Fire_Pulse_Delay_Seconds>0.2</Projectile_Fire_Pulse_Delay_Seconds>
<Projectile_Fire_Recharge_Seconds>1</Projectile_Fire_Recharge_Seconds></SpaceUnit>
<Squadron Name="Gnat_Squadron"><Squadron_Units>Gnat, Gnat</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-30, 30</Squadron_Offsets></Squadron>
<SpaceUnit Name="Nose"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<Projectile_Types>Bolt</Projectile_Types><Fires_Forward>Yes</Fires_Forward></SpaceUnit>
<Squadron Name="Nose_Squadron"><Squadron_Units>Nose</Squadron_Units></Squadron>
<SpaceUnit Name="Squint"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<Projectile_Types>Bolt</Projectile_Types><Turret_Elevate_Extent_Degrees>1</Turret_Elevate_Extent_Degrees></SpaceUnit>
<Squadron Name="Squint_Squadron"><Squadron_Units>Squint</Squadron_Units></Squadron>
<SpaceUnit Name="Sparky"><Behavior>FIGHTER_LOCOMOTOR, POWERED</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<Energy_Capacity>12</Energy_Capacity><Projectile_Types>Spark</Projectile_Types>
<Projectile_Fire_Pulse_Count>3</Projectile_Fire_Pulse_Count><Projectile_Fire_Recharge_Seconds>1</Projectile_Fire_Recharge_Seconds></SpaceUnit>
<Squadron Name="Sparky_Squadron"><Squadron_Units>Sparky</Squadron_Units></Squadron>
<SpaceUnit Name="Hornet"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<HardPoints>HP_Gun</HardPoints></SpaceUnit>
<Squadron Name="Hornet_Squadron"><Squadron_Units>Hornet, Hornet</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-30, 30</Squadron_Offsets></Squadron>
<SpaceUnit Name="Wasp"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Min_Speed>2</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><OverrideAcceleration>0.2</OverrideAcceleration><Max_Lift>3</Max_Lift>
<Targeting_Max_Attack_Distance>400</Targeting_Max_Attack_Distance><Strafe_Distance>300</Strafe_Distance>
<HardPoints>HP_Flak</HardPoints></SpaceUnit>
<Squadron Name="Wasp_Squadron"><Squadron_Units>Wasp</Squadron_Units></Squadron>
<SpaceUnit Name="Moth"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed><Min_Speed>1</Min_Speed>
<Max_Rate_Of_Turn>4</Max_Rate_Of_Turn><CategoryMask>Fighter</CategoryMask></SpaceUnit>
<Squadron Name="Moth_Squadron"><Squadron_Units>Moth, Moth, Moth</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-30, 30</Squadron_Offsets><Squadron_Offsets>-30, -30</Squadron_Offsets></Squadron>
<SpaceUnit Name="Cruiser"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Capital</Space_Layer>
<CategoryMask>Capital</CategoryMask><Tactical_Health>100000</Tactical_Health>
<Custom_Hard_XExtent>100</Custom_Hard_XExtent><Custom_Hard_YExtent>40</Custom_Hard_YExtent>
<HardPoints>HP_Engine, HP_Shield</HardPoints></SpaceUnit>
<Projectile Name="Bolt"><Max_Speed>4</Max_Speed><Projectile_Damage>5</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Max_Flight_Distance>2000</Projectile_Max_Flight_Distance></Projectile>
<Projectile Name="Spark"><Max_Speed>4</Max_Speed><Projectile_Damage>5</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Max_Flight_Distance>2000</Projectile_Max_Flight_Distance>
<Projectile_Energy_Per_Shot>5</Projectile_Energy_Per_Shot></Projectile>
<SpaceUnit Name="Dropper"><Variant_Of_Existing_Type>Squint</Variant_Of_Existing_Type><Projectile_Types>Drop</Projectile_Types></SpaceUnit>
<Squadron Name="Dropper_Squadron"><Squadron_Units>Dropper</Squadron_Units></Squadron>
<Projectile Name="Drop"><Max_Speed>4</Max_Speed><Projectile_Damage>5</Projectile_Damage>
<Projectile_Category>BOMB</Projectile_Category><Projectile_Max_Flight_Distance>2000</Projectile_Max_Flight_Distance></Projectile>
<SpaceUnit Name="Stutter"><Variant_Of_Existing_Type>Gnat</Variant_Of_Existing_Type>
<Projectile_Fire_Pulse_Count>1.5</Projectile_Fire_Pulse_Count></SpaceUnit>
<Squadron Name="Stutter_Squadron"><Squadron_Units>Stutter</Squadron_Units></Squadron>
<SpaceUnit Name="Drone"><Variant_Of_Existing_Type>Hornet</Variant_Of_Existing_Type><HardPoints>HP_Stutter</HardPoints></SpaceUnit>
<Squadron Name="Drone_Squadron"><Squadron_Units>Drone</Squadron_Units></Squadron>
<SpaceUnit Name="Bee"><Variant_Of_Existing_Type>Hornet</Variant_Of_Existing_Type><HardPoints>HP_Hive, HP_Sting</HardPoints></SpaceUnit>
<Squadron Name="Bee_Squadron"><Squadron_Units>Bee, Bee</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-30, 30</Squadron_Offsets>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>Turbo</Type>
<Mod_Multiplier>Shield_Regen_Multiplier, 1</Mod_Multiplier></Unit_Ability></Unit_Abilities_Data></Squadron>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>20</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Range_Distance>60</Fire_Min_Range_Distance><Fire_Pulse_Count>2</Fire_Pulse_Count>
<Fire_Pulse_Delay_Seconds>0.2</Fire_Pulse_Delay_Seconds><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Max_Recharge_Seconds>2</Fire_Max_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Flak"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds><Fire_Category_Restrictions>Capital</Fire_Category_Restrictions></HardPoint>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type><Health>500</Health><Is_Targetable>Yes</Is_Targetable>
<Is_Destroyable>Yes</Is_Destroyable></HardPoint>
<HardPoint Name="HP_Shield"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Health>500</Health><Is_Targetable>Yes</Is_Targetable>
<Is_Destroyable>Yes</Is_Destroyable></HardPoint>
<HardPoint Name="HP_Stutter"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance><Fire_Pulse_Count>1.5</Fire_Pulse_Count>
<Fire_Pulse_Delay_Seconds>0.2</Fire_Pulse_Delay_Seconds><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Hive"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance><Fire_Pulse_Count>2</Fire_Pulse_Count>
<Fire_Pulse_Delay_Seconds>0.2</Fire_Pulse_Delay_Seconds><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Turbo_Mode_Weapon_Delay_Multiplier>0.5</Turbo_Mode_Weapon_Delay_Multiplier></HardPoint>
<HardPoint Name="HP_Sting"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds><Fire_When_In_Turbo_Mode>No</Fire_When_In_Turbo_Mode></HardPoint>
</HardPoints>"#;

pub(crate) fn database() -> Database {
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

/// A squadron of a type for player 1 at the origin heading east, set on an enemy of player 2 standing where given and
/// heading west, every unit seen by both teams: the world, the squadron's place and the enemy's number.
pub(crate) fn set_on(database: &Database, name: &str, enemy: &str, at: [f64; 2]) -> (World, usize, u32) {
    let mut world = world(database);
    let spawn = |world: &mut World, name: &str, player: i32, at: [f64; 3]| {
        world.spawn(database, &database.object_type(name).unwrap(), player, at).unwrap()
    };
    let squad = spawn(&mut world, name, 1, [0.0; 3]);
    let enemy = spawn(&mut world, enemy, 2, [at[0], at[1], std::f64::consts::PI]);
    for unit in &mut world.units {
        unit.seen_by = 3;
    }
    let squad = world.squad_place(squad).unwrap();
    world.set_squad_order(squad, attack(enemy), false);
    (world, squad, enemy)
}

/// Turns of the world, with what is done between the units' turns and the fighters' in each, by its count from 0:
/// the shots in flight after each.
pub(crate) fn turns(
    world: &mut World,
    database: &Database,
    count: usize,
    between: impl Fn(&mut World, usize),
) -> Vec<usize> {
    (0..count)
        .map(|turn| {
            turn_between(world, database, world.time + 0.1, |world| between(world, turn));
            world.projectiles.len()
        })
        .collect()
}

/// Each shot in flight: the unit that fired it, the one it is fired at and the hardpoint of that one aimed at, and
/// where it set off from.
pub(crate) type Fired = (Option<u32>, Option<u32>, Option<usize>, [f64; 3]);

pub(crate) fn fired(world: &World) -> Vec<Fired> {
    world.projectiles.iter().map(|shot| (shot.from, shot.target, shot.target_hardpoint, shot.start)).collect()
}

/// A fighter's own weapon's wait to recharge, its pulses left and its wait to the next.
pub(crate) fn weapon(world: &World, id: u32) -> [f64; 3] {
    let weapon = world.units[world.place_of(id).unwrap()].own_weapon().unwrap();
    [weapon.cooldown, weapon.pulses_left, weapon.pulse_timer]
}

/// What each fighter was set to fire at.
fn fire_at(world: &World, ids: [u32; 2]) -> [Option<u32>; 2] {
    ids.map(|id| world.units[world.place_of(id).unwrap()].wing.as_ref().unwrap().flight.fire_at)
}

pub(crate) fn quiet(_: &mut World, _: usize) {}

pub(crate) const GNATS_ON_THE_CRUISER: [Fired; 4] = [
    (Some(2), Some(4), Some(0), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
    (Some(2), Some(4), Some(0), [318.385_220_012_883_96, -1.192_836_986_705_828_4, 58.459_803_862_103_64]),
    (Some(3), Some(4), Some(0), [303.876_376_453_435_85, 28.766_261_654_189_716, 45.692_466_527_867_6]),
    (Some(3), Some(4), Some(0), [333.734_057_775_045_6, 28.855_750_153_036_32, 45.807_759_424_640_544]),
];

/// The gnats' second volleys at the cruiser, each at the hardpoint given.
fn second_volleys(hardpoint: usize) -> [Fired; 4] {
    [
        (Some(2), Some(4), Some(hardpoint), [511.251_147_996_140_7, -0.594_659_771_618_785_7, 35.578_610_060_824_92]),
        (Some(3), Some(4), Some(hardpoint), [491.343_050_398_542_2, 29.343_303_644_978_942, 7.940_943_233_774_682]),
        (Some(2), Some(4), Some(hardpoint), [540.731_834_235_568_4, -0.501_779_852_296_443_7, 30.021_586_381_461_41]),
        (Some(3), Some(4), Some(hardpoint), [521.182_769_618_726_8, 29.437_124_962_109_05, 5.128_097_428_946_501]),
    ]
}

#[test]
fn a_squadron_fires_its_volleys_from_ahead_of_each_fighter_at_the_hardpoint_it_aims_at_and_recharges() {
    let database = database();
    let (mut world, squad, cruiser) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    assert_eq!((world.squads[squad].id, world.squads[squad].fighters.clone(), cruiser), (1, vec![2, 3], 4));
    assert_eq!([weapon(&world, 2), weapon(&world, 3)], [[0.3, 0.0, 0.0], [0.233_333_333_333_333_34, 0.0, 0.0]]);
    let mut counts = [0; 40].to_vec();
    counts[19..].copy_from_slice(&[1, 1, 2, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 6, 7, 8, 8, 8]);
    assert_eq!(turns(&mut world, &database, 40, quiet), counts);
    assert_eq!((world.squads[squad].plan.aim_hp, world.squads[squad].target), (Some((4, 0)), Some(4)));
    assert_eq!(fired(&world), [GNATS_ON_THE_CRUISER, second_volleys(0)].concat());
    assert_eq!([weapon(&world, 2), weapon(&world, 3)], [[1.033_333_333_333_333, 0.0, 0.0], [0.8, 0.0, 0.0]]);
    // What each fires at is forgotten once it has fired.
    assert_eq!(fire_at(&world, [2, 3]), [None; 2]);
}

#[test]
fn a_hardpoint_aimed_at_that_falls_before_the_fighters_fire_is_passed_over_for_another() {
    let database = database();
    let (mut world, _, cruiser) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    turns(&mut world, &database, 25, quiet);
    assert_eq!(fired(&world), GNATS_ON_THE_CRUISER);
    let fall = |world: &mut World, turn| {
        if turn == 9 {
            let place = world.place_of(cruiser).unwrap();
            (world.units[place].hardpoints[0].alive, world.units[place].hardpoints[0].health) = (false, 0.0);
        }
    };
    assert_eq!(turns(&mut world, &database, 15, fall), [4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 6, 7, 8, 8, 8]);
    assert_eq!(fired(&world)[4..], second_volleys(1));
}

#[test]
fn a_cloaked_fighter_holds_its_fire_and_its_recharge_and_forgets_what_it_was_set_on() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    turns(&mut world, &database, 25, quiet);
    let waits = [[0.966_666_666_666_666_5, 0.0, 0.0], [1.033_333_333_333_333_4, 0.0, 0.0]];
    assert_eq!([weapon(&world, 2), weapon(&world, 3)], waits);
    let cloak = |world: &mut World, _| {
        for id in [2, 3] {
            let place = world.place_of(id).unwrap();
            world.units[place].cloaked = true;
        }
    };
    assert_eq!(turns(&mut world, &database, 5, cloak), [4; 5]);
    assert_eq!([weapon(&world, 2), weapon(&world, 3)], waits);
    assert_eq!(fire_at(&world, [2, 3]), [None; 2]);
}

#[test]
fn a_volley_at_a_ship_killed_before_its_next_pulse_ends_there() {
    let database = database();
    let (mut world, _, cruiser) = set_on(&database, "Gnat_Squadron", "Cruiser", [700.0, 0.0]);
    let kill = |world: &mut World, turn| {
        if turn == 20 {
            world.kill(&database, cruiser, None);
        }
    };
    let mut counts = [0; 22].to_vec();
    counts[19..].fill(1);
    assert_eq!(turns(&mut world, &database, 22, kill), counts);
    let waits = [[-1.700_000_000_000_000_4, 0.0, 0.0], [-1.966_666_666_666_667_5, 0.0, 0.0]];
    assert_eq!([weapon(&world, 2), weapon(&world, 3)], waits);
    assert_eq!(fire_at(&world, [2, 3]), [None; 2]);
}

#[test]
fn fighters_set_on_a_squadron_fire_at_its_live_fighter_nearest_each() {
    let database = database();
    let (mut world, _, moths) = set_on(&database, "Gnat_Squadron", "Moth_Squadron", [600.0, 0.0]);
    let place = world.squad_place(moths).unwrap();
    assert_eq!((moths, world.squads[place].fighters.clone()), (4, vec![5, 6, 7]));
    let kill = |world: &mut World, turn| {
        if turn == 25 {
            world.kill(&database, 5, None);
        }
    };
    let mut counts = [0; 40].to_vec();
    counts[11..29].copy_from_slice(&[1, 2, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 6, 6]);
    counts[29..].fill(8);
    assert_eq!(turns(&mut world, &database, 40, kill), counts);
    let shots = [
        (Some(2), Some(5), None, [168.500_408_449_943_88, -1.800_159_066_212_688, 53.343_920_032_396_74]),
        (Some(3), Some(5), None, [154.980_355_801_090_35, 28.203_738_456_943_938, 42.774_068_778_149_79]),
        (Some(2), Some(5), None, [198.430_223_550_188_46, -1.740_306_767_475_061_2, 55.461_594_167_711_77]),
        (Some(3), Some(5), None, [184.773_892_685_414_13, 28.251_525_901_219_69, 43.984_466_544_650_715]),
        (Some(2), Some(6), None, [407.653_686_601_703_4, -3.619_858_504_706_613, 54.529_685_052_166_62]),
        (Some(3), Some(7), None, [378.183_208_295_761_8, 29.452_717_256_341_72, 45.900_317_302_048_56]),
        (Some(2), Some(6), None, [437.179_249_736_357_63, -8.864_858_114_038_089, 53.650_080_775_892_52]),
        (Some(3), Some(7), None, [408.630_993_056_335, 25.176_911_911_973_185, 45.935_949_481_695_49]),
    ];
    assert_eq!(fired(&world), shots);
}

/// The one shot a lone fighter of a squadron set on the cruiser has fired in 40 turns, the turn it fired, and that
/// shot's speed on each axis; and the fighter's weapon's waits after.
fn lone_shot(database: &Database, name: &str) -> (usize, Fired, [f64; 3], [f64; 3]) {
    let (mut world, _, _) = set_on(database, name, "Cruiser", [700.0, 0.0]);
    let counts = turns(&mut world, database, 40, quiet);
    let first = counts.iter().position(|&count| count > 0).unwrap();
    assert_eq!(counts[first..].iter().all(|&count| count == 1), true, "{name}");
    let shot = &world.projectiles[0];
    let row = &world.shots[shot.row];
    (first, fired(&world)[0], [row.vx, row.vy, row.vz], weapon(&world, 2))
}

#[test]
fn a_fighter_firing_ahead_fires_along_its_heading_and_one_whose_turret_cannot_bear_down_waits_until_it_can() {
    let database = database();
    let ahead = (
        19,
        (Some(2), Some(3), Some(0), [288.386_994_993_840_06, -1.283_881_496_684_084_8, 58.135_686_091_395_49]),
        [119.999_447_331_567_99, 0.364_197_910_810_670_9, 0.0],
        [0.066_666_666_666_666_15, 0.0, 0.0],
    );
    assert_eq!(lone_shot(&database, "Nose_Squadron"), ahead);
    let bearing = (
        28,
        (Some(2), Some(3), Some(0), [422.809_089_277_857_7, -0.873_299_529_585_811_8, 52.249_681_098_915_44]),
        [117.922_744_957_710_66, 0.371_519_677_289_368_24, -22.228_094_717_454_024],
        [0.966_666_666_666_666, 0.0, 0.0],
    );
    assert_eq!(lone_shot(&database, "Squint_Squadron"), bearing);
}

#[test]
fn a_fighter_pays_for_each_pulse_and_waits_on_the_energy_it_lacks() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Sparky_Squadron", "Cruiser", [700.0, 0.0]);
    let mut counts = [0; 40].to_vec();
    counts[19] = 1;
    counts[20..].fill(2);
    assert_eq!(turns(&mut world, &database, 40, quiet), counts);
    let energy = world.units[world.place_of(2).unwrap()].energy.unwrap().value;
    assert_eq!((energy, weapon(&world, 2)), (2.0, [-1.700_000_000_000_000_4, 1.0, -1.800_000_000_000_000_5]));
}

/// A fighter's hardpoint's wait to recharge, its pulses left, its wait to the next and its target.
fn hardpoint(world: &World, id: u32) -> ([f64; 3], Option<u32>) {
    let hardpoint = &world.units[world.place_of(id).unwrap()].hardpoints[0];
    ([hardpoint.cooldown, hardpoint.pulses_left, hardpoint.pulse_timer], hardpoint.target)
}

#[test]
fn fighters_hardpoints_take_their_target_within_reach_and_arc_and_fire_their_volleys_the_turn_after() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Hornet_Squadron", "Cruiser", [700.0, 0.0]);
    let first = [([0.618_278_550_449_758_8, 0.0, 0.0], None), ([0.466_145_976_446_568_97, 0.0, 0.0], None)];
    assert_eq!([hardpoint(&world, 2), hardpoint(&world, 3)], first);
    let mut counts = [0; 40].to_vec();
    counts[20..].copy_from_slice(&[1, 1, 2, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5]);
    assert_eq!(turns(&mut world, &database, 40, quiet), counts);
    let shots = [
        (Some(2), Some(4), Some(0), [295.386_745_352_249_36, -1.262_637_278_369_603_6, 58.204_282_427_717_416]),
        (Some(2), Some(4), Some(0), [325.385_102_891_845_6, -1.171_592_366_191_925_9, 58.502_674_533_597_54]),
        (Some(3), Some(4), Some(0), [310.801_212_742_086_25, 28.787_042_838_321_742, 45.716_610_535_506_945]),
        (Some(3), Some(4), Some(0), [340.674_846_972_545_2, 28.876_668_413_581_7, 45.822_884_981_881_25]),
        (Some(3), Some(4), Some(0), [528.173_635_071_701_1, 29.459_123_396_444_994, 4.734_835_686_774_417]),
    ];
    assert_eq!(fired(&world), shots);
    let after = [([0.037_812_489_038_332_814, 0.0, 0.2], Some(4)), ([-0.051_905_282_353_982_285, 1.0, 0.1], Some(4))];
    assert_eq!([hardpoint(&world, 2), hardpoint(&world, 3)], after);
}

#[test]
fn a_fighters_hardpoint_fires_at_none_of_the_classes_it_is_kept_from() {
    let database = database();
    let (mut world, _, _) = set_on(&database, "Wasp_Squadron", "Cruiser", [600.0, 0.0]);
    assert_eq!(turns(&mut world, &database, 40, quiet), [0; 40]);
    let (mut world, _, _) = set_on(&database, "Wasp_Squadron", "Moth_Squadron", [600.0, 0.0]);
    let mut counts = [0; 40].to_vec();
    counts[11..].fill(1);
    counts[23..].fill(2);
    counts[35..].fill(3);
    assert_eq!(turns(&mut world, &database, 40, quiet), counts);
    let shots = [
        (Some(2), Some(4), None, [160.553_681_902_396_08, -1.816_050_572_716_053_4, 52.422_353_627_561_925]),
        (Some(2), Some(4), None, [340.301_532_316_929_3, -0.196_249_235_868_512_76, 60.585_434_856_592_8]),
        (Some(2), Some(5), None, [483.662_378_325_440_7, -56.238_425_507_945_585, 75.839_348_790_401_16]),
    ];
    assert_eq!(fired(&world), shots);
}
