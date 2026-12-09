//! Shots in flight on a database built here: bolts striking or running out, bombs falling and blasting, missiles
//! homing, turned away and seeking anew, shots at points going off and shots leaving survivors. Every value expected is
//! the reference's own: its `World`'s `updateWeapons`, `launchPoint` and `updateProjectiles` run on the same units, the
//! clock on a tenth of a second each turn.

use std::collections::BTreeMap;

use xml::Database;

use super::moving::unit;
use crate::{Hit, PlayerEntry, Setup, TeamSetup, World};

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
</HardPoints>"#;

fn database() -> Database {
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

/// A turn of a tenth of a second: the clock on, the shooter's hardpoints firing where one is given, then the shots
/// in flight.
fn turn(world: &mut World, database: &Database, shooter: Option<usize>) {
    world.time += 0.1;
    if let Some(shooter) = shooter {
        world.update_weapons(database, shooter, 0.1);
    }
    world.update_projectiles(database, 0.1);
}

/// The health of units, by their places.
fn health(world: &World, places: &[usize]) -> Vec<f64> {
    places.iter().map(|&place| world.units[place].health).collect()
}

/// Where the first shot in flight is, how far it has flown and how long.
fn first(world: &World) -> [f64; 5] {
    let row = &world.shots[world.projectiles[0].row];
    [row.x, row.y, row.z, row.flown, row.age]
}

/// Turns until the shots in flight number otherwise than they did: how many turns and how many there are then.
fn until_changed(world: &mut World, database: &Database, shooter: Option<usize>, most: usize) -> (usize, usize) {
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
    let at = [466.690_475_583_121_4, 466.690_475_583_121_4, 0.785_398_163_397_448_3];
    assert_eq!(made, [("Wreck".to_owned(), 1, at)]);
}
