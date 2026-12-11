//! Units out in hyperspace left out where the battle looks for units, from the faults the comparison could not reach:
//! the scans and the enemies gathered as a step begins, blasts, heals and ion stuns, the units a ship starts with set
//! down, hunts, homing shots seeking, what squadrons pick, what shots strike, and what fighters and ships steer round.
//! Every value expected is the reference's own: its `World`'s `scan` with `ScanAhead`, `updateSome`, `areaDamage`,
//! `detonate`, `updateWeapons`, `updateProjectiles`, `updateGarrison`, `updateShip`, `seekTarget`, `squadPick` and
//! `updateBegin` on the same units.

use std::collections::BTreeMap;

use xml::Database;

use crate::arrivals::{jumping, unit, world};
use space::{Blast, Order, OrderKind, Standing, World};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Hulk"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Space_Layer>Frigate</Space_Layer>
<Tactical_Health>100</Tactical_Health><Max_Speed>4</Max_Speed><Custom_Hard_XExtent>50</Custom_Hard_XExtent>
<Custom_Hard_YExtent>50</Custom_Hard_YExtent><Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living>
</SpaceUnit>
<SpaceUnit Name="Stunnable"><Behavior>STARSHIP_LOCOMOTOR, ION_STUN_EFFECT</Behavior>
<Tactical_Health>500</Tactical_Health><Collidable_By_Projectile_Living>Yes</Collidable_By_Projectile_Living></SpaceUnit>
<SpaceUnit Name="Gunner"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>300</Tactical_Health>
<Projectile_Types>Bolt</Projectile_Types><Targeting_Max_Attack_Distance>800</Targeting_Max_Attack_Distance></SpaceUnit>
<SpaceUnit Name="Hunter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>HUNT</Type></Unit_Ability></Unit_Abilities_Data>
</SpaceUnit>
<SpaceUnit Name="Ioner"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Ion</HardPoints></SpaceUnit>
<SpaceUnit Name="Burster"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Burst</HardPoints></SpaceUnit>
<SpaceUnit Name="Launcher"><Behavior>STARSHIP_LOCOMOTOR</Behavior><HardPoints>HP_Missile</HardPoints></SpaceUnit>
<SpaceUnit Name="Carrier"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Custom_Hard_XExtent>100</Custom_Hard_XExtent>
<Custom_Hard_YExtent>60</Custom_Hard_YExtent><Starting_Spawned_Units_Tech_1>Hulk, 1</Starting_Spawned_Units_Tech_1>
<Spawned_Squadron_Location_Bones>Bay</Spawned_Squadron_Location_Bones>
<Spawned_Squadron_Location_Flyout_Distances>400</Spawned_Squadron_Location_Flyout_Distances></SpaceUnit>
<SpaceUnit Name="Gun"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed>
<Targeting_Max_Attack_Distance>300</Targeting_Max_Attack_Distance><Projectile_Types>Bolt</Projectile_Types></SpaceUnit>
<Squadron Name="Gun_Squadron"><Squadron_Units>Gun</Squadron_Units><Idle_Chase_Range>500</Idle_Chase_Range></Squadron>
<Projectile Name="Bolt"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category></Projectile>
<Projectile Name="Few"><Projectile_Blast_Area_Max_Victims>1</Projectile_Blast_Area_Max_Victims></Projectile>
<Projectile Name="Balm"><Projectile_Instant_Heal_On_Detonation>Yes</Projectile_Instant_Heal_On_Detonation>
<Projectile_Instant_Heal_Radius>300</Projectile_Instant_Heal_Radius>
<Projectile_Instant_Heal_Health_Increase>25</Projectile_Instant_Heal_Health_Increase></Projectile>
<Projectile Name="Ion"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category>
<Projectile_Ion_Stun_On_Detonation>Yes</Projectile_Ion_Stun_On_Detonation>
<Projectile_Ion_Stun_Duration>2</Projectile_Ion_Stun_Duration></Projectile>
<Projectile Name="Ion_Burst"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage>
<Projectile_Category>LASER</Projectile_Category>
<Projectile_Ion_Stun_On_Detonation>Yes</Projectile_Ion_Stun_On_Detonation>
<Projectile_Ion_Stun_Duration>3</Projectile_Ion_Stun_Duration><Projectile_Ion_Stun_Radius>1</Projectile_Ion_Stun_Radius>
<Projectile_Stun_Radius>300</Projectile_Stun_Radius>
<Projectile_Stun_Duration_Frames>30</Projectile_Stun_Duration_Frames></Projectile>
<Projectile Name="Missile"><Max_Speed>5</Max_Speed><Projectile_Category>MISSILE</Projectile_Category>
<Projectile_Damage>15</Projectile_Damage><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn></Projectile>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints>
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

/// A unit of a player jumping in, its jumps held, put where given and seen by both teams, by its place: out in
/// hyperspace, not yet shown.
fn held(world: &mut World, database: &Database, name: &str, player: i32, [x, y]: [f64; 2]) -> usize {
    let id = jumping(world, database, name, player, [x, y, 0.0]);
    world.hold_hyperspace = true;
    let place = world.place_of(id).unwrap();
    let unit = &mut world.units[place];
    (unit.x, unit.y, unit.z, unit.seen_by) = (x, y, 0.0, 3);
    place
}

/// A turn of a tenth of a second as the blast tests take it: the clock on, what waits and is due, the shooter's
/// hardpoints where one is given, then the shots in flight.
fn fire(world: &mut World, database: &Database, shooter: Option<usize>) {
    world.time += 0.1;
    world.run_timers(database);
    if let Some(shooter) = shooter {
        world.update_weapons(database, shooter, 0.1);
    }
    world.update_projectiles(database, 0.1);
}

fn ids(world: &World, places: &[usize]) -> Vec<u32> {
    places.iter().map(|&place| world.units[place].id).collect()
}

#[test]
fn a_ship_that_shows_while_it_jumps_lists_those_near_it_as_it_scans_not_those_gathered_as_the_step_began() {
    let database = database();
    let mut world = world(&database);
    let gunner = held(&mut world, &database, "Gunner", 1, [0.0, 0.0]);
    if let Some(jump) = &mut world.units[gunner].hyper {
        jump.shown = true;
    }
    // Gathered as the step begins it would be listed: closed to fire, the scan near it passes it over.
    let closed = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    world.units[closed].no_opportunity = true;
    world.units[gunner].scan_timer = 0.05;
    world.update_sight(&database);
    world.begin_turns(&database, 0.1);
    world.time += 0.1;
    world.update_units(&database, 0.1);
    let unit = &world.units[gunner];
    assert_eq!((unit.enemies.clone(), unit.target, unit.scan_timer), (vec![], None, 0.462_905_651_191_249_5));
}

#[test]
fn a_scan_passes_over_one_gathered_as_the_step_began_that_has_since_gone_into_hyperspace() {
    let database = database();
    let mut world = world(&database);
    let gunner = unit(&mut world, &database, "Gunner", 1, [0.0; 3]);
    let foe = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let near = unit(&mut world, &database, "Hulk", 2, [0.0, 300.0, 0.0]);
    world.units[gunner].scan_timer = 0.05;
    world.update_sight(&database);
    world.begin_turns(&database, 0.1);
    world.start_hyperspace(&database, world.units[foe].id);
    world.scan(&database, gunner);
    assert_eq!(world.units[gunner].enemies, ids(&world, &[near]));
}

#[test]
fn a_scan_neither_lists_nor_keeps_a_target_out_in_hyperspace() {
    let database = database();
    let mut world = world(&database);
    let gunner = unit(&mut world, &database, "Gunner", 1, [0.0; 3]);
    let out = held(&mut world, &database, "Hulk", 2, [300.0, 0.0]);
    world.units[gunner].target = Some(world.units[out].id);
    world.scan(&database, gunner);
    let unit = &world.units[gunner];
    assert_eq!((unit.enemies.clone(), unit.target), (vec![], None));
}

#[test]
fn a_blast_counts_none_out_in_hyperspace_among_the_most_it_hits() {
    let database = database();
    let mut world = world(&database);
    let out = held(&mut world, &database, "Hulk", 2, [10.0, 0.0]);
    let hulk = unit(&mut world, &database, "Hulk", 2, [20.0, 0.0, 0.0]);
    let blast = Blast {
        at: [0.0; 3],
        radius: 100.0,
        amount: 40.0,
        damage_type: String::new(),
        owner: Some(1),
        shields: true,
        hull: true,
        projectile: Some(database.object_type("Few").unwrap().place()),
        from: None,
        spared: None,
    };
    world.area_damage(&database, &blast);
    assert_eq!([world.units[out].health, world.units[hulk].health], [100.0, 60.0]);
}

#[test]
fn a_projectile_set_off_heals_none_of_its_owners_units_still_jumping_in() {
    let database = database();
    let mut world = world(&database);
    let jumper = held(&mut world, &database, "Hulk", 1, [50.0, 0.0]);
    let near = unit(&mut world, &database, "Hulk", 1, [60.0, 0.0, 0.0]);
    world.units[jumper].health = 50.0;
    world.units[near].health = 50.0;
    world.detonate(&database, &database.object_type("Balm").unwrap(), Some(1), [0.0; 3], 1.0);
    assert_eq!([world.units[jumper].health, world.units[near].health], [50.0, 75.0]);
}

#[test]
fn an_ion_burst_stuns_none_still_jumping_in_about_where_it_strikes() {
    let database = database();
    let mut world = world(&database);
    let burster = unit(&mut world, &database, "Burster", 1, [0.0; 3]);
    let hit = unit(&mut world, &database, "Hulk", 2, [300.0, 0.0, 0.0]);
    let out = held(&mut world, &database, "Stunnable", 2, [300.0, 100.0]);
    let shown = held(&mut world, &database, "Stunnable", 2, [300.0, -100.0]);
    if let Some(jump) = &mut world.units[shown].hyper {
        jump.shown = true;
    }
    let landed = unit(&mut world, &database, "Stunnable", 2, [350.0, 0.0, 0.0]);
    world.units[burster].enemies = vec![world.units[hit].id];
    let mut count = 0;
    while world.units[hit].health == 100.0 && count < 60 {
        count += 1;
        fire(&mut world, &database, Some(burster));
    }
    let stuns = [out, shown, landed].map(|place| (world.units[place].ion_until, world.units[place].statuses.len()));
    assert_eq!((count, stuns), (47, [(0.0, 0), (0.0, 0), (7.699_999_999_999_999, 1)]));
}

#[test]
fn a_shot_flies_through_one_still_out_in_hyperspace_to_what_it_was_fired_at() {
    let database = database();
    let mut world = world(&database);
    let ioner = unit(&mut world, &database, "Ioner", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Stunnable", 2, [300.0, 0.0, 0.0]);
    let out = held(&mut world, &database, "Hulk", 2, [150.0, 0.0]);
    world.units[ioner].enemies = vec![world.units[target].id];
    for _ in 0..20 {
        fire(&mut world, &database, Some(ioner));
    }
    let hit = &world.units[target];
    assert_eq!((hit.health, hit.ion_until, world.units[out].health), (490.0, 3.3, 100.0));
}

#[test]
fn a_homing_shot_gives_up_a_target_gone_into_hyperspace() {
    let database = database();
    let mut world = world(&database);
    let launcher = unit(&mut world, &database, "Launcher", 1, [0.0; 3]);
    let target = unit(&mut world, &database, "Hulk", 2, [400.0, 0.0, 0.0]);
    let id = world.units[target].id;
    world.units[launcher].enemies = vec![id];
    let mut count = 0;
    while world.projectiles.is_empty() && count < 60 {
        count += 1;
        fire(&mut world, &database, Some(launcher));
    }
    assert_eq!((count, world.projectiles[0].target), (9, Some(id)));
    world.start_hyperspace(&database, id);
    fire(&mut world, &database, None);
    assert_eq!(world.projectiles.iter().map(|shot| shot.target).collect::<Vec<_>>(), vec![None]);
}

#[test]
fn what_a_ship_starts_with_is_set_down_where_one_still_jumping_in_stands() {
    let database = database();
    let mut world = world(&database);
    let carrier = unit(&mut world, &database, "Carrier", 1, [0.0; 3]);
    held(&mut world, &database, "Hulk", 1, [400.0, 0.0]);
    world.update_garrison(&database, carrier, 0.1, false);
    let made = world.units.last().unwrap();
    assert_eq!((world.units.len(), [made.x, made.y]), (3, [400.0, 0.0]));
}

#[test]
fn a_hunt_goes_for_the_nearest_enemy_seen_out_of_hyperspace() {
    let database = database();
    let mut world = world(&database);
    let hunter = unit(&mut world, &database, "Hunter", 1, [0.0; 3]);
    held(&mut world, &database, "Hulk", 2, [100.0, 0.0]);
    let prey = unit(&mut world, &database, "Hulk", 2, [500.0, 0.0, 0.0]);
    world.units[prey].seen_by = 3;
    world.use_ability(&database, world.units[hunter].id, "HUNT", true, None).unwrap();
    world.time += 0.1;
    world.file_solids(&database);
    world.update_ship(&database, hunter, 0.1);
    let order = world.units[hunter].order;
    assert_eq!((order.kind, order.target, order.hunt), (OrderKind::Attack, Some(world.units[prey].id), true));
}

#[test]
fn a_homing_shot_seeks_the_nearest_enemy_out_of_hyperspace() {
    let database = database();
    let mut world = world(&database);
    held(&mut world, &database, "Hulk", 2, [100.0, 0.0]);
    let far = unit(&mut world, &database, "Hulk", 2, [500.0, 0.0, 0.0]);
    assert_eq!(world.seek_target(&database, [0.0; 3], 1000.0, Some(0)), Some(far));
}

#[test]
fn a_squadron_picks_nothing_still_out_in_hyperspace() {
    let database = database();
    let mut world = world(&database);
    let id = world.spawn(&database, &database.object_type("Gun_Squadron").unwrap(), 1, [0.0; 3]).unwrap();
    let squad = world.squad_place(id).unwrap();
    let first = world.place_of(world.squads[squad].fighters[0]).unwrap();
    let lead = &mut world.units[first];
    (lead.x, lead.y, lead.z, lead.heading, lead.pitch, lead.speed) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    world.set_squad_order(squad, Order::of(OrderKind::Idle), false);
    world.squads[squad].alone = true;
    world.squads[squad].plan.home = Some([0.0; 2]);
    held(&mut world, &database, "Hulk", 2, [100.0, 0.0]);
    let picked = world.squad_pick(&database, squad, first, None, None);
    assert_eq!((picked, world.squads[squad].plan.fire_target), (None, None));
}

#[test]
fn fighters_steer_round_and_ships_go_round_none_out_in_hyperspace() {
    let database = database();
    let mut world = world(&database);
    let landed = unit(&mut world, &database, "Hulk", 1, [0.0; 3]);
    held(&mut world, &database, "Hulk", 2, [300.0, 0.0]);
    world.begin_turns(&database, 0.1);
    assert_eq!((world.obstacles.clone(), world.solid.clone()), (vec![landed], vec![Standing::At(landed)]));
}
