//! Blasts on a database built here: falling off by tiers, coming late, hitting no more than their most, shared among
//! hardpoints, sparing a faction; ion stuns; a projectile set off where it heals; and the abilities that set blasts
//! off, fire at points or shoot shots down. Every value expected is the reference's own: its `World`'s `areaDamage`,
//! `detonate`, `updateWeapons` and `updateProjectiles` and `abilities.js`'s `useAbility` and `tickAbilities` run on
//! the same units, the clock on a tenth of a second each turn and what waits run as each turn begins.

use std::collections::BTreeMap;

use xml::Database;

use super::moving::unit;
use crate::blast::Blast;
use crate::{AbilityTarget, Hit, PlayerEntry, Refusal, Setup, TeamSetup, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<CategoryMask>Frigate</CategoryMask><Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living></SpaceUnit>
<SpaceUnit Name="Plain"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<CategoryMask>Fighter</CategoryMask><Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living></SpaceUnit>
<SpaceUnit Name="Plated"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
<HardPoints>HP_Plate, HP_Plate, HP_Fixture</HardPoints></SpaceUnit>
<SpaceUnit Name="Stunnable"><Behavior>STARSHIP_LOCOMOTOR, ION_STUN_EFFECT</Behavior><Tactical_Health>500</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>DEFEND</Type><Expiration_Seconds>20</Expiration_Seconds>
<Mod_Multiplier>SHIELD_MULTIPLIER, 2</Mod_Multiplier></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Ioner"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Ion</HardPoints></SpaceUnit>
<SpaceUnit Name="Burster"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Burst</HardPoints></SpaceUnit>
<SpaceUnit Name="Launcher"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Missile</HardPoints></SpaceUnit>
<SpaceUnit Name="Harmonic"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>HARMONIC_BOMB</Type>
<Spawned_Object_Type>Charge</Spawned_Object_Type></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Martyr"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>SELF_DESTRUCT</Type><Expiration_Seconds>1</Expiration_Seconds>
<Spawned_Object_Type>Charge</Spawned_Object_Type></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Clusterer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>CLUSTER_BOMB</Type>
<GUI_Activated_Ability_Name>Cluster_Spec</GUI_Activated_Ability_Name></Unit_Ability></Unit_Abilities_Data>
<Abilities SubObjectList="Yes"><Cluster_Bomb_Attack_Ability Name="Cluster_Spec"><Bomb_Type>Bomblet</Bomb_Type>
<Number_Of_Bombs>3</Number_Of_Bombs></Cluster_Bomb_Attack_Ability></Abilities></SpaceUnit>
<SpaceUnit Name="Barrager"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<HardPoints>HP_Ion, HP_Ion</HardPoints>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>BARRAGE</Type><Expiration_Seconds>2</Expiration_Seconds>
<Projectile_Types_Override>Bomblet</Projectile_Types_Override>
<Targeting_Fire_Inaccuracy_Fixed_Radius_Override>100</Targeting_Fire_Inaccuracy_Fixed_Radius_Override>
</Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Defender"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>LASER_DEFENSE</Type>
<GUI_Activated_Ability_Name>Defence_Spec</GUI_Activated_Ability_Name></Unit_Ability></Unit_Abilities_Data>
<Abilities SubObjectList="Yes"><Laser_Defense_Ability Name="Defence_Spec"><Protection_Radius>300</Protection_Radius>
<Recharge_Time_In_Secs>0.2</Recharge_Time_In_Secs><Projectile_Types_Targeted>missile</Projectile_Types_Targeted>
<Projectile_Dist_Travelled>50</Projectile_Dist_Travelled></Laser_Defense_Ability></Abilities></SpaceUnit>
<Projectile Name="Tiered"><Projectile_Blast_Area_Dropoff>Yes</Projectile_Blast_Area_Dropoff>
<Projectile_Blast_Area_Dropoff_Tiers>4</Projectile_Blast_Area_Dropoff_Tiers>
<Max_Secs_For_AE_Delayed_Damage>2</Max_Secs_For_AE_Delayed_Damage>
<Projectile_Blast_Area_Max_Victims>4</Projectile_Blast_Area_Max_Victims></Projectile>
<Projectile Name="Partisan"><Projectile_Blast_Area_Immune_Faction> rebel </Projectile_Blast_Area_Immune_Faction></Projectile>
<Projectile Name="Ion"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Ion_Stun_On_Detonation>Yes</Projectile_Ion_Stun_On_Detonation>
<Projectile_Ion_Stun_Duration>2</Projectile_Ion_Stun_Duration><Projectile_Ion_Stun_Stack_Duration>Yes</Projectile_Ion_Stun_Stack_Duration>
<Projectile_Ion_Stun_Speed_Reduction_Percent>0.5</Projectile_Ion_Stun_Speed_Reduction_Percent>
<Projectile_Ion_Stun_Shot_Rate_Reduction_Percent>0.25</Projectile_Ion_Stun_Shot_Rate_Reduction_Percent></Projectile>
<Projectile Name="Ion_Burst"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category><Projectile_Ion_Stun_On_Detonation>Yes</Projectile_Ion_Stun_On_Detonation>
<Projectile_Ion_Stun_Duration>3</Projectile_Ion_Stun_Duration><Projectile_Ion_Stun_Radius>1</Projectile_Ion_Stun_Radius>
<Projectile_Stun_Radius>300</Projectile_Stun_Radius><Projectile_Stun_Duration_Frames>30</Projectile_Stun_Duration_Frames></Projectile>
<Projectile Name="Medic"><Projectile_Blast_Area_Range>150</Projectile_Blast_Area_Range>
<Projectile_Blast_Area_Damage>30</Projectile_Blast_Area_Damage>
<Projectile_Instant_Heal_On_Detonation>Yes</Projectile_Instant_Heal_On_Detonation>
<Projectile_Instant_Heal_Radius>300</Projectile_Instant_Heal_Radius>
<Projectile_Instant_Heal_Health_Increase>25</Projectile_Instant_Heal_Health_Increase>
<Projectile_Instant_Heal_Targets_Category_Mask>Frigate | Corvette</Projectile_Instant_Heal_Targets_Category_Mask></Projectile>
<Projectile Name="Charge"><Projectile_Blast_Area_Range>200</Projectile_Blast_Area_Range>
<Projectile_Blast_Area_Damage>50</Projectile_Blast_Area_Damage></Projectile>
<Projectile Name="Bomblet"><Max_Speed>10</Max_Speed><Projectile_Category>BOMB</Projectile_Category>
<Projectile_Damage>20</Projectile_Damage><Projectile_Blast_Area_Range>80</Projectile_Blast_Area_Range></Projectile>
<Projectile Name="Missile"><Max_Speed>5</Max_Speed><Projectile_Category>MISSILE</Projectile_Category>
<Projectile_Damage>15</Projectile_Damage><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn></Projectile>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Plate"><Type>HARD_POINT_SHIELD_GENERATOR</Type><Health>50</Health></HardPoint>
<HardPoint Name="HP_Fixture"><Type>HARD_POINT_ENGINE</Type><Is_Destroyable>No</Is_Destroyable></HardPoint>
<HardPoint Name="HP_Ion"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Ion</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Burst"><Type>HARD_POINT_WEAPON_LASER</Type><Fire_Projectile_Type>Ion_Burst</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>600</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>5</Fire_Min_Recharge_Seconds></HardPoint>
<HardPoint Name="HP_Missile"><Type>HARD_POINT_WEAPON_MISSILE</Type><Fire_Projectile_Type>Missile</Fire_Projectile_Type>
<Is_Destroyable>No</Is_Destroyable><Fire_Cone_Width>360</Fire_Cone_Width><Fire_Range_Distance>800</Fire_Range_Distance>
<Fire_Min_Recharge_Seconds>1</Fire_Min_Recharge_Seconds></HardPoint>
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

/// A turn of a tenth of a second: the clock on, what waits and is due, each live unit's statuses and abilities, the
/// shooter's hardpoints where one is given, then the shots in flight.
fn turn(world: &mut World, database: &Database, shooter: Option<usize>) {
    world.time += 0.1;
    world.run_timers(database);
    for place in 0..world.units.len() {
        let unit = &world.units[place];
        if !unit.dead && (!unit.abilities.is_empty() || !unit.statuses.is_empty()) {
            world.tick_abilities(database, place, 0.1);
        }
    }
    if let Some(shooter) = shooter {
        world.update_weapons(database, shooter, 0.1);
    }
    world.update_projectiles(database, 0.1);
}

fn turns(world: &mut World, database: &Database, shooter: Option<usize>, count: usize) {
    for _ in 0..count {
        turn(world, database, shooter);
    }
}

/// The health of units, by their places.
fn health(world: &World, places: &[usize]) -> Vec<f64> {
    places.iter().map(|&place| world.units[place].health).collect()
}

/// A blast at a point on the ground of player 1's, of a projectile where named.
fn blast(database: &Database, x: f64, radius: f64, projectile: Option<&str>) -> Blast {
    Blast {
        at: [x, 0.0, 0.0],
        radius,
        amount: 40.0,
        damage_type: String::new(),
        owner: Some(1),
        shields: true,
        hull: true,
        projectile: projectile.map(|name| database.object_type(name).unwrap().place()),
        from: None,
        spared: None,
    }
}

/// Using an ability: nothing where it was used, else the reference's text for its refusal.
fn using(
    world: &mut World,
    database: &Database,
    place: usize,
    kind: &str,
    target: Option<AbilityTarget>,
) -> Option<String> {
    let id = world.units[place].id;
    world.use_ability(database, id, kind, true, target).err().map(Refusal::message)
}

/// Where each shot in flight is, its wait, and the point it was fired at.
fn shots(world: &World) -> Vec<([f64; 3], f64, Option<[f64; 3]>)> {
    let place = |shot: &crate::Shot| {
        let row = &world.shots[shot.row];
        ([row.x, row.y, row.z], shot.wait, shot.point)
    };
    world.projectiles.iter().map(place).collect()
}

#[test]
fn a_blast_falls_off_by_tiers_comes_late_by_distance_and_hits_no_more_than_its_most() {
    let database = database();
    let mut world = world(&database);
    let at = [215.0, 10.0, 60.0, 110.0, 170.0, 250.0].map(|x| unit(&mut world, &database, "Hulk", 2, [x, 0.0, 0.0]));
    world.area_damage(&database, &blast(&database, 0.0, 200.0, Some("Tiered")));
    // Only the one within its own hit radius of the blast is hit at once; the fifth within reach is not hit at all.
    assert_eq!(health(&world, &at), [100.0, 60.0, 100.0, 100.0, 100.0, 100.0]);
    let timers: Vec<f64> = world.timers.iter().map(|timer| timer.at).collect();
    assert_eq!(timers, [1.95, 0.4, 0.9]);
    world.time += 2.0;
    world.run_timers(&database);
    assert_eq!(health(&world, &at), [84.0, 60.0, 60.0, 68.0, 100.0, 100.0]);
}

#[test]
fn a_blast_on_a_unit_whose_hardpoints_fall_is_shared_among_them_but_the_one_struck() {
    let database = database();
    let mut world = world(&database);
    let plated = unit(&mut world, &database, "Plated", 2, [0.0; 3]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [120.0, 0.0, 0.0]);
    let parts = |world: &World| world.units[plated].hardpoints.iter().map(|hardpoint| hardpoint.health).collect();
    // Until models come, a hardpoint has no part of the hull of its own, so what each takes falls on the hull.
    world.area_damage(&database, &blast(&database, 100.0, 150.0, None));
    assert_eq!((parts(&world), health(&world, &[plated, hulk])), (vec![50.0, 50.0, 100.0], vec![60.0, 60.0]));
    let spared = Blast { spared: Some((plated, Some(0))), ..blast(&database, 100.0, 150.0, None) };
    world.area_damage(&database, &spared);
    assert_eq!((parts(&world), health(&world, &[plated])), (vec![50.0, 50.0, 100.0], vec![20.0]));
    let spared = Blast { spared: Some((hulk, None)), ..blast(&database, 100.0, 150.0, None) };
    world.area_damage(&database, &spared);
    assert_eq!(health(&world, &[hulk]), [20.0]);
}

#[test]
fn a_blast_whose_projectile_names_a_faction_spares_it_alone() {
    let database = database();
    let mut world = world(&database);
    let units = [(1, 10.0), (3, 20.0), (2, 30.0), (-1, 40.0)]
        .map(|(player, x)| unit(&mut world, &database, "Hulk", player, [x, 0.0, 0.0]));
    world.area_damage(&database, &blast(&database, 0.0, 200.0, Some("Partisan")));
    assert_eq!(health(&world, &units), [60.0, 60.0, 100.0, 60.0]);
}

#[test]
fn ion_shots_stun_stacking_and_switch_a_defence_off_and_hold_it_off() {
    let database = database();
    let mut world = world(&database);
    let ioner = unit(&mut world, &database, "Ioner", 1, [0.0; 3]);
    let stunned = unit(&mut world, &database, "Stunnable", 2, [300.0, 0.0, 0.0]);
    world.units[ioner].enemies = vec![world.units[stunned].id];
    assert_eq!(using(&mut world, &database, stunned, "DEFEND", None), None);
    let mut struck = Vec::new();
    for count in 1..=40 {
        let before = world.units[stunned].health;
        turn(&mut world, &database, Some(ioner));
        let unit = &world.units[stunned];
        if unit.health != before {
            let statuses: Vec<_> = unit
                .statuses
                .iter()
                .map(|status| (status.kind, status.until, status.speed, status.weapon_delay))
                .collect();
            struck.push((count, world.time, unit.ion_until, statuses, unit.abilities[0].active));
        }
        if struck.len() == 2 {
            break;
        }
    }
    let stun = |until| vec![("ION", until, 0.5, 1.333_333_333_333_333_3)];
    let expected = [
        (13, 1.3, 3.3, stun(3.3), false),
        // The second stacks on the first.
        (24, 2.400_000_000_000_001, 5.3, stun(5.3), false),
    ];
    assert_eq!(struck, expected);
    assert_eq!(using(&mut world, &database, stunned, "DEFEND", None).as_deref(), Some("Disabled by an ion stun"));
}

#[test]
fn an_ion_burst_stuns_the_enemies_about_where_it_hits_that_ions_can_stun() {
    let database = database();
    let mut world = world(&database);
    let burster = unit(&mut world, &database, "Burster", 1, [0.0; 3]);
    let hit = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let near = unit(&mut world, &database, "Stunnable", 2, [400.0, 100.0, 0.0]);
    let far = unit(&mut world, &database, "Stunnable", 2, [700.0, 0.0, 0.0]);
    let ally = unit(&mut world, &database, "Stunnable", 3, [300.0, 50.0, 0.0]);
    world.units[burster].enemies = vec![world.units[hit].id];
    let mut count = 0;
    while world.projectiles.is_empty() && count < 60 {
        count += 1;
        turn(&mut world, &database, Some(burster));
    }
    while !world.projectiles.is_empty() && count < 120 {
        count += 1;
        turn(&mut world, &database, None);
    }
    let stuns = [near, far, ally].map(|place| world.units[place].ion_until);
    assert_eq!((count, world.units[hit].health, stuns), (47, 90.0, [7.699_999_999_999_999, 0.0, 0.0]));
}

#[test]
fn a_projectile_set_off_where_it_heals_mends_its_owners_units_of_the_categories_named_within_reach() {
    let database = database();
    let mut world = world(&database);
    let frigate = unit(&mut world, &database, "Hulk", 3, [100.0, 0.0, 0.0]);
    let fighter = unit(&mut world, &database, "Plain", 1, [120.0, 0.0, 0.0]);
    let enemy = unit(&mut world, &database, "Hulk", 2, [50.0, 0.0, 0.0]);
    let far = unit(&mut world, &database, "Hulk", 1, [400.0, 0.0, 0.0]);
    for place in [frigate, fighter, far] {
        world.damage(&database, world.units[place].id, 50.0, &Hit::default());
    }
    let medic = database.object_type("Medic").unwrap();
    world.detonate(&database, &medic, Some(1), [0.0; 3], 1.0);
    assert_eq!(health(&world, &[frigate, fighter, enemy, far]), [75.0, 50.0, 70.0, 50.0]);
}

#[test]
fn a_harmonic_bomb_counts_down_then_goes_off_where_its_unit_stood() {
    let database = database();
    let mut world = world(&database);
    let bomber = unit(&mut world, &database, "Harmonic", 1, [0.0; 3]);
    let enemy = unit(&mut world, &database, "Hulk", 2, [150.0, 0.0, 0.0]);
    assert_eq!(using(&mut world, &database, bomber, "HARMONIC_BOMB", None), None);
    assert_eq!(world.timers.iter().map(|timer| timer.at).collect::<Vec<_>>(), [1.5]);
    world.units[bomber].x = 1000.0;
    turns(&mut world, &database, None, 14);
    assert_eq!((world.units[enemy].health, world.timers.len()), (100.0, 1));
    turn(&mut world, &database, None);
    assert_eq!((world.units[enemy].health, world.timers.len()), (50.0, 0));
}

#[test]
fn a_self_destruct_kills_its_unit_once_its_time_is_up_and_sets_off_its_charge() {
    let database = database();
    let mut world = world(&database);
    let martyr = unit(&mut world, &database, "Martyr", 1, [0.0; 3]);
    let enemy = unit(&mut world, &database, "Hulk", 2, [150.0, 0.0, 0.0]);
    let ally = unit(&mut world, &database, "Hulk", 3, [100.0, 0.0, 0.0]);
    assert_eq!(using(&mut world, &database, martyr, "SELF_DESTRUCT", None), None);
    turns(&mut world, &database, None, 10);
    // Ten tenths of a second leave a little of the second over.
    let timer = world.units[martyr].abilities[0].timer;
    assert_eq!(
        (world.units[martyr].dead, world.units[enemy].health, timer),
        (false, 100.0, 1.387_778_780_781_445_7e-16)
    );
    turn(&mut world, &database, None);
    assert_eq!((world.units[martyr].dead, world.units[enemy].health, world.units[ally].health), (true, 50.0, 100.0));
}

#[test]
fn a_cluster_bomb_throws_its_bombs_about_the_point_one_after_another() {
    let database = database();
    let mut world = world(&database);
    let clusterer = unit(&mut world, &database, "Clusterer", 1, [0.0; 3]);
    let enemy = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let point = Some(AbilityTarget::Point { x: 300.0, y: 0.0 });
    assert_eq!(using(&mut world, &database, clusterer, "CLUSTER_BOMB", point), None);
    let expected = [
        ([0.0, 0.0, 10.0], 0.0, Some([265.382_628_365_221_76, 88.834_138_585_541_54, 0.0])),
        ([0.0, 0.0, 10.0], 0.08, Some([316.839_636_479_995_14, 157.735_956_541_627_1, 0.0])),
        ([0.0, 0.0, 10.0], 0.16, Some([326.058_592_730_165_1, 65.831_076_009_195_84, 0.0])),
    ];
    assert_eq!(shots(&world), expected);
    turns(&mut world, &database, None, 40);
    assert_eq!((world.projectiles.len(), world.units[enemy].health), (0, 60.0));
}

#[test]
fn a_barrage_fires_from_its_units_guns_at_points_about_its_target_as_it_runs() {
    let database = database();
    let mut world = world(&database);
    let barrager = unit(&mut world, &database, "Barrager", 1, [0.0; 3]);
    let enemy = unit(&mut world, &database, "Hulk", 2, [400.0, 0.0, 0.0]);
    let point = Some(AbilityTarget::Point { x: 400.0, y: 0.0 });
    assert_eq!(using(&mut world, &database, barrager, "BARRAGE", point), None);
    turns(&mut world, &database, None, 10);
    let expected = [
        (
            [209.433_835_104_543_56, -15.410_019_902_740_231, 0.0],
            0.0,
            Some([429.985_842_886_969_5, -31.638_108_491_291_167, 0.0]),
        ),
        (
            [116.690_763_165_229_06, 27.986_886_070_379_91, 0.0],
            0.0,
            Some([407.499_230_708_922, 97.733_824_291_384_51, 0.0]),
        ),
        (
            [29.999_981_820_054_217, 0.033_027_207_216_597_32, 0.0],
            0.0,
            Some([314.104_683_989_246_5, 0.345_800_225_748_200_63, 0.0]),
        ),
    ];
    assert_eq!(shots(&world), expected);
    turns(&mut world, &database, None, 30);
    let over = (world.projectiles.len(), world.units[enemy].health, world.units[barrager].abilities[0].active);
    assert_eq!(over, (0, 0.0, false));
}

#[test]
fn a_laser_defence_shoots_down_an_enemy_missile_once_it_has_flown_far_enough_within_its_reach() {
    let database = database();
    let mut world = world(&database);
    let defender = unit(&mut world, &database, "Defender", 1, [0.0; 3]);
    let launcher = unit(&mut world, &database, "Launcher", 2, [500.0, 0.0, 0.0]);
    world.units[launcher].enemies = vec![world.units[defender].id];
    assert_eq!(using(&mut world, &database, defender, "LASER_DEFENSE", None), None);
    let mut seen = Vec::new();
    for count in 1..=40 {
        let before = world.projectiles.len();
        turn(&mut world, &database, Some(launcher));
        if world.projectiles.len() != before {
            seen.push((count, world.projectiles.len()));
        }
    }
    let expected = [(4, 1), (15, 2), (18, 1), (26, 2), (30, 1), (37, 2), (40, 1)];
    assert_eq!((seen.as_slice(), world.units[defender].health), (expected.as_slice(), 100.0));
}
