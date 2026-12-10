//! Shots in flight on a database built here: what bolts strike and pass, where they strike and blast, bombs falling,
//! missiles homing, jammed, aimed off and turned away by deflectors, shots at points going off and shots leaving
//! survivors. Every value expected is the reference's own: its `World`'s `updateWeapons`, `launchPoint` and
//! `updateProjectiles` run on the same units, the clock on a tenth of a second each turn.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_4;

use xml::Database;

use crate::moving::unit;
use space::{Hit, PlayerEntry, Setup, TeamSetup, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Gun"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Gun</HardPoints></SpaceUnit>
<SpaceUnit Name="Bomber"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Bomb</HardPoints></SpaceUnit>
<SpaceUnit Name="Launcher"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Missile</HardPoints></SpaceUnit>
<SpaceUnit Name="Scatterer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Shrapnel</HardPoints></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living></SpaceUnit>
<SpaceUnit Name="Ghost"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Warded"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
<Passive_Missile_Shield_Radius>250</Passive_Missile_Shield_Radius></SpaceUnit>
<SpaceUnit Name="Wreck"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Phoenix"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
<Tactical_Respawn_Time_In_Secs>30</Tactical_Respawn_Time_In_Secs></SpaceUnit>
<SpaceUnit Name="Husk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living></SpaceUnit>
<SpaceUnit Name="Sheller"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Shell</HardPoints></SpaceUnit>
<SpaceUnit Name="Jammer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>MISSILE_SHIELD</Type><Effective_Radius>50</Effective_Radius></Unit_Ability>
<Unit_Ability><Type>SENSOR_JAMMING</Type><Effective_Radius>250</Effective_Radius></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Shielder"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
<Passive_Missile_Shield_Radius>250</Passive_Missile_Shield_Radius><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>MISSILE_SHIELD</Type></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Unshielded"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>MISSILE_SHIELD</Type><Effective_Radius>250</Effective_Radius></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Darter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Dart</HardPoints></SpaceUnit>
<SpaceUnit Name="Clusterer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Cluster</HardPoints></SpaceUnit>
<SpaceUnit Name="Scattering"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Missile</HardPoints>
<Targeting_Fire_Inaccuracy_Fixed_Radius>30</Targeting_Fire_Inaccuracy_Fixed_Radius></SpaceUnit>
<SpaceUnit Name="Popper_Gun"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Popper</HardPoints></SpaceUnit>
<SpaceUnit Name="Laser_Popper_Gun"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Laser_Popper</HardPoints>
</SpaceUnit>
<SpaceUnit Name="Popper_Bomber"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Popper_Bomb</HardPoints>
</SpaceUnit>
<SpaceUnit Name="Slug_Gun"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Slug</HardPoints></SpaceUnit>
<SpaceUnit Name="Dudder"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Dud</HardPoints></SpaceUnit>
<Projectile Name="Bolt"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category></Projectile>
<Projectile Name="Bomb"><Max_Speed>5</Max_Speed><Projectile_Category>BOMB</Projectile_Category>
<Projectile_Damage>30</Projectile_Damage><Projectile_Blast_Area_Damage>40</Projectile_Blast_Area_Damage>
<Projectile_Blast_Area_Range>200</Projectile_Blast_Area_Range>
<Projectile_Bomb_Fall_Accel_Rate>0.01</Projectile_Bomb_Fall_Accel_Rate></Projectile>
<Projectile Name="Missile"><Max_Speed>10</Max_Speed><Projectile_Category>MISSILE</Projectile_Category>
<Projectile_Damage>15</Projectile_Damage><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn>
<Projectile_Max_Scan_Range>500</Projectile_Max_Scan_Range></Projectile>
<Projectile Name="Shrapnel"><Max_Speed>20</Max_Speed><Projectile_Damage>5</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Max_Flight_Distance>300</Projectile_Max_Flight_Distance>
<Destruction_Survivors>Wreck, 1</Destruction_Survivors></Projectile>
<Projectile Name="Shell"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Blast_Area_Damage>40</Projectile_Blast_Area_Damage>
<Projectile_Blast_Area_Range>100</Projectile_Blast_Area_Range></Projectile>
<Projectile Name="Dart"><Max_Speed>10</Max_Speed><Projectile_Category>MISSILE</Projectile_Category>
<Projectile_Damage>15</Projectile_Damage><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn></Projectile>
<Projectile Name="Cluster"><Max_Speed>5</Max_Speed><Projectile_Category>CLUSTER_BOMB</Projectile_Category>
<Projectile_Damage>30</Projectile_Damage><Projectile_Bomb_Fall_Accel_Rate>0.01</Projectile_Bomb_Fall_Accel_Rate></Projectile>
<Projectile Name="Popper"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Explode_When_Reached_Target_Radius>Yes</Explode_When_Reached_Target_Radius></Projectile>
<Projectile Name="Laser_Popper"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category>
<Explode_When_Reached_Target_Radius>Yes</Explode_When_Reached_Target_Radius></Projectile>
<Projectile Name="Popper_Bomb"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>BOMB</Projectile_Category>
<Explode_When_Reached_Target_Radius>Yes</Explode_When_Reached_Target_Radius></Projectile>
<Projectile Name="Slug"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage></Projectile>
<Projectile Name="Dud"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Blast_Area_Range>200</Projectile_Blast_Area_Range>
<Max_Secs_For_AE_Delayed_Damage>1</Max_Secs_For_AE_Delayed_Damage></Projectile>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Gun"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Bomb"><Type>HARD_POINT_WEAPON_TORPEDO</Type><Fire_Projectile_Type>Bomb</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Missile"><Type>HARD_POINT_WEAPON_MISSILE</Type><Fire_Projectile_Type>Missile</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Shrapnel"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Shrapnel</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Shell"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Shell</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Dart"><Type>HARD_POINT_WEAPON_MISSILE</Type><Fire_Projectile_Type>Dart</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>800</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Cluster"><Type>HARD_POINT_WEAPON_TORPEDO</Type><Fire_Projectile_Type>Cluster</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Popper"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Popper</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Laser_Popper"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Laser_Popper</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Popper_Bomb"><Type>HARD_POINT_WEAPON_TORPEDO</Type><Fire_Projectile_Type>Popper_Bomb</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Slug"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Slug</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Dud"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Dud</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>400</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
</HardPoints>"#;

pub(super) fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants></GameConstants>".to_owned()),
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
pub(super) fn world(database: &Database) -> World {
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

/// A turn of a tenth of a second: the clock on, the shooter's hardpoints firing where one is given, then the shots
/// in flight.
pub(super) fn turn(world: &mut World, database: &Database, shooter: Option<usize>) {
    world.time += 0.1;
    if let Some(shooter) = shooter {
        world.update_weapons(database, shooter, 0.1);
    }
    world.update_projectiles(database, 0.1);
}

/// The health of units, by their places.
pub(super) fn health(world: &World, places: &[usize]) -> Vec<f64> {
    places.iter().map(|&place| world.units[place].health).collect()
}

/// Where the first shot in flight is, how far it has flown and how long.
pub(super) fn first(world: &World) -> [f64; 5] {
    let row = &world.shots[world.projectiles[0].row];
    [row.x, row.y, row.z, row.flown, row.age]
}

/// Turns until the shots in flight number otherwise than they did: how many turns and how many there are then.
pub(super) fn until_changed(
    world: &mut World,
    database: &Database,
    shooter: Option<usize>,
    most: usize,
) -> (usize, usize) {
    let before = world.projectiles.len();
    for count in 1..=most {
        turn(world, database, shooter);
        if world.projectiles.len() != before {
            return (count, world.projectiles.len());
        }
    }
    (most, before)
}

#[test]
fn a_bolt_passes_what_it_cannot_strike_and_its_allies_and_strikes_its_enemy() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [150.0, 0.0, 0.0]);
    let ally = unit(&mut world, &database, "Hulk", 3, [200.0, 0.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    world.units[gun].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    // Launched and flown its first step in the same turn.
    assert_eq!(first(&world), [60.0, 0.0, 0.0, 60.0, 0.1]);
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (4, 0));
    assert_eq!(health(&world, &[ghost, ally, hulk]), [100.0, 100.0, 90.0]);
}

#[test]
fn a_bolt_that_strikes_nothing_ends_at_its_reach() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 0.0, 0.0]);
    world.units[gun].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    let row = &world.shots[world.projectiles[0].row];
    assert_eq!([row.reach, row.life, row.speed], [420.0, 0.0, 600.0]);
    assert_eq!(until_changed(&mut world, &database, None, 30), (6, 0));
    assert_eq!(health(&world, &[ghost]), [100.0]);
}

#[test]
fn a_bomb_falls_strikes_and_blasts_the_enemies_about_it_but_the_one_struck_its_allies_and_the_neutral() {
    let database = database();
    let mut world = world(&database);
    let bomber = unit(&mut world, &database, "Bomber", 1, [0.0; 3]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let near = unit(&mut world, &database, "Hulk", 2, [380.0, 60.0, 0.0]);
    let far = unit(&mut world, &database, "Hulk", 2, [600.0, 0.0, 0.0]);
    let ally = unit(&mut world, &database, "Hulk", 3, [330.0, -40.0, 0.0]);
    let neutral = unit(&mut world, &database, "Hulk", -1, [320.0, 80.0, 0.0]);
    world.units[bomber].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(bomber), 60), (43, 1));
    turn(&mut world, &database, Some(bomber));
    turn(&mut world, &database, Some(bomber));
    assert_eq!(first(&world), [45.0, 0.0, -0.54, 45.0, 0.300_000_000_000_000_04]);
    assert_eq!(until_changed(&mut world, &database, Some(bomber), 60), (17, 0));
    // The one struck takes the bomb's own damage, the enemy near its blast's.
    assert_eq!(health(&world, &[hulk, near, far, ally, neutral]), [70.0, 60.0, 100.0, 100.0, 100.0]);
}

#[test]
fn a_missile_turns_onto_a_target_to_its_side_and_a_missile_shield_turns_it_away() {
    let database = database();
    let expected = [
        ("Hulk", [-3.451_282_654_763_549_5e-15, 270.0, 0.0, 270.0, 0.899_999_999_999_999_9], 4, 85.0),
        ("Warded", [27.583_258_774_641_756, 264.892_541_432_359_8, 0.0, 270.0, 0.899_999_999_999_999_9], 12, 100.0),
    ];
    for (name, homing, ended, left) in expected {
        let mut world = world(&database);
        let launcher = unit(&mut world, &database, "Launcher", 1, [0.0; 3]);
        let target = unit(&mut world, &database, name, 2, [0.0, 400.0, 0.0]);
        world.units[launcher].enemies = vec![world.units[target].id];
        assert_eq!(until_changed(&mut world, &database, Some(launcher), 60), (43, 1), "{name}");
        for _ in 0..8 {
            turn(&mut world, &database, None);
        }
        assert_eq!(first(&world), homing, "{name}");
        assert_eq!(until_changed(&mut world, &database, None, 60), (ended, 0), "{name}");
        assert_eq!(health(&world, &[target]), [left], "{name}");
    }
}

#[test]
fn a_missile_whose_target_dies_seeks_another_within_its_scan() {
    let database = database();
    let mut world = world(&database);
    let launcher = unit(&mut world, &database, "Launcher", 1, [0.0; 3]);
    let doomed = unit(&mut world, &database, "Hulk", 2, [0.0, 600.0, 0.0]);
    let other = unit(&mut world, &database, "Hulk", 2, [300.0, 200.0, 0.0]);
    world.units[launcher].enemies = vec![world.units[doomed].id];
    assert_eq!(until_changed(&mut world, &database, Some(launcher), 60), (43, 1));
    world.damage(&database, world.units[doomed].id, 1000.0, &Hit::default());
    assert!(world.units[doomed].dead);
    turn(&mut world, &database, None);
    assert_eq!(world.projectiles[0].target, Some(world.units[other].id));
    assert_eq!(until_changed(&mut world, &database, None, 60), (12, 0));
    assert_eq!(health(&world, &[other]), [85.0]);
}

#[test]
fn a_shot_at_a_point_waits_flies_there_striking_nothing_and_goes_off() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let between = unit(&mut world, &database, "Hulk", 2, [100.0, 0.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [620.0, 0.0, 0.0]);
    let ally = unit(&mut world, &database, "Hulk", 3, [620.0, 100.0, 0.0]);
    let bomb = database.object_type("Bomb").unwrap();
    world.launch_point(&bomb, gun, [0.0, 0.0, 10.0], [600.0, 0.0, 0.0], 0.25);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    let expected = [149.979_171_005_939_97, 0.0, -2.499_652_850_098_999_4, 650.083_327_547_1, 30.0];
    assert_eq!([row.vx, row.vy, row.vz, row.reach, shot.damage], expected);
    for _ in 0..3 {
        turn(&mut world, &database, None);
    }
    // The turn its wait runs out it is still where it was fired from.
    assert_eq!((first(&world), world.projectiles[0].wait), ([0.0, 0.0, 10.0, 0.0, 0.0], -0.050_000_000_000_000_02));
    assert_eq!(until_changed(&mut world, &database, None, 60), (40, 0));
    assert_eq!(health(&world, &[between, hulk, ally]), [100.0, 60.0, 100.0]);
}

#[test]
fn a_shot_that_runs_out_leaves_its_survivors_its_owners_facing_the_way_it_flew() {
    let database = database();
    let mut world = world(&database);
    let scatterer = unit(&mut world, &database, "Scatterer", 1, [0.0, 0.0, 1.0]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 300.0, 0.0]);
    world.units[scatterer].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(scatterer), 60), (43, 1));
    let before = world.units.len();
    assert_eq!(until_changed(&mut world, &database, None, 60), (10, 0));
    let made: Vec<(String, i32, [f64; 3])> = world.units[before..]
        .iter()
        .map(|unit| {
            (database.types.at(unit.kind).unwrap().name().to_owned(), unit.player, [unit.x, unit.y, unit.heading])
        })
        .collect();
    let at = [466.690_475_583_121_4, 466.690_475_583_121_4, FRAC_PI_4];
    assert_eq!(made, [("Wreck".to_owned(), 1, at)]);
}

#[test]
fn a_bolt_passes_the_dead_the_untargetable_and_neutrals_that_would_not_come_back_and_strikes_one_that_would() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let places = [("Hulk", 2, 80.0), ("Hulk", 2, 140.0), ("Hulk", -1, 200.0), ("Phoenix", -1, 260.0)];
    let [dead, hidden, plain, stray] =
        places.map(|(name, player, x)| unit(&mut world, &database, name, player, [x, 0.0, 0.0]));
    let placed = unit(&mut world, &database, "Phoenix", -1, [320.0, 0.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [380.0, 0.0, 0.0]);
    world.units[dead].dead = true;
    world.units[hidden].targetable_unit = false;
    // Placed by the map, the one of a type that does not come back and the one that does.
    world.units[plain].map_index = Some(0);
    world.units[placed].map_index = Some(1);
    world.units[gun].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (4, 0));
    assert_eq!(health(&world, &[dead, hidden, plain, stray, placed, hulk]), [100.0, 100.0, 100.0, 100.0, 90.0, 100.0]);
}

#[test]
fn with_more_than_seven_teams_a_bolt_looks_through_every_unit_and_passes_its_allies() {
    let database = database();
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let faction = |team: usize| if team.is_multiple_of(2) { "Empire" } else { "Rebel" };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        teams: (0..8).map(|team| TeamSetup { faction: faction(team).to_owned(), ..TeamSetup::default() }).collect(),
        players: [(1, 0), (2, 1), (3, 0), (4, 2), (5, 3), (6, 4), (7, 5), (8, 6), (9, 7)]
            .map(|(id, team)| player(id, team))
            .to_vec(),
        ..Setup::default()
    };
    let mut world = World::set_up(&database, &setup).unwrap();
    world.fog = false;
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let ally = unit(&mut world, &database, "Hulk", 3, [150.0, 0.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    for (count, player) in (4..=9).enumerate() {
        unit(&mut world, &database, "Hulk", player, [-1000.0 - 100.0 * count as f64, 2000.0, 0.0]);
    }
    world.units[gun].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (4, 0));
    assert_eq!(health(&world, &[ally, hulk]), [100.0, 90.0]);
}

#[test]
fn a_bolt_fired_from_within_an_enemy_strikes_it_at_once() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [10.0, 0.0, 0.0]);
    world.units[gun].enemies = vec![world.units[hulk].id];
    let mut turns = 0;
    while world.units[hulk].health == 100.0 && turns < 30 {
        turn(&mut world, &database, Some(gun));
        turns += 1;
    }
    assert_eq!((turns, world.projectiles.len(), world.units[hulk].health), (9, 0, 90.0));
}

#[test]
fn a_bolt_passes_a_unit_another_killed_on_the_same_step() {
    let database = database();
    let mut world = world(&database);
    let guns = [0, 1].map(|_| unit(&mut world, &database, "Gun", 1, [0.0; 3]));
    let husk = unit(&mut world, &database, "Husk", 2, [200.0, 0.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    for gun in guns {
        world.units[gun].enemies = vec![world.units[husk].id];
        world.units[gun].hardpoints[0].cooldown = 0.0;
    }
    let mut seen = Vec::new();
    for _ in 0..5 {
        world.time += 0.1;
        for gun in guns {
            world.update_weapons(&database, gun, 0.1);
        }
        world.update_projectiles(&database, 0.1);
        seen.push((world.projectiles.len(), world.units[husk].health, world.units[hulk].health));
    }
    // Both strike the husk on the third step, and the second, finding it dead, flies on to the hulk.
    assert_eq!(seen, [(2, 10.0, 100.0), (2, 10.0, 100.0), (1, 0.0, 100.0), (1, 0.0, 100.0), (0, 0.0, 90.0)]);
}

#[test]
fn a_shell_blasts_about_the_point_it_struck_with_its_shooters_bonus() {
    let database = database();
    let mut world = world(&database);
    let sheller = unit(&mut world, &database, "Sheller", 1, [0.0; 3]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    // Within its reach of where it strikes, at 280, and not of where its step ends, at 300; and the other way.
    let behind = unit(&mut world, &database, "Hulk", 2, [215.0, 90.0, 0.0]);
    let ahead = unit(&mut world, &database, "Hulk", 2, [365.0, 90.0, 0.0]);
    world.units[sheller].bonus.damage = 2.0;
    world.units[sheller].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(sheller), 60), (43, 1));
    assert_eq!(until_changed(&mut world, &database, None, 30), (4, 0));
    assert_eq!(health(&world, &[hulk, behind, ahead]), [80.0, 20.0, 100.0]);
}

#[test]
fn a_shot_whose_blast_does_no_damage_does_not_blast() {
    let database = database();
    let mut world = world(&database);
    let dudder = unit(&mut world, &database, "Dudder", 1, [0.0; 3]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let near = unit(&mut world, &database, "Hulk", 2, [300.0, 100.0, 0.0]);
    world.units[dudder].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(dudder), 60), (43, 1));
    assert_eq!(until_changed(&mut world, &database, Some(dudder), 30), (4, 0));
    // None of the hits its blast would have made late wait.
    assert_eq!((world.timers.len(), health(&world, &[hulk, near])), (0, vec![90.0, 100.0]));
}

#[test]
fn a_missile_whose_target_dies_with_none_to_seek_flies_straight_on_but_a_deflector_turns_it_away() {
    let database = database();
    let straight = [2.755_455_298_081_545_3e-14, 450.0, 0.0, 450.0, 1.500_000_000_000_000_2];
    let turned = [-90.700_529_610_260_77, 418.009_812_267_978_8, 0.0, 450.0, 1.500_000_000_000_000_2];
    for (warded, expected) in [(false, straight), (true, turned)] {
        let mut world = world(&database);
        let darter = unit(&mut world, &database, "Darter", 1, [0.0; 3]);
        let target = unit(&mut world, &database, "Hulk", 2, [0.0, 700.0, 0.0]);
        if warded {
            unit(&mut world, &database, "Warded", 2, [60.0, 500.0, 0.0]);
        }
        world.units[darter].enemies = vec![world.units[target].id];
        assert_eq!(until_changed(&mut world, &database, Some(darter), 60), (43, 1));
        world.damage(&database, world.units[target].id, 1000.0, &Hit::default());
        for _ in 0..14 {
            turn(&mut world, &database, None);
        }
        assert_eq!((first(&world), world.projectiles.len()), (expected, 1));
    }
}

#[test]
fn a_plain_bolt_of_no_reach_and_no_life_flies_on() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let ghost = unit(&mut world, &database, "Ghost", 2, [300.0, 0.0, 0.0]);
    world.units[gun].enemies = vec![world.units[ghost].id];
    assert_eq!(until_changed(&mut world, &database, Some(gun), 30), (9, 1));
    let row = world.projectiles[0].row;
    (world.shots[row].reach, world.shots[row].life) = (0.0, 0.0);
    assert_eq!(until_changed(&mut world, &database, None, 30), (30, 1));
}

#[test]
fn a_shot_at_a_point_ends_where_its_reach_runs_out_first() {
    let database = database();
    let mut world = world(&database);
    let gun = unit(&mut world, &database, "Gun", 1, [0.0; 3]);
    let bomb = database.object_type("Bomb").unwrap();
    world.launch_point(&bomb, gun, [0.0, 0.0, 10.0], [600.0, 0.0, 0.0], 0.0);
    let row = world.projectiles[0].row;
    world.shots[row].reach = 30.0;
    assert_eq!(until_changed(&mut world, &database, None, 60), (2, 0));
}

#[test]
fn a_cluster_bomb_falls_as_a_bomb_does() {
    let database = database();
    let mut world = world(&database);
    let clusterer = unit(&mut world, &database, "Clusterer", 1, [0.0; 3]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    world.units[clusterer].enemies = vec![world.units[hulk].id];
    assert_eq!(until_changed(&mut world, &database, Some(clusterer), 60), (43, 1));
    turn(&mut world, &database, Some(clusterer));
    turn(&mut world, &database, Some(clusterer));
    assert_eq!(first(&world), [45.0, 0.0, -0.54, 45.0, 0.300_000_000_000_000_04]);
}

#[test]
fn a_jammer_on_turns_missiles_away_by_its_radius_over_its_missile_shields_as_does_a_shield_by_the_passive_one() {
    let database = database();
    let deflected = ([27.583_258_774_641_756, 264.892_541_432_359_8, 0.0, 270.0, 0.899_999_999_999_999_9], 12, 100.0);
    let struck = ([-3.451_282_654_763_549_5e-15, 270.0, 0.0, 270.0, 0.899_999_999_999_999_9], 4, 85.0);
    // The missile shield of the one switched off would turn it away were it on.
    for (name, on, expected) in [("Jammer", 2, deflected), ("Shielder", 1, deflected), ("Unshielded", 0, struck)] {
        let mut world = world(&database);
        let launcher = unit(&mut world, &database, "Launcher", 1, [0.0; 3]);
        let target = unit(&mut world, &database, name, 2, [0.0, 400.0, 0.0]);
        for ability in &mut world.units[target].abilities[..on] {
            ability.active = true;
        }
        world.units[launcher].enemies = vec![world.units[target].id];
        assert_eq!(until_changed(&mut world, &database, Some(launcher), 60), (43, 1));
        for _ in 0..8 {
            turn(&mut world, &database, None);
        }
        let homing = first(&world);
        let (ended, _) = until_changed(&mut world, &database, None, 60);
        assert_eq!((homing, ended, world.units[target].health), expected, "{name}");
    }
}

#[test]
fn a_missile_does_not_home_on_a_jammed_target() {
    let database = database();
    let mut world = world(&database);
    let launcher = unit(&mut world, &database, "Launcher", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Hulk", 2, [0.0, 400.0, 0.0]);
    world.units[target].jammed_at = 1e9;
    world.units[launcher].enemies = vec![world.units[target].id];
    assert_eq!(until_changed(&mut world, &database, Some(launcher), 60), (43, 1));
    // Moved aside once the missile is away, it would be turned onto were it not jammed.
    world.units[target].x = 200.0;
    for _ in 0..8 {
        turn(&mut world, &database, None);
    }
    assert_eq!(first(&world), [1.653_273_178_848_927e-14, 270.0, 0.0, 270.0, 0.899_999_999_999_999_9]);
    assert_eq!((until_changed(&mut world, &database, None, 60), world.units[target].health), ((12, 0), 100.0));
}

#[test]
fn a_missile_aimed_off_its_target_homes_on_that_point_as_the_target_turns() {
    let database = database();
    let mut world = world(&database);
    let launcher = unit(&mut world, &database, "Scattering", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Hulk", 2, [0.0, 400.0, 0.0]);
    world.units[target].heading = 1.0;
    world.units[launcher].enemies = vec![world.units[target].id];
    assert_eq!(until_changed(&mut world, &database, Some(launcher), 60), (43, 1));
    assert_eq!(world.projectiles[0].offset, [-38.978_657_574_216_804, 1.421_737_338_369_968_7, 44.488_049_866_631_63]);
    for _ in 0..8 {
        turn(&mut world, &database, None);
    }
    let expected =
        [-16.183_749_075_401_366, 267.566_095_995_679_5, 32.349_196_891_039_91, 270.0, 0.899_999_999_999_999_9];
    assert_eq!(first(&world), expected);
    assert_eq!((until_changed(&mut world, &database, None, 60), world.units[target].health), ((12, 0), 100.0));
}

#[test]
fn a_missile_passes_a_deflector_high_above_and_is_turned_away_from_the_first_of_two_it_is_within() {
    let database = database();
    let struck = ([-3.451_282_654_763_549_5e-15, 270.0, 0.0, 270.0, 0.899_999_999_999_999_9], (4, 0), 85.0);
    let turned =
        ([175.593_071_042_620_58, 175.593_071_042_620_58, 0.0, 270.0, 0.899_999_999_999_999_9], (12, 0), 100.0);
    let cases: [(&[[f64; 3]], _); 2] =
        [(&[[0.0, 200.0, 600.0]], struck), (&[[-100.0, 200.0, 0.0], [100.0, 200.0, 0.0]], turned)];
    for (wards, expected) in cases {
        let mut world = world(&database);
        let launcher = unit(&mut world, &database, "Launcher", 1, [0.0; 3]);
        let target = unit(&mut world, &database, "Hulk", 2, [0.0, 400.0, 0.0]);
        for &[x, y, z] in wards {
            let ward = unit(&mut world, &database, "Warded", 2, [x, y, 0.0]);
            world.units[ward].z = z;
        }
        world.units[launcher].enemies = vec![world.units[target].id];
        assert_eq!(until_changed(&mut world, &database, Some(launcher), 60), (43, 1));
        for _ in 0..8 {
            turn(&mut world, &database, None);
        }
        let homing = first(&world);
        let ended = until_changed(&mut world, &database, None, 60);
        assert_eq!((homing, ended, world.units[target].health), expected);
    }
}
