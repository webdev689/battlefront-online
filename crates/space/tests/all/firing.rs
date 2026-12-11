//! Firing on a database built here: hardpoints' arcs, volleys, targets and the shots they launch, a unit's own weapon
//! and the shots its abilities fire. Every value expected is the reference's own: its `World`'s `canBear`,
//! `updateWeapons` and `updateTurret` and `abilities.js`'s `useAbility` run on the same units, its priority sets read,
//! with the clock on a tenth of a second each turn.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

use tactical::Category;
use xml::{Database, PrioritySets};

use crate::moving::{attack, unit};
use space::{AbilityTarget, PlayerEntry, PlayerSetup, Setup, ShotKind, TeamSetup, World, can_bear};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Front"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Front</HardPoints></SpaceUnit>
<SpaceUnit Name="Turret"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Turret</HardPoints></SpaceUnit>
<SpaceUnit Name="Flak"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Flak</HardPoints></SpaceUnit>
<SpaceUnit Name="Burst"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Burst</HardPoints></SpaceUnit>
<SpaceUnit Name="Picky"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Picky</HardPoints></SpaceUnit>
<SpaceUnit Name="Slow"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Slow</HardPoints></SpaceUnit>
<SpaceUnit Name="Busy"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Busy</HardPoints></SpaceUnit>
<SpaceUnit Name="Manual"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Manual</HardPoints></SpaceUnit>
<SpaceUnit Name="Bomber"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Bomb</HardPoints></SpaceUnit>
<SpaceUnit Name="Nose"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Nose</HardPoints></SpaceUnit>
<SpaceUnit Name="Launcher"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Missile</HardPoints>
<Targeting_Fire_Inaccuracy_Fixed_Radius>10</Targeting_Fire_Inaccuracy_Fixed_Radius></SpaceUnit>
<SpaceUnit Name="Rocketeer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Rocket</HardPoints></SpaceUnit>
<SpaceUnit Name="Ranker"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Burst</HardPoints>
<Targeting_Priority_Set>Ranks</Targeting_Priority_Set></SpaceUnit>
<SpaceUnit Name="Sparer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Burst</HardPoints>
<Targeting_Priority_Set>Spare</Targeting_Priority_Set></SpaceUnit>
<SpaceUnit Name="Spray"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Spray</HardPoints></SpaceUnit>
<SpaceUnit Name="Blind"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Blind</HardPoints></SpaceUnit>
<SpaceUnit Name="Steady"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Projectile_Types>Bolt</Projectile_Types></SpaceUnit>
<SpaceUnit Name="Darter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Dart</HardPoints></SpaceUnit>
<SpaceUnit Name="Prow"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Lance</HardPoints>
<Targeting_Fire_Inaccuracy_Fixed_Radius>10</Targeting_Fire_Inaccuracy_Fixed_Radius></SpaceUnit>
<SpaceUnit Name="Lancer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Missile</HardPoints>
<Targeting_Fire_Inaccuracy_Fixed_Radius>10</Targeting_Fire_Inaccuracy_Fixed_Radius><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>HUNT</Type></Unit_Ability><Unit_Ability><Type>LURE</Type>
<Targeting_Fire_Inaccuracy_Fixed_Radius_Override>40</Targeting_Fire_Inaccuracy_Fixed_Radius_Override></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Gunner"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Projectile_Types>Bolt, Bolt</Projectile_Types>
<Targeting_Fire_Inaccuracy>Frigate, 30</Targeting_Fire_Inaccuracy></SpaceUnit>
<SpaceUnit Name="Revealer"><Behavior>STARSHIP_LOCOMOTOR, REVEAL</Behavior><HardPoints>HP_Burst</HardPoints></SpaceUnit>
<SpaceUnit Name="Racer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Rush</HardPoints>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>TURBO</Type>
<Mod_Multiplier>MAX_SPEED_MULTIPLIER, 1.5</Mod_Multiplier></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Dynamo"><Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Energy_Capacity>20</Energy_Capacity>
<Projectile_Types>Spark</Projectile_Types></SpaceUnit>
<SpaceUnit Name="Lucky"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability>
<Type>LUCKY_SHOT</Type><Projectile_Types_Override>Bolt</Projectile_Types_Override>
<Mod_Multiplier>CAUSE_DAMAGE_MULTIPLIER, 3</Mod_Multiplier></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Ion"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability>
<Type>ION_CANNON_SHOT</Type><Projectile_Types_Override>Bolt</Projectile_Types_Override></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Ram"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Ram</HardPoints></SpaceUnit>
<SpaceUnit Name="Fixed"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Fixed</HardPoints></SpaceUnit>
<SpaceUnit Name="Thrower"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Stone</HardPoints></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<CategoryMask>Frigate, Capital</CategoryMask></SpaceUnit>
<SpaceUnit Name="Carrier"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Shield, HP_Engine</HardPoints></SpaceUnit>
<SpaceUnit Name="Interceptor"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Fighter</Ship_Class></SpaceUnit>
<Squadron Name="Wing"><Squadron_Units>Interceptor, Interceptor</Squadron_Units></Squadron>
<SpaceUnit Name="Corvette"><Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Energy_Capacity>25</Energy_Capacity>
<Projectile_Types>Charge</Projectile_Types><Projectile_Fire_Recharge_Seconds>1</Projectile_Fire_Recharge_Seconds>
<Projectile_Fire_Pulse_Count>3</Projectile_Fire_Pulse_Count><Targeting_Max_Attack_Distance>500</Targeting_Max_Attack_Distance></SpaceUnit>
<Projectile Name="Bolt"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage><Projectile_Category>LASER</Projectile_Category>
<Targeting_Fire_Inaccuracy>Frigate, 60</Targeting_Fire_Inaccuracy></Projectile>
<Projectile Name="Dart"><Max_Speed>20</Max_Speed><Projectile_Max_Flight_Distance>10</Projectile_Max_Flight_Distance></Projectile>
<Projectile Name="Bomb"><Max_Speed>5</Max_Speed><Projectile_Category>BOMB</Projectile_Category><Projectile_Damage>0</Projectile_Damage>
<Projectile_Blast_Area_Damage>40</Projectile_Blast_Area_Damage><Projectile_Blast_Area_Range>50</Projectile_Blast_Area_Range></Projectile>
<Projectile Name="Missile"><Max_Speed>10</Max_Speed><Projectile_Category>MISSILE</Projectile_Category><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn>
<Projectile_Max_Scan_Range>300</Projectile_Max_Scan_Range></Projectile>
<Projectile Name="Rocket"><Max_Speed>15</Max_Speed><Projectile_Category>ROCKET</Projectile_Category>
<Projectile_Rocket_Straight_Distance>100</Projectile_Rocket_Straight_Distance></Projectile>
<Projectile Name="Spark"><Max_Speed>0</Max_Speed><Projectile_Energy_Per_Shot>5</Projectile_Energy_Per_Shot></Projectile>
<Projectile Name="Stone"><Max_Speed>0</Max_Speed></Projectile>
<Projectile Name="Charge"><Max_Speed>30</Max_Speed><Projectile_Energy_Per_Shot>10</Projectile_Energy_Per_Shot></Projectile>
</Units>"#;

const PRIORITIES: &str = r#"<Priority_Sets>
<Priority_Set Name="Ranks"><Attack_Priorities>Hulk, 0.5, Carrier, 0.2</Attack_Priorities>
<Hard_Point_Priorities>ENGINE, SHIELD_GENERATOR, ENGINE</Hard_Point_Priorities></Priority_Set>
<Priority_Set Name="Spare"><Hard_Point_Exclusions>SHIELD_GENERATOR</Hard_Point_Exclusions></Priority_Set>
</Priority_Sets>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Front"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>90</Fire_Cone_Width><Fire_Cone_Height>40</Fire_Cone_Height><Fire_Range_Distance>500</Fire_Range_Distance>
<Fire_Min_Range_Distance>100</Fire_Min_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Turret"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Is_Turret>Yes</Is_Turret><Turret_Rotate_Extent_Degrees>45</Turret_Rotate_Extent_Degrees><Fire_Range_Distance>500</Fire_Range_Distance></HardPoint>
<HardPoint Name="HP_Flak"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>500</Fire_Range_Distance>
<Fire_Category_Restrictions>Fighter</Fire_Category_Restrictions></HardPoint>
<HardPoint Name="HP_Burst"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Pulse_Count>3</Fire_Pulse_Count>
<Fire_Pulse_Delay_Seconds>0.2</Fire_Pulse_Delay_Seconds><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Max_Recharge_Seconds>2</Fire_Max_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Picky"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Max_Recharge_Seconds>3</Fire_Max_Recharge_Seconds><Allow_Opportunity_Fire_When_Idle>No</Allow_Opportunity_Fire_When_Idle></HardPoint>
<HardPoint Name="HP_Slow"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Max_Recharge_Seconds>5</Fire_Max_Recharge_Seconds><Allow_Opportunity_Fire_When_Idle>No</Allow_Opportunity_Fire_When_Idle></HardPoint>
<HardPoint Name="HP_Busy"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>90</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Allow_Opportunity_Fire_When_Targeting>No</Allow_Opportunity_Fire_When_Targeting></HardPoint>
<HardPoint Name="HP_Manual"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Requires_Manual_Target_Assignment>Yes</Requires_Manual_Target_Assignment>
<Manual_Hardpoint_Firing_Cooldown_Secs>2.71</Manual_Hardpoint_Firing_Cooldown_Secs></HardPoint>
<HardPoint Name="HP_Bomb"><Type>HARD_POINT_WEAPON_TORPEDO</Type><Fire_Projectile_Type>Bomb</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Nose"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fires_Forward>Yes</Fires_Forward>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Missile"><Type>HARD_POINT_WEAPON_MISSILE</Type><Fire_Projectile_Type>Missile</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Rocket"><Type>HARD_POINT_WEAPON_MISSILE</Type><Fire_Projectile_Type>Rocket</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Stone"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Stone</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Spray"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Inaccuracy_Distance>Capital, 50</Fire_Inaccuracy_Distance><Fire_Inaccuracy_Distance>Frigate, 30</Fire_Inaccuracy_Distance></HardPoint>
<HardPoint Name="HP_Blind"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Inaccuracy_Distance>Corvette, 500</Fire_Inaccuracy_Distance></HardPoint>
<HardPoint Name="HP_Dart"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Dart</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Lance"><Type>HARD_POINT_WEAPON_MISSILE</Type><Fire_Projectile_Type>Missile</Fire_Projectile_Type><Fires_Forward>Yes</Fires_Forward>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Rush"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Pulse_Count>3</Fire_Pulse_Count>
<Fire_Pulse_Delay_Seconds>0.2</Fire_Pulse_Delay_Seconds><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Turbo_Mode_Weapon_Delay_Multiplier>0.5</Turbo_Mode_Weapon_Delay_Multiplier></HardPoint>
<HardPoint Name="HP_Ram"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fires_Forward>Yes</Fires_Forward>
<Fire_Cone_Width>90</Fire_Cone_Width><Fire_Range_Distance>500</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Fixed"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Is_Turret>Yes</Is_Turret><Turret_Rotate_Extent_Degrees>0</Turret_Rotate_Extent_Degrees><Fire_Range_Distance>500</Fire_Range_Distance></HardPoint>
<HardPoint Name="HP_Shield"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Is_Targetable>No</Is_Targetable></HardPoint>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type></HardPoint>
</HardPoints>"#;

fn files() -> BTreeMap<String, Vec<u8>> {
    [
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
        ("TargetingPrioritySetFiles.xml", "<Files><File>Priorities.xml</File></Files>".to_owned()),
        ("Priorities.xml", PRIORITIES.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect()
}

fn database() -> Database {
    let files = files();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The Empire's players 1 and 3, the first human where asked, and the Rebels' player 2, the fog off and the priority
/// sets read.
fn world(database: &Database, human: bool) -> World {
    let player = |id, team| {
        let setup = PlayerSetup { human: human && id == 1, ..PlayerSetup::default() };
        PlayerEntry { id, team, setup, ..PlayerEntry::default() }
    };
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
    let files = files();
    world.priority_sets = PrioritySets::load(&|path| files.get(path).cloned());
    world
}

/// Turns of a tenth of a second, the clock on and then a unit's hardpoints firing, or its own weapon: each shot
/// launched, by the turn and the number of the unit it is fired at.
fn run(world: &mut World, database: &Database, place: usize, count: usize, own: bool) -> Vec<(usize, u32)> {
    let mut fired = Vec::new();
    for turn in 0..count {
        let before = world.projectiles.len();
        world.time += 0.1;
        if own {
            world.update_turret(database, place, 0.1);
        } else {
            world.update_weapons(database, place, 0.1);
        }
        fired.extend(world.projectiles[before..].iter().map(|shot| (turn, shot.target.unwrap_or(u32::MAX))));
    }
    fired
}

/// A hardpoint's wait to recharge, its pulses left, its wait to the next and when it next looks for a target.
fn waits(world: &World, place: usize) -> [f64; 4] {
    let hardpoint = &world.units[place].hardpoints[0];
    [hardpoint.cooldown, hardpoint.pulses_left, hardpoint.pulse_timer, hardpoint.look_at.unwrap_or(f64::NAN)]
}

/// A unit of a type at the origin with an enemy listed, of another type, where it stands and heads.
fn facing(
    database: &Database,
    human: bool,
    name: &str,
    heading: f64,
    enemy: &str,
    at: [f64; 3],
) -> (World, usize, usize) {
    let mut world = world(database, human);
    let shooter = unit(&mut world, database, name, 1, [0.0, 0.0, heading]);
    let target = unit(&mut world, database, enemy, 2, at);
    world.units[shooter].enemies = vec![world.units[target].id];
    (world, shooter, target)
}

#[test]
fn arcs_hold_across_and_up_banked_pitched_and_turned() {
    let database = database();
    let mut world = world(&database, false);
    let front = unit(&mut world, &database, "Front", 1, [0.0; 3]);
    let turret = unit(&mut world, &database, "Turret", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let bears = |world: &mut World, shooter: usize, [x, y, z]: [f64; 3]| {
        let other = &mut world.units[target];
        (other.x, other.y, other.z) = (x, y, z);
        let unit = &world.units[shooter];
        can_bear(&database, unit, &unit.hardpoints[0], &world.units[target])
    };
    // Within its cone across and up, its reach to the target's edge, and not its least reach.
    let level = [[300.0, 0.0, 0.0], [300.0, 290.0, 0.0], [300.0, 320.0, 0.0], [300.0, 0.0, 100.0], [300.0, 0.0, 150.0]];
    assert_eq!(level.map(|at| bears(&mut world, front, at)), [true, true, false, true, false]);
    let near_and_far = [[50.0, 0.0, 0.0], [100.0, 0.0, 0.0], [510.0, 0.0, 0.0], [520.0, 0.0, 0.0], [530.0, 0.0, 0.0]];
    assert_eq!(near_and_far.map(|at| bears(&mut world, front, at)), [false, true, true, true, false]);
    let up_and_down = [[300.0, 0.0, 100.0], [300.0, 0.0, 150.0], [300.0, 0.0, -100.0]];
    world.units[front].roll = 0.5;
    assert_eq!(up_and_down.map(|at| bears(&mut world, front, at)), [true, false, true]);
    assert!(!bears(&mut world, front, [300.0, 100.0, 75.0]));
    (world.units[front].roll, world.units[front].pitch) = (0.0, 0.3);
    assert_eq!(up_and_down.map(|at| bears(&mut world, front, at)), [true, true, false]);
    assert!(!bears(&mut world, front, [300.0, 100.0, -25.0]));
    (world.units[front].pitch, world.units[front].heading) = (0.0, 1.0);
    let turned = [[300.0, 0.0, 0.0], [libm::cos(1.0) * 300.0, libm::sin(1.0) * 300.0, 0.0]];
    assert_eq!(turned.map(|at| bears(&mut world, front, at)), [false, true]);
    // A turret turns as far as it may either way, whatever the height.
    let about =
        [[300.0, 290.0, 0.0], [300.0, 300.0, 0.0], [300.0, 320.0, 0.0], [-300.0, 0.0, 0.0], [300.0, 0.0, 290.0]];
    assert_eq!(about.map(|at| bears(&mut world, turret, at)), [true, true, false, false, true]);
    // One that turns not at all still fires dead ahead at any height.
    let fixed = unit(&mut world, &database, "Fixed", 1, [0.0; 3]);
    assert_eq!(world.units[fixed].hardpoints[0].turret, 0.0);
    assert_eq!([[300.0, 0.0, 50.0], [300.0, 10.0, 0.0]].map(|at| bears(&mut world, fixed, at)), [true, false]);
}

#[test]
fn hardpoints_fire_at_none_of_the_classes_they_are_kept_from() {
    let database = database();
    let mut world = world(&database, false);
    let flak = unit(&mut world, &database, "Flak", 1, [0.0; 3]);
    let interceptor = unit(&mut world, &database, "Interceptor", 2, [300.0, 0.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let (unit, hardpoint) = (&world.units[flak], &world.units[flak].hardpoints[0]);
    assert_eq!(world.units[interceptor].size_class, "FIGHTER");
    assert!(!can_bear(&database, unit, hardpoint, &world.units[interceptor]));
    assert!(can_bear(&database, unit, hardpoint, &world.units[hulk]));
}

#[test]
fn volleys_fire_their_pulses_a_delay_apart_then_recharge() {
    let database = database();
    let (mut world, burst, hulk) = facing(&database, false, "Burst", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    let id = world.units[hulk].id;
    assert_eq!(world.units[burst].hardpoints[0].cooldown, 1.696_957_432_199_269_5);
    let fired = run(&mut world, &database, burst, 40, false);
    assert_eq!(fired, [16, 18, 20, 34, 36, 38].map(|turn| (turn, id)));
    assert_eq!(waits(&world, burst), [1.133_072_988_223_284_4, 0.0, 0.0, 2.2]);
}

#[test]
fn a_unit_holding_its_fire_or_cloaked_fires_nothing_and_its_hardpoints_wait() {
    let database = database();
    for hold in [true, false] {
        let (mut world, burst, _) = facing(&database, false, "Burst", 0.0, "Hulk", [300.0, 0.0, 0.0]);
        if hold {
            world.units[burst].hold_fire = true;
        } else {
            world.units[burst].cloaked = true;
        }
        assert_eq!(run(&mut world, &database, burst, 40, false), []);
        let hardpoint = &world.units[burst].hardpoints[0];
        assert_eq!((hardpoint.cooldown, hardpoint.look_at), (1.696_957_432_199_269_5, None));
    }
}

#[test]
fn opportunity_fire_is_as_each_hardpoints_rules_say_for_a_player_or_a_slow_hardpoint() {
    let database = database();
    // Each turn a shot is fired in, at the enemy ahead: another enemy behind is the one attacked, where one is, and the
    // unit's target, or the one ahead is.
    let volley = |name: &str, human: bool, ordered: Option<bool>| {
        let (mut world, shooter, hulk) = facing(&database, human, name, 0.0, "Hulk", [300.0, 0.0, 0.0]);
        let carrier = unit(&mut world, &database, "Carrier", 2, [-300.0, 0.0, 0.0]);
        let (hulk, carrier) = (world.units[hulk].id, world.units[carrier].id);
        world.units[shooter].enemies = vec![hulk, carrier];
        if let Some(on_target) = ordered {
            world.set_order(shooter, attack(carrier), false);
            world.units[shooter].target = Some(if on_target { carrier } else { hulk });
        }
        let fired = run(&mut world, &database, shooter, 40, false);
        assert!(fired.iter().all(|&(_, target)| target == hulk));
        fired.into_iter().map(|(turn, _)| turn).collect::<Vec<_>>()
    };
    // An AI's hardpoint that recharges within the cutoff, as long as it, fires whatever its rules; a player's, or one
    // slower, not.
    assert_eq!(volley("Picky", false, None), [25, 39]);
    assert_eq!(volley("Picky", true, None), []);
    assert_eq!(volley("Slow", false, None), []);
    // One kept from firing at will while it attacks, when the target attacked is out of its arc; an attack on another
    // than the unit's target is none.
    let at_will = [8, 19, 30];
    assert_eq!(volley("Busy", false, Some(true)), at_will);
    assert_eq!(volley("Busy", true, Some(true)), []);
    assert_eq!(volley("Busy", true, None), at_will);
    assert_eq!(volley("Busy", true, Some(false)), at_will);
}

#[test]
fn an_attack_on_a_squadron_whose_first_fighter_lies_dead_is_none_and_a_slow_hardpoint_does_not_look() {
    let database = database();
    // An AI's slow hardpoint kept from firing at will while idle, its unit attacking a squadron out of its reach, the
    // unit's target that squadron's first fighter: a step can leave one dead and still first, as the reference's can.
    let volley = |dead: bool| {
        let (mut world, shooter, _) = facing(&database, false, "Slow", 0.0, "Hulk", [300.0, 0.0, 0.0]);
        let wing = database.object_type("Wing").unwrap();
        let squad = world.spawn(&database, &wing, 2, [-2000.0, 0.0, 0.0]).unwrap();
        let first = world.squad(squad).unwrap().fighters[0];
        let place = world.place_of(first).unwrap();
        world.units[place].dead = dead;
        world.set_order(shooter, attack(squad), false);
        world.units[shooter].target = Some(first);
        let fired = run(&mut world, &database, shooter, 100, false);
        (fired.into_iter().map(|(turn, _)| turn).collect::<Vec<_>>(), world.units[shooter].hardpoints[0].look_at)
    };
    assert_eq!(volley(false), (vec![42, 60, 77, 97], Some(4.800_000_000_000_001)));
    assert_eq!(volley(true), (vec![], None));
}

#[test]
fn manual_hardpoints_fire_only_where_set_and_let_go_of_what_a_player_set_who_then_waits() {
    let database = database();
    let (mut world, manual, hulk) = facing(&database, false, "Manual", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    let id = world.units[hulk].id;
    assert_eq!(run(&mut world, &database, manual, 30, false), []);
    world.units[manual].hardpoints[0].manual = Some(id);
    assert_eq!(run(&mut world, &database, manual, 30, false), [1, 12, 23].map(|turn| (turn, id)));
    assert_eq!(world.units[manual].hardpoints[0].manual, Some(id));
    world.units[manual].hardpoints[0].manual_by = Some(1);
    assert_eq!(run(&mut world, &database, manual, 30, false), [(4, id)]);
    let hardpoint = &world.units[manual].hardpoints[0];
    assert_eq!((hardpoint.manual, hardpoint.manual_by), (None, None));
    // The player who set it waits from when it fired, to a thirtieth of a second.
    let setter = world.player(1).unwrap();
    assert_eq!((setter.manual_start, setter.manual_span), (6.499_999_999_999_993, 2.7));
}

#[test]
fn shots_aim_at_the_nearest_targetable_hardpoint_or_at_the_one_an_attack_picks() {
    let database = database();
    for (ordered, picked) in [(false, [Some(1), None, None]), (true, [Some(0); 3])] {
        let (mut world, burst, carrier) = facing(&database, false, "Burst", 0.0, "Carrier", [300.0, 0.0, 0.0]);
        if ordered {
            let id = world.units[carrier].id;
            world.set_order(burst, attack(id), false);
            world.units[burst].target = Some(id);
        }
        assert_eq!(run(&mut world, &database, burst, 20, false).len(), 2);
        let unit = &world.units[burst];
        let which = |aimed: Option<(u32, usize)>| aimed.map(|(_, which)| which);
        let aimed = [world.projectiles[0].target_hardpoint, which(unit.hardpoints[0].target_hardpoint)];
        assert_eq!([aimed[0], aimed[1], which(unit.order_hardpoint)], picked, "ordered {ordered}");
    }
}

#[test]
fn a_shot_at_a_unit_whose_targetable_hardpoints_have_fallen_aims_at_the_one_picked_for_it() {
    let database = database();
    let (mut world, burst, carrier) = facing(&database, false, "Burst", 0.0, "Carrier", [300.0, 0.0, 0.0]);
    world.units[carrier].hardpoints[1].alive = false;
    run(&mut world, &database, burst, 20, false);
    let aimed: Vec<Option<usize>> = world.projectiles.iter().map(|shot| shot.target_hardpoint).collect();
    assert_eq!(aimed, [Some(0); 2]);
}

#[test]
fn an_attack_ordered_at_a_hardpoint_since_fallen_aims_at_the_one_picked_for_it() {
    let database = database();
    let (mut world, burst, carrier) = facing(&database, false, "Burst", 0.0, "Carrier", [300.0, 0.0, 0.0]);
    let id = world.units[carrier].id;
    world.set_order(burst, attack(id), false);
    (world.units[burst].target, world.units[burst].target_hp) = (Some(id), Some((id, 1)));
    world.units[carrier].hardpoints[1].alive = false;
    run(&mut world, &database, burst, 20, false);
    let aimed: Vec<Option<usize>> = world.projectiles.iter().map(|shot| shot.target_hardpoint).collect();
    let unit = &world.units[burst];
    let which = |aimed: Option<(u32, usize)>| aimed.map(|(_, which)| which);
    let held = [which(unit.hardpoints[0].target_hardpoint), which(unit.order_hardpoint), which(unit.target_hp)];
    assert_eq!((aimed, held), (vec![Some(0); 2], [Some(0), Some(0), Some(1)]));
}

#[test]
fn an_own_weapon_fires_its_pulses_while_its_energy_lasts() {
    let database = database();
    let (mut world, corvette, hulk) = facing(&database, false, "Corvette", 0.0, "Hulk", [200.0, 100.0, 0.0]);
    let id = world.units[hulk].id;
    let unit = &world.units[corvette];
    let energy = |unit: &space::Unit| unit.energy.map_or(f64::NAN, |energy| energy.value);
    assert_eq!([unit.own_weapon().unwrap().cooldown, energy(unit), unit.height], [0.866_666_666_666_666_7, 25.0, 20.0]);
    assert_eq!(run(&mut world, &database, corvette, 30, true), [(9, id), (10, id)]);
    let unit = &world.units[corvette];
    let weapon = unit.own_weapon().unwrap();
    // Its third pulse waits on the energy it lacks, its wait running on below 0.
    let state = [energy(unit), unit.aim.unwrap(), weapon.cooldown, weapon.pulses_left, weapon.pulse_timer];
    assert_eq!(state, [5.0, 0.463_647_609_000_806_1, -0.033_333_333_333_333_19, 1.0, -1.800_000_000_000_000_5]);
    let shot = &world.projectiles[0];
    assert_eq!((shot.start, shot.damage), ([0.0, 0.0, 10.0], 5.0));
}

/// A unit's first two shots at a Hulk ahead, by the turn, as each of the next ones; and its hardpoint's waits after.
fn first_shots(database: &Database, name: &str, heading: f64, target_heading: f64) -> World {
    let (mut world, shooter, hulk) = facing(database, false, name, heading, "Hulk", [300.0, 0.0, target_heading]);
    let id = world.units[hulk].id;
    let fired = run(&mut world, database, shooter, 20, false);
    let expected: &[(usize, u32)] = if name == "Thrower" { &[] } else { &[(8, id), (19, id)] };
    assert_eq!(fired, expected, "{name}");
    assert_eq!(waits(&world, shooter), [1.0, 0.0, 0.0, 1.4], "{name}");
    world
}

#[test]
fn shots_set_off_as_their_category_and_their_hardpoint_say() {
    let database = database();
    let world = first_shots(&database, "Bomber", 1.0, 0.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    // A bomb sets off along its shooter's heading, doing its blast's damage where it does none of its own.
    assert_eq!((shot.category, shot.homing, row.kind), (Some(Category::Bomb), false, ShotKind::General));
    assert_eq!([row.vx, row.vy, row.vz], [81.045_345_880_220_96, 126.220_647_721_184_48, 0.0]);
    assert_eq!((shot.start, shot.aim, shot.damage, row.reach), ([0.0; 3], [300.0, 0.0, 0.0], 40.0, 620.0));
    // One fired straight ahead goes the way its unit heads.
    let world = first_shots(&database, "Nose", 0.5, 0.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    assert_eq!(
        (shot.category, shot.homing, row.kind, shot.damage),
        (Some(Category::Laser), false, ShotKind::Plain, 10.0)
    );
    assert_eq!([row.vx, row.vy, row.vz], [526.549_537_134_223_7, 287.655_323_162_521_8, 0.0]);
    // A missile homes on a point off its target's centre in the target's own frame, as far as its shooter scatters.
    let world = first_shots(&database, "Launcher", 0.0, 1.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    assert_eq!(
        (shot.category, shot.homing, row.kind, row.homing()),
        (Some(Category::Missile), true, ShotKind::General, true)
    );
    assert_eq!([row.vx, row.vy, row.vz], [300.0, 0.0, 0.0]);
    assert_eq!(shot.offset, [-12.992_885_858_072_269, 0.473_912_446_123_323_5, 14.829_349_955_543_876]);
    assert_eq!([shot.damage, shot.turn, shot.scan], [5.0, FRAC_PI_2, 300.0]);
    // A rocket flies its path.
    let world = first_shots(&database, "Rocketeer", 0.0, 0.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    assert_eq!(
        (shot.category, row.kind, shot.path.as_ref().map(tactical::Path::total)),
        (Some(Category::Rocket), ShotKind::General, Some(300.0))
    );
    assert_eq!([row.vx, row.vy, row.vz], [450.0, 0.0, 0.0]);
    // One of no speed launches nothing, but its hardpoint counts it fired.
    assert!(first_shots(&database, "Thrower", 0.0, 0.0).projectiles.is_empty());
}

#[test]
fn shots_lead_a_moving_target_straight_on_or_round_its_last_places() {
    let database = database();
    let last_places = [[300.0, -4.0, 0.0], [299.0, -8.0, 0.0]];
    let cases = [
        (None, [300.0, 20.044_593_143_431_83, 0.0]),
        (Some(last_places), [267.193_696_062_133_6, -5.217_833_414_880_804, 0.0]),
    ];
    for (history, aim) in cases {
        let (mut world, burst, hulk) = facing(&database, false, "Burst", 0.0, "Hulk", [300.0, 0.0, FRAC_PI_2]);
        (world.units[hulk].speed, world.units[hulk].history) = (40.0, history);
        run(&mut world, &database, burst, 20, false);
        assert_eq!(world.projectiles[0].aim, aim);
    }
}

#[test]
fn each_turn_a_ship_keeps_its_last_two_places_and_a_fighter_its_first() {
    let database = database();
    let mut world = world(&database, false);
    let hulk = unit(&mut world, &database, "Hulk", 1, [100.0, 200.0, 0.0]);
    // Lone fighters come with squadrons: a ship taken for one.
    let fighter = unit(&mut world, &database, "Hulk", 2, [-100.0, 50.0, 0.0]);
    world.units[fighter].is_fighter = true;
    world.update_units(&database, 0.1);
    assert_eq!(world.units[hulk].history, Some([[100.0, 200.0, 0.0]; 2]));
    world.units[hulk].x = 110.0;
    world.update_units(&database, 0.1);
    assert_eq!(world.units[hulk].history, Some([[110.0, 200.0, 0.0], [100.0, 200.0, 0.0]]));
    let [first, before] = world.units[fighter].history.unwrap();
    assert_eq!(first, [-100.0, 50.0, 0.0]);
    assert!(before.iter().all(|axis| axis.is_nan()));
}

/// The turns an attack on a unit fires in, by its number, the unit given it as its target.
fn attacking(world: &mut World, database: &Database, place: usize, target: u32, count: usize) -> Vec<usize> {
    world.set_order(place, attack(target), false);
    world.units[place].target = Some(target);
    run(world, database, place, count, false).into_iter().map(|(turn, _)| turn).collect()
}

#[test]
fn an_attack_picks_its_hardpoint_again_once_it_falls_or_for_another_target_and_none_for_one_without() {
    let database = database();
    let (mut world, burst, first) = facing(&database, false, "Burst", 0.0, "Carrier", [300.0, 0.0, 0.0]);
    let second = unit(&mut world, &database, "Carrier", 2, [0.0, 300.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [-300.0, 0.0, 0.0]);
    let fallen = first;
    let [first, second, hulk] = [first, second, hulk].map(|place| world.units[place].id);
    world.units[burst].enemies = vec![first, second, hulk];
    assert_eq!(attacking(&mut world, &database, burst, first, 20), [16, 18]);
    world.units[fallen].hardpoints[0].alive = false;
    let turns: Vec<usize> = run(&mut world, &database, burst, 40, false).into_iter().map(|(turn, _)| turn).collect();
    assert_eq!(turns, [0, 20, 22, 24, 39]);
    // A volley under way keeps its target through the new order.
    assert_eq!(attacking(&mut world, &database, burst, second, 40), [1, 3, 18, 20, 22]);
    assert_eq!(attacking(&mut world, &database, burst, hulk, 20), [0, 2, 4, 16, 18]);
    let aimed: Vec<(Option<u32>, Option<usize>)> =
        world.projectiles.iter().map(|shot| (shot.target, shot.target_hardpoint)).collect();
    let mut expected = vec![(Some(first), Some(0)); 3];
    expected.extend(
        [(Some(first), Some(1)); 6].into_iter().chain([(Some(second), Some(0)); 3]).chain([(Some(hulk), None); 5]),
    );
    assert_eq!(aimed, expected);
    let unit = &world.units[burst];
    assert_eq!((unit.hardpoints[0].target_hardpoint, unit.order_hardpoint), (None, Some((second, 0))));
}

#[test]
fn an_attack_aims_at_the_hardpoint_its_priority_set_ranks_first_and_keeps_it_40_past_its_reach() {
    let database = database();
    // Burst names no set; Ranker's ranks engines first (and again third), Sparer's passes over shield generators.
    for (name, x, picked) in [("Burst", 610.0, 0), ("Ranker", 300.0, 1), ("Sparer", 300.0, 1)] {
        let (mut world, shooter, carrier) = facing(&database, false, name, 0.0, "Carrier", [x, 0.0, 0.0]);
        let id = world.units[carrier].id;
        assert_eq!(attacking(&mut world, &database, shooter, id, 20).len(), 2, "{name}");
        let aimed: Vec<Option<usize>> = world.projectiles.iter().map(|shot| shot.target_hardpoint).collect();
        assert_eq!(aimed, [Some(picked); 2], "{name}");
    }
}

#[test]
fn a_better_ranked_enemy_is_taken_over_the_one_held_an_equal_nearer_one_not_and_of_two_as_near_the_first() {
    let database = database();
    let (mut world, ranker, held) = facing(&database, false, "Ranker", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    let carrier = unit(&mut world, &database, "Carrier", 2, [0.0, 400.0, 0.0]);
    let nearer = unit(&mut world, &database, "Hulk", 2, [200.0, 0.0, 0.0]);
    let [held, carrier, nearer] = [held, carrier, nearer].map(|place| world.units[place].id);
    let mut turns = Vec::new();
    for enemies in [vec![held], vec![held, nearer], vec![held, nearer, carrier]] {
        world.units[ranker].enemies = enemies;
        turns.push(run(&mut world, &database, ranker, 20, false));
    }
    let at = |target: u32, fired: &[usize]| fired.iter().map(|&turn| (turn, target)).collect::<Vec<_>>();
    assert_eq!(turns, [at(held, &[16, 18]), at(held, &[0, 12, 14, 16]), at(carrier, &[9, 11, 13])]);
    let (mut world, ranker, above) = facing(&database, false, "Ranker", 0.0, "Hulk", [0.0, 300.0, 0.0]);
    let below = unit(&mut world, &database, "Hulk", 2, [0.0, -300.0, 0.0]);
    let [above, below] = [above, below].map(|place| world.units[place].id);
    world.units[ranker].enemies = vec![above, below];
    let fired = run(&mut world, &database, ranker, 20, false);
    assert!(fired.len() == 2 && fired.iter().all(|&(_, target)| target == above));
}

#[test]
fn a_target_that_stops_bearing_mid_volley_leaves_the_rest_of_it_for_another_once_it_is_time_to_look() {
    let database = database();
    let (mut world, burst, ahead) = facing(&database, false, "Burst", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    let beyond = unit(&mut world, &database, "Hulk", 2, [0.0, 500.0, 0.0]);
    let moved = ahead;
    let [ahead, beyond] = [ahead, beyond].map(|place| world.units[place].id);
    world.units[burst].enemies = vec![ahead, beyond];
    assert_eq!(run(&mut world, &database, burst, 17, false), [(16, ahead)]);
    world.units[moved].x = 2000.0;
    assert_eq!(run(&mut world, &database, burst, 33, false), [4, 6, 19, 21, 23].map(|turn| (turn, beyond)));
}

#[test]
fn a_held_target_out_of_reach_is_let_go_for_another_and_a_dead_enemy_passed_over() {
    let database = database();
    let (mut world, burst, ahead) = facing(&database, false, "Burst", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    let dead = unit(&mut world, &database, "Hulk", 2, [100.0, 0.0, 0.0]);
    let beyond = unit(&mut world, &database, "Hulk", 2, [0.0, 500.0, 0.0]);
    world.units[dead].dead = true;
    let moved = ahead;
    let [dead, ahead, beyond] = [dead, ahead, beyond].map(|place| world.units[place].id);
    world.units[burst].enemies = vec![dead, ahead, beyond];
    let mut fired = run(&mut world, &database, burst, 25, false);
    world.units[moved].x = 2000.0;
    fired.extend(run(&mut world, &database, burst, 25, false));
    let targets: Vec<u32> = fired.into_iter().map(|(_, target)| target).collect();
    assert_eq!(targets, [ahead, ahead, ahead, beyond, beyond, beyond]);
}

#[test]
fn shots_lead_by_a_targets_pitch_within_their_flight_and_fire_not_where_the_lead_is_out_of_their_arc() {
    let database = database();
    // Pitched, a ship goes on more slowly, and a fighter climbs.
    let climbing = [300.0, 19.149_331_239_597_355, 5.923_582_308_189_443];
    for (fighter, aim) in [(false, [300.0, 19.145_599_399_788_924, 0.0]), (true, climbing)] {
        let (mut world, front, hulk) = facing(&database, false, "Front", 0.0, "Hulk", [300.0, 0.0, FRAC_PI_2]);
        let target = &mut world.units[hulk];
        (target.speed, target.pitch, target.is_fighter) = (40.0, 0.3, fighter);
        run(&mut world, &database, front, 20, false);
        assert_eq!(world.projectiles[0].aim, aim, "fighter {fighter}");
    }
    // A lead within the shot's flight and the target's size.
    let (mut world, darter, hulk) = facing(&database, false, "Darter", 0.0, "Hulk", [300.0, 0.0, FRAC_PI_2]);
    world.units[hulk].speed = 40.0;
    run(&mut world, &database, darter, 20, false);
    assert_eq!(world.projectiles[0].aim, [300.0, 20.044_593_143_431_83, 0.0]);
    // A target in the arc whose lead is not: the pulse waits on, a turn at a time; a gun fired ahead fires all the same.
    let (mut world, front, hulk) = facing(&database, false, "Front", 0.0, "Hulk", [300.0, 280.0, FRAC_PI_2]);
    world.units[hulk].speed = 200.0;
    assert_eq!(run(&mut world, &database, front, 20, false), []);
    assert_eq!(waits(&world, front), [-0.051_521_283_900_365_145, 1.0, 0.0, 1.4]);
    let (mut world, ram, hulk) = facing(&database, false, "Ram", 0.0, "Hulk", [300.0, 280.0, FRAC_PI_2]);
    world.units[hulk].speed = 200.0;
    let id = world.units[hulk].id;
    assert_eq!(run(&mut world, &database, ram, 20, false), [(8, id), (19, id)]);
}

#[test]
fn shots_stray_by_their_guns_tables_and_their_shooters_scatter_and_none_fired_ahead() {
    let database = database();
    // The first of a hardpoint's table naming one of the target's categories, by the distance to the lead.
    let (mut world, spray, hulk) = facing(&database, false, "Spray", 0.0, "Hulk", [300.0, 0.0, FRAC_PI_2]);
    world.units[hulk].speed = 40.0;
    run(&mut world, &database, spray, 20, false);
    assert_eq!(world.projectiles[0].aim, [281.411_471_755_201_26, -6.707_623_606_849_665_5, 37.156_035_805_055_73]);
    // A unit's own weapon, swapping, by the wider of its own table and its projectile's, over its attack's reach.
    let (mut world, gunner, _) = facing(&database, false, "Gunner", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    run(&mut world, &database, gunner, 30, true);
    assert_eq!(world.projectiles[0].aim, [275.963_226_294_768_16, 33.384_568_941_196_91, -27.914_408_950_650_948]);
    // The second of a unit's abilities in play overrides its fixed scatter; one fired ahead strays none.
    let (mut world, lancer, _) = facing(&database, false, "Lancer", 0.5, "Hulk", [300.0, 0.0, 0.0]);
    world.units[lancer].abilities[1].active = true;
    run(&mut world, &database, lancer, 20, false);
    let shot = &world.projectiles[0];
    assert_eq!(shot.offset, [-14.837_739_523_500_204, -21.354_160_942_137_24, 29.658_699_911_087_75]);
    let row = &world.shots[shot.row];
    assert_eq!([row.vx, row.vy, row.vz], [300.0, 0.0, 0.0]);
    let (mut world, prow, _) = facing(&database, false, "Prow", 0.5, "Hulk", [300.0, 0.0, 0.0]);
    run(&mut world, &database, prow, 20, false);
    let shot = &world.projectiles[0];
    let row = &world.shots[shot.row];
    assert_eq!(
        (shot.offset, [row.vx, row.vy, row.vz]),
        ([0.0; 3], [263.274_768_567_111_83, 143.827_661_581_260_9, 0.0])
    );
}

/// The cases of the reference's `tools/test-weapon-scatter.mjs` the test above leaves: a hardpoint's table that names
/// none of the target's categories, and a unit's own weapon with no table of its own, its one projectile's unread.
#[test]
fn a_shot_aims_true_where_no_table_names_the_targets_categories() {
    let database = database();
    let true_aims = |name: &str, own: bool| {
        let (mut world, shooter, _) = facing(&database, false, name, 0.0, "Hulk", [300.0, 0.0, 0.0]);
        run(&mut world, &database, shooter, 40, own);
        world.projectiles.iter().filter(|shot| (shot.aim, shot.offset) == ([300.0, 0.0, 0.0], [0.0; 3])).count()
    };
    assert_eq!([true_aims("Blind", false), true_aims("Steady", true)], [3, 2]);
}

#[test]
fn firing_shows_a_unit_that_reveals_it_and_a_mode_its_unit_and_its_bonus_hasten_a_hardpoint() {
    let database = database();
    let (mut world, revealer, _) = facing(&database, false, "Revealer", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    world.fog = true;
    run(&mut world, &database, revealer, 20, false);
    let spotted = &world.units[revealer].spotted;
    let shown: Vec<_> =
        spotted.iter().map(|seen| (seen.team, [seen.cell_x, seen.cell_y, seen.cells, seen.until])).collect();
    assert_eq!(shown, [(1, [0.0, 0.0, 0.0, 7.9])]);
    // A turbo halves the delay between pulses and the recharge; the unit's weapon delay and fire rate scale it.
    let (mut world, racer, _) = facing(&database, false, "Racer", 0.0, "Hulk", [300.0, 0.0, 0.0]);
    let unit = &mut world.units[racer];
    unit.abilities[0].active = true;
    (unit.mods.weapon_delay, unit.bonus.fire_rate) = (3.0, 4.0);
    let turns: Vec<usize> = run(&mut world, &database, racer, 40, false).into_iter().map(|(turn, _)| turn).collect();
    assert_eq!(turns, [8, 9, 10, 14, 15, 16, 20, 21, 22, 26, 27, 28, 32, 33, 34, 38, 39]);
    assert_eq!(waits(&world, racer), [-0.024_999_999_999_999_994, 1.0, 0.1, 1.4]);
}

#[test]
fn an_own_weapon_fires_on_the_energy_a_shot_costs_pays_none_for_a_shot_not_made_and_lets_a_pulse_go_untargeted() {
    let database = database();
    let (mut world, corvette, hulk) = facing(&database, false, "Corvette", 0.0, "Hulk", [200.0, 100.0, 0.0]);
    let energy = |world: &World, place: usize| world.units[place].energy.map_or(f64::NAN, |energy| energy.value);
    if let Some(energy) = &mut world.units[corvette].energy {
        energy.value = 20.0;
    }
    let turns: Vec<usize> = run(&mut world, &database, corvette, 30, true).into_iter().map(|(turn, _)| turn).collect();
    assert_eq!((turns, energy(&world, corvette)), (vec![9, 10], 0.0));
    // The pulse waiting on energy goes once there is no target to fire it at.
    world.units[hulk].dead = true;
    world.units[corvette].enemies.clear();
    world.time += 0.1;
    world.update_turret(&database, corvette, 0.1);
    let weapon = world.units[corvette].own_weapon().unwrap();
    assert_eq!([weapon.cooldown, weapon.pulses_left, weapon.pulse_timer], [1.0, 0.0, 0.1]);
    let (mut world, dynamo, _) = facing(&database, false, "Dynamo", 0.0, "Hulk", [200.0, 100.0, 0.0]);
    assert_eq!(run(&mut world, &database, dynamo, 30, true), []);
    let weapon = world.units[dynamo].own_weapon().unwrap();
    assert_eq!([energy(&world, dynamo), weapon.cooldown, weapon.pulses_left], [20.0, 0.799_999_999_999_999_3, 0.0]);
}

#[test]
fn an_own_weapon_fires_at_the_nearest_live_enemy_the_first_of_two_as_near() {
    let database = database();
    let (mut world, gunner, dead) = facing(&database, false, "Gunner", 0.0, "Hulk", [100.0, 0.0, 0.0]);
    let first = unit(&mut world, &database, "Hulk", 2, [0.0, 300.0, 0.0]);
    let second = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    world.units[dead].dead = true;
    let [dead, first, second] = [dead, first, second].map(|place| world.units[place].id);
    world.units[gunner].enemies = vec![dead, first, second];
    let fired = run(&mut world, &database, gunner, 30, true);
    assert!(fired.len() == 15 && fired.iter().all(|&(_, target)| target == first));
}

#[test]
fn lucky_and_ion_cannon_shots_launch_from_their_unit_the_lucky_multiplied() {
    let database = database();
    for (name, kind, damage, mult) in [("Lucky", "LUCKY_SHOT", 30.0, 3.0), ("Ion", "ION_CANNON_SHOT", 10.0, 1.0)] {
        let (mut world, shooter, hulk) = facing(&database, false, name, 0.0, "Hulk", [300.0, 0.0, 0.0]);
        world.units[shooter].z = 15.0;
        let (id, target) = (world.units[shooter].id, world.units[hulk].id);
        assert!(world.use_ability(&database, id, kind, true, Some(AbilityTarget::Unit(target))).is_ok());
        let [shot] = world.projectiles.as_slice() else { panic!("{name}: one shot") };
        assert_eq!((shot.start, shot.damage, shot.mult), ([0.0, 0.0, 15.0], damage, mult), "{name}");
    }
}
