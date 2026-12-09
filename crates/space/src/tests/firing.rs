//! Firing on a database built here: hardpoints' arcs, volleys, targets and the shots they launch, and a unit's own
//! weapon; every value expected is the reference's own `World`'s, its `canBear`, `updateWeapons` and `updateTurret`
//! run on the same units with the clock on a tenth of a second each turn.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

use tactical::Category;
use xml::Database;

use super::moving::{attack, unit};
use crate::{PlayerEntry, PlayerSetup, Setup, ShotKind, TeamSetup, World, can_bear};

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
<SpaceUnit Name="Thrower"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Stone</HardPoints></SpaceUnit>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Carrier"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Shield, HP_Engine</HardPoints></SpaceUnit>
<SpaceUnit Name="Interceptor"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Ship_Class>Fighter</Ship_Class></SpaceUnit>
<SpaceUnit Name="Corvette"><Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Energy_Capacity>25</Energy_Capacity>
<Projectile_Types>Charge</Projectile_Types><Projectile_Fire_Recharge_Seconds>1</Projectile_Fire_Recharge_Seconds>
<Projectile_Fire_Pulse_Count>3</Projectile_Fire_Pulse_Count><Targeting_Max_Attack_Distance>500</Targeting_Max_Attack_Distance></SpaceUnit>
<Projectile Name="Bolt"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage><Projectile_Category>LASER</Projectile_Category></Projectile>
<Projectile Name="Bomb"><Max_Speed>5</Max_Speed><Projectile_Category>BOMB</Projectile_Category><Projectile_Damage>0</Projectile_Damage>
<Projectile_Blast_Area_Damage>40</Projectile_Blast_Area_Damage><Projectile_Blast_Area_Range>50</Projectile_Blast_Area_Range></Projectile>
<Projectile Name="Missile"><Max_Speed>10</Max_Speed><Projectile_Category>MISSILE</Projectile_Category><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn>
<Projectile_Max_Scan_Range>300</Projectile_Max_Scan_Range></Projectile>
<Projectile Name="Rocket"><Max_Speed>15</Max_Speed><Projectile_Category>ROCKET</Projectile_Category>
<Projectile_Rocket_Straight_Distance>100</Projectile_Rocket_Straight_Distance></Projectile>
<Projectile Name="Stone"><Max_Speed>0</Max_Speed></Projectile>
<Projectile Name="Charge"><Max_Speed>30</Max_Speed><Projectile_Energy_Per_Shot>10</Projectile_Energy_Per_Shot></Projectile>
</Units>"#;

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
<Allow_Opportunity_Fire_When_Idle>No</Allow_Opportunity_Fire_When_Idle></HardPoint>
<HardPoint Name="HP_Slow"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Fire_Max_Recharge_Seconds>5</Fire_Max_Recharge_Seconds><Allow_Opportunity_Fire_When_Idle>No</Allow_Opportunity_Fire_When_Idle></HardPoint>
<HardPoint Name="HP_Busy"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>90</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Allow_Opportunity_Fire_When_Targeting>No</Allow_Opportunity_Fire_When_Targeting></HardPoint>
<HardPoint Name="HP_Manual"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Bolt</Fire_Projectile_Type>
<Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance><Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds>
<Requires_Manual_Target_Assignment>Yes</Requires_Manual_Target_Assignment></HardPoint>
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
<HardPoint Name="HP_Shield"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Is_Targetable>No</Is_Targetable></HardPoint>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type></HardPoint>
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

/// The Empire's players 1 and 3, the first human where asked, and the Rebels' player 2, the fog off.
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
        fired.extend(world.projectiles[before..].iter().map(|shot| (turn, shot.target)));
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
    let near_and_far = [[50.0, 0.0, 0.0], [510.0, 0.0, 0.0], [530.0, 0.0, 0.0]];
    assert_eq!(near_and_far.map(|at| bears(&mut world, front, at)), [false, true, false]);
    let up_and_down = [[300.0, 0.0, 100.0], [300.0, 0.0, 150.0], [300.0, 0.0, -100.0]];
    world.units[front].roll = 0.5;
    assert_eq!(up_and_down.map(|at| bears(&mut world, front, at)), [true, false, true]);
    (world.units[front].roll, world.units[front].pitch) = (0.0, 0.3);
    assert_eq!(up_and_down.map(|at| bears(&mut world, front, at)), [true, true, false]);
    (world.units[front].pitch, world.units[front].heading) = (0.0, 1.0);
    let turned = [[300.0, 0.0, 0.0], [libm::cos(1.0) * 300.0, libm::sin(1.0) * 300.0, 0.0]];
    assert_eq!(turned.map(|at| bears(&mut world, front, at)), [false, true]);
    // A turret turns as far as it may either way, whatever the height.
    let about = [[300.0, 290.0, 0.0], [300.0, 320.0, 0.0], [-300.0, 0.0, 0.0], [300.0, 0.0, 290.0]];
    assert_eq!(about.map(|at| bears(&mut world, turret, at)), [true, false, false, true]);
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
    // Each turn a shot is fired in, at the enemy ahead: another enemy behind is the one attacked, where one is.
    let volley = |name: &str, human: bool, ordered: bool| {
        let (mut world, shooter, hulk) = facing(&database, human, name, 0.0, "Hulk", [300.0, 0.0, 0.0]);
        let carrier = unit(&mut world, &database, "Carrier", 2, [-300.0, 0.0, 0.0]);
        let (hulk, carrier) = (world.units[hulk].id, world.units[carrier].id);
        world.units[shooter].enemies = vec![hulk, carrier];
        if ordered {
            world.set_order(shooter, attack(carrier), false);
            world.units[shooter].target = Some(carrier);
        }
        let fired = run(&mut world, &database, shooter, 40, false);
        assert!(fired.iter().all(|&(_, target)| target == hulk));
        fired.into_iter().map(|(turn, _)| turn).collect::<Vec<_>>()
    };
    let at_will = [8, 19, 30];
    // An AI's hardpoint that recharges within the cutoff fires whatever its rules; a player's, or one slower, not.
    assert_eq!(volley("Picky", false, false), at_will);
    assert_eq!(volley("Picky", true, false), []);
    assert_eq!(volley("Slow", false, false), []);
    // One kept from firing at will while it attacks, when the target attacked is out of its arc.
    assert_eq!(volley("Busy", false, true), at_will);
    assert_eq!(volley("Busy", true, true), []);
    assert_eq!(volley("Busy", true, false), at_will);
}

#[test]
fn manual_hardpoints_fire_only_where_set_and_let_go_of_what_a_player_set() {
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
fn an_own_weapon_fires_its_pulses_while_its_energy_lasts() {
    let database = database();
    let (mut world, corvette, hulk) = facing(&database, false, "Corvette", 0.0, "Hulk", [200.0, 100.0, 0.0]);
    let id = world.units[hulk].id;
    let unit = &world.units[corvette];
    let energy = |unit: &crate::Unit| unit.energy.map_or(f64::NAN, |energy| energy.value);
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
    assert_eq!((shot.category, shot.homing, row.kind), (Category::Bomb, false, ShotKind::General));
    assert_eq!([row.vx, row.vy, row.vz], [81.045_345_880_220_96, 126.220_647_721_184_48, 0.0]);
    assert_eq!((shot.start, shot.aim, shot.damage, row.reach), ([0.0; 3], [300.0, 0.0, 0.0], 40.0, 620.0));
    // One fired straight ahead goes the way its unit heads.
    let world = first_shots(&database, "Nose", 0.5, 0.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    assert_eq!((shot.category, shot.homing, row.kind, shot.damage), (Category::Laser, false, ShotKind::Plain, 10.0));
    assert_eq!([row.vx, row.vy, row.vz], [526.549_537_134_223_7, 287.655_323_162_521_8, 0.0]);
    // A missile homes on a point off its target's centre in the target's own frame, as far as its shooter scatters.
    let world = first_shots(&database, "Launcher", 0.0, 1.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    assert_eq!(
        (shot.category, shot.homing, row.kind, row.homing()),
        (Category::Missile, true, ShotKind::General, true)
    );
    assert_eq!([row.vx, row.vy, row.vz], [300.0, 0.0, 0.0]);
    assert_eq!(shot.offset, [-12.992_885_858_072_269, 0.473_912_446_123_323_5, 14.829_349_955_543_876]);
    assert_eq!([shot.damage, shot.turn, shot.scan], [5.0, FRAC_PI_2, 300.0]);
    // A rocket flies its path.
    let world = first_shots(&database, "Rocketeer", 0.0, 0.0);
    let (shot, row) = (&world.projectiles[0], &world.shots[world.projectiles[0].row]);
    assert_eq!(
        (shot.category, row.kind, shot.path.as_ref().map(tactical::Path::total)),
        (Category::Rocket, ShotKind::General, Some(300.0))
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
