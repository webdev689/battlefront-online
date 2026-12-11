//! Asteroid fields, nebulae and ion storms on a space world built here (`sim.js`'s `addField`, `updateFields`,
//! `inIonStorm`, `hazardous`, `inHazard` and `clearOf`, and `abilities.js`'s refusals): the field a type makes, a
//! unit's turns among them, a nebula's hold on abilities, an ion storm's on shields, asteroids striking ships that
//! move, and where a unit stands clear of the fields that harm it. Every value expected is the reference's own, on the
//! same units.

use std::collections::BTreeMap;

use space::{Hit, MoveOptions, OrderKind, PlayerEntry, Refusal, Setup, TeamSetup, Unit, World, field_of};
use xml::Database;

const UNITS: &str = r#"
<SpaceProp Name="Rocks"><Is_Asteroid_Field>Yes</Is_Asteroid_Field><Space_Obstacle_Radius>500</Space_Obstacle_Radius>
</SpaceProp>
<SpaceProp Name="Cloud"><Is_Nebula>Yes</Is_Nebula><Space_Obstacle_Radius>400</Space_Obstacle_Radius></SpaceProp>
<SpaceProp Name="Storm"><Is_Ion_Storm>Yes</Is_Ion_Storm><Space_Obstacle_Radius>400</Space_Obstacle_Radius></SpaceProp>
<SpaceProp Name="Mixed"><Is_Ion_Storm>Yes</Is_Ion_Storm><Is_Nebula>true</Is_Nebula>
<Is_Asteroid_Field>No</Is_Asteroid_Field><Space_Obstacle_Radius>300</Space_Obstacle_Radius></SpaceProp>
<SpaceProp Name="Plain"><Space_Obstacle_Radius>300</Space_Obstacle_Radius></SpaceProp>
<SpaceProp Name="Flat"><Is_Nebula>Yes</Is_Nebula><Space_Obstacle_Radius>0</Space_Obstacle_Radius></SpaceProp>
<SpaceUnit Name="Hauler"><Behavior>STARSHIP_LOCOMOTOR, ASTEROID_FIELD_DAMAGE</Behavior>
<Space_Layer>Frigate</Space_Layer><Tactical_Health>1000</Tactical_Health><Max_Speed>2</Max_Speed></SpaceUnit>
<SpaceUnit Name="Drifter"><Behavior>STARSHIP_LOCOMOTOR, ASTEROID_FIELD_DAMAGE</Behavior>
<Tactical_Health>1000</Tactical_Health><Max_Speed>2</Max_Speed></SpaceUnit>
<SpaceUnit Name="Destroyer"><Behavior>STARSHIP_LOCOMOTOR, ASTEROID_FIELD_DAMAGE</Behavior>
<Space_Layer>Capital</Space_Layer><Tactical_Health>1000</Tactical_Health>
<HardPoints>HP_Plate, HP_Core, HP_Plate</HardPoints>
</SpaceUnit>
<SpaceUnit Name="Brittle"><Behavior>STARSHIP_LOCOMOTOR, ASTEROID_FIELD_DAMAGE</Behavior>
<Space_Layer>Frigate</Space_Layer><Tactical_Health>1000</Tactical_Health><HardPoints>HP_Thin</HardPoints></SpaceUnit>
<SpaceUnit Name="Hunter"><Behavior>STARSHIP_LOCOMOTOR, ASTEROID_FIELD_DAMAGE</Behavior>
<Space_Layer>Frigate</Space_Layer><Tactical_Health>1000</Tactical_Health><Max_Speed>2</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>HUNT</Type></Unit_Ability></Unit_Abilities_Data>
</SpaceUnit>
<SpaceUnit Name="Keeper"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
<Unit_Abilities_Data SubObjectList="Yes">
  <Unit_Ability><Type>HUNT</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>LURE</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>LUCKY_SHOT</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>DEPLOY_TROOPERS</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>DEPLOY_STORMTROOPERS</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>SELF_DESTRUCT</Type><Expiration_Seconds>10</Expiration_Seconds></Unit_Ability>
  <Unit_Ability><Type>SPRINT</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>ION_CANNON_SHOT</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>SPOILER_LOCK</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>MAXIMUM_FIREPOWER</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>MAX_FIREPOWER</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>STIM_PACK</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
  <Unit_Ability><Type>TURBO</Type><Mod_Multiplier>SPEED_MULTIPLIER, 1</Mod_Multiplier></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Guard">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Shield_Points>200</Shield_Points><Shield_Refresh_Rate>20</Shield_Refresh_Rate>
  <Unit_Abilities_Data SubObjectList="Yes">
    <Unit_Ability><Type>TURBO</Type><Mod_Multiplier>SPEED_MULTIPLIER, 2</Mod_Multiplier></Unit_Ability>
    <Unit_Ability><Type>SPRINT</Type><Mod_Multiplier>SPEED_MULTIPLIER, 2</Mod_Multiplier></Unit_Ability>
    <Unit_Ability><Type>DEFEND</Type><Mod_Multiplier>TAKE_DAMAGE_MULTIPLIER, 0.5</Mod_Multiplier></Unit_Ability>
  </Unit_Abilities_Data>
</SpaceUnit>
"#;

const HARDPOINTS: &str = r#"<HardPoints>
<HardPoint Name="HP_Plate"><Type>HARD_POINT_ARMOR</Type><Health>300</Health>
<Collision_Mesh>Plate</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Core"><Type>HARD_POINT_ARMOR</Type><Health>300</Health><Is_Destroyable>No</Is_Destroyable>
<Collision_Mesh>Core</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Thin"><Type>HARD_POINT_ARMOR</Type><Health>20</Health>
<Collision_Mesh>Thin</Collision_Mesh></HardPoint>
</HardPoints>"#;

fn database(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{UNITS}</Units>")),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("HardPoints.xml", HARDPOINTS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The Empire's player 1 and the Rebels' player 2, with the fields given by type, place and scale.
fn world(database: &Database, fields: &[(&str, [f64; 2], f64)]) -> World {
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let field = |&(name, [x, y], scale): &(&str, [f64; 2], f64)| field_of(&database.object_type(name)?, x, y, scale);
    let setup = Setup {
        seed: 7,
        min: [-4000.0; 2],
        max: [4000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1)],
        fields: fields.iter().filter_map(field).collect(),
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32, [x, y]: [f64; 2]) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, [x, y, 0.0]).unwrap()
}

/// Turns of the units, each of a step's length.
fn turn(world: &mut World, database: &Database, step: f64, times: usize) {
    for _ in 0..times {
        world.time += step;
        world.update_units(database, step);
    }
}

fn unit(world: &World, id: u32) -> &Unit {
    world.unit(id).unwrap()
}

fn unit_mut(world: &mut World, id: u32) -> &mut Unit {
    let place = world.place_of(id).unwrap();
    &mut world.units[place]
}

/// Why using an ability was refused, in the reference's words; empty where it was used.
fn using(world: &mut World, database: &Database, unit: u32, kind: &str, on: bool) -> String {
    world.use_ability(database, unit, kind, on, None).err().map_or_else(String::new, Refusal::message)
}

/// A field's place, reach and kinds: asteroids, nebula, ion storm.
fn made(database: &Database, name: &str, scale: f64) -> Option<([f64; 3], [bool; 3])> {
    let field = field_of(&database.object_type(name).unwrap(), 10.0, -20.0, scale)?;
    Some(([field.x, field.y, field.radius], [field.asteroid, field.nebula, field.ion]))
}

#[test]
fn a_type_makes_a_field_of_its_kinds_reaching_its_radius_by_the_scale() {
    let database = database("");
    assert_eq!(made(&database, "Rocks", 1.0), Some(([10.0, -20.0, 500.0], [true, false, false])));
    assert_eq!(made(&database, "Cloud", 2.0), Some(([10.0, -20.0, 800.0], [false, true, false])));
    assert_eq!(made(&database, "Mixed", 0.5), Some(([10.0, -20.0, 150.0], [false, true, true])));
    assert_eq!(made(&database, "Plain", 1.0), None);
    assert_eq!(made(&database, "Flat", 1.0), None);
    assert_eq!(made(&database, "Storm", 0.0), None);
    assert_eq!(made(&database, "Storm", -1.0), None);
    assert_eq!(made(&database, "Hauler", 1.0), None);
    let world = world(&database, &[("Rocks", [0.0, 0.0], 1.0), ("Plain", [5.0, 5.0], 1.0), ("Cloud", [9.0, 9.0], 1.0)]);
    let kept: Vec<[f64; 3]> = world.fields.iter().map(|field| [field.x, field.y, field.radius]).collect();
    assert_eq!(kept, vec![[0.0, 0.0, 500.0], [9.0, 9.0, 400.0]]);
}

#[test]
fn a_unit_looks_at_the_fields_every_quarter_second_the_first_a_share_on_by_its_number() {
    let database = database("");
    let mut world = world(&database, &[("Cloud", [0.0, 0.0], 1.0)]);
    let guards: Vec<u32> = (0..8).map(|_| spawn(&mut world, &database, "Guard", 1, [0.0, 0.0])).collect();
    let last = *guards.iter().find(|&&id| id % 8 == 7).unwrap();
    let first = *guards.iter().find(|&&id| id % 8 == 0).unwrap();
    turn(&mut world, &database, 0.1, 2);
    assert_eq!((unit(&world, first).fields.nebula, unit(&world, last).fields.nebula), (true, false));
    turn(&mut world, &database, 0.1, 1);
    assert!(unit(&world, last).fields.nebula);
    assert_eq!(unit(&world, last).fields.timer, Some(0.25));
    unit_mut(&mut world, last).x = 1000.0;
    turn(&mut world, &database, 0.1, 2);
    assert!(unit(&world, last).fields.nebula);
    turn(&mut world, &database, 0.1, 1);
    assert!(!unit(&world, last).fields.nebula);
}

#[test]
fn a_neutral_unit_and_a_world_without_fields_take_no_turn_among_them() {
    let database = database("");
    let mut world = world(&database, &[("Cloud", [0.0, 0.0], 1.0)]);
    let neutral = spawn(&mut world, &database, "Guard", -1, [0.0, 0.0]);
    turn(&mut world, &database, 0.25, 2);
    assert_eq!(unit(&world, neutral).fields.timer, None);
    assert!(!unit(&world, neutral).fields.nebula);
    let mut bare = self::world(&database, &[]);
    let guard = spawn(&mut bare, &database, "Guard", 1, [0.0, 0.0]);
    turn(&mut bare, &database, 0.25, 2);
    assert_eq!(unit(&bare, guard).fields.timer, None);
}

#[test]
fn a_nebula_holds_abilities_while_in_it_and_five_seconds_after() {
    let database = database("");
    let mut world = world(&database, &[("Cloud", [0.0, 0.0], 1.0)]);
    let guard = spawn(&mut world, &database, "Guard", 1, [0.0, 0.0]);
    assert_eq!(using(&mut world, &database, guard, "TURBO", true), "");
    assert_eq!(using(&mut world, &database, guard, "SPRINT", true), "");
    turn(&mut world, &database, 0.25, 1);
    let active: Vec<bool> = unit(&world, guard).abilities.iter().map(|ability| ability.active).collect();
    assert_eq!(active, vec![false, true, false]);
    assert_eq!(unit(&world, guard).fields.ability_lock, 5.25);
    assert_eq!(using(&mut world, &database, guard, "TURBO", true), "Abilities do not work inside a nebula");
    assert_eq!(using(&mut world, &database, guard, "SPRINT", false), "");
    unit_mut(&mut world, guard).x = 1000.0;
    turn(&mut world, &database, 0.25, 1);
    let left = "Abilities are still recovering from the nebula";
    assert_eq!(using(&mut world, &database, guard, "TURBO", true), left);
    turn(&mut world, &database, 0.25, 18);
    assert_eq!((world.time, unit(&world, guard).fields.nebula), (5.0, false));
    assert_eq!(using(&mut world, &database, guard, "TURBO", true), left);
    turn(&mut world, &database, 0.25, 1);
    assert_eq!(using(&mut world, &database, guard, "TURBO", true), "");
}

#[test]
fn a_nebula_switches_off_only_on_entering_and_holds_for_its_own_time() {
    let database = database("<Nebula_Ability_Disable_Time>1</Nebula_Ability_Disable_Time>");
    let mut world = world(&database, &[("Cloud", [0.0, 0.0], 1.0)]);
    let guard = spawn(&mut world, &database, "Guard", 1, [0.0, 0.0]);
    turn(&mut world, &database, 0.25, 1);
    assert_eq!(unit(&world, guard).fields.ability_lock, 1.25);
    unit_mut(&mut world, guard).abilities[0].active = true;
    turn(&mut world, &database, 0.25, 1);
    assert!(unit(&world, guard).abilities[0].active);
    assert_eq!(unit(&world, guard).fields.ability_lock, 1.5);
}

#[test]
fn an_ion_storm_holds_shields_from_when_they_come_due_in_it_until_they_come_due_outside() {
    let database = database("");
    let mut world = world(&database, &[("Storm", [0.0, 0.0], 1.0)]);
    let guard = spawn(&mut world, &database, "Guard", 1, [0.0, 0.0]);
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "");
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(unit(&world, guard).fields.ion_storm_at, -1.0);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!((unit(&world, guard).fields.ion_storm_at, unit(&world, guard).fields.ion), (3.0, true));
    let hit = Hit { damage_type: "Damage_Normal".to_owned(), shields: true, ..Hit::default() };
    world.damage(&database, guard, 100.0, &hit);
    let guarded = unit(&world, guard);
    assert_eq!((guarded.shield, guarded.health, guarded.abilities[2].active), (200.0, 450.0, false));
    let held = "Shields do not work inside an ion storm";
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), held);
    unit_mut(&mut world, guard).x = 1000.0;
    turn(&mut world, &database, 1.0, 2);
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), held);
    turn(&mut world, &database, 1.0, 1);
    assert_eq!(unit(&world, guard).fields.ion_storm_at, -1.0);
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "");
}

#[test]
fn an_ion_storm_holds_shields_for_its_own_time_even_while_in_it() {
    let database = database("<Ion_Storm_Shield_Disable_Time>1</Ion_Storm_Shield_Disable_Time>");
    let mut world = world(&database, &[("Storm", [0.0, 0.0], 1.0)]);
    let guard = spawn(&mut world, &database, "Guard", 1, [0.0, 0.0]);
    turn(&mut world, &database, 1.0, 3);
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "Shields do not work inside an ion storm");
    turn(&mut world, &database, 1.0, 1);
    assert_eq!((unit(&world, guard).fields.ion_storm_at, unit(&world, guard).fields.ion), (3.0, true));
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "");
    let hit = Hit { damage_type: "Damage_Normal".to_owned(), shields: true, ..Hit::default() };
    world.damage(&database, guard, 100.0, &hit);
    assert_eq!((unit(&world, guard).shield, unit(&world, guard).health), (150.0, 500.0));
}

#[test]
fn asteroids_strike_a_moving_ship_they_harm_for_each_field_it_is_in() {
    let database = database(
        "<Asteroid_Field_Damage_Rate>1</Asteroid_Field_Damage_Rate>\
        <Damage_To_Armor_Mod>Damage_Asteroid, Armor_Default, 0.5</Damage_To_Armor_Mod>",
    );
    let mut world = world(&database, &[("Rocks", [0.0, 0.0], 1.0), ("Rocks", [100.0, 0.0], 1.0)]);
    let hauler = spawn(&mut world, &database, "Hauler", 1, [50.0, 0.0]);
    let still = spawn(&mut world, &database, "Hauler", 1, [0.0, 50.0]);
    let drifter = spawn(&mut world, &database, "Drifter", 1, [0.0, -50.0]);
    for id in [hauler, still, drifter] {
        unit_mut(&mut world, id).speed = if id == still { 0.0 } else { 1.0 };
    }
    turn(&mut world, &database, 0.25, 1);
    let health = |world: &World, id| unit(world, id).health;
    assert_eq!([health(&world, hauler), health(&world, still), health(&world, drifter)], [840.0, 1000.0, 1000.0]);
    assert!(unit(&world, hauler).fields.shown_at.is_some_and(|at| (0.85..=1.45).contains(&at)));
    assert_eq!(unit(&world, still).fields.shown_at, None);
}

#[test]
fn asteroids_of_no_chance_or_no_damage_strike_none() {
    for constants in [
        "<Asteroid_Field_Damage_Rate>0</Asteroid_Field_Damage_Rate>",
        "<Asteroid_Field_Damage>0</Asteroid_Field_Damage>",
    ] {
        let database = database(constants);
        let mut world = world(&database, &[("Rocks", [0.0, 0.0], 1.0)]);
        let hauler = spawn(&mut world, &database, "Hauler", 1, [0.0, 0.0]);
        unit_mut(&mut world, hauler).speed = 1.0;
        turn(&mut world, &database, 0.25, 4);
        assert_eq!(unit(&world, hauler).health, 1000.0);
    }
}

#[test]
fn a_unit_stands_in_harm_only_inside_a_field_that_harms_it_and_its_order_does_not_pass() {
    let database = database("");
    let mut world = world(&database, &[("Rocks", [0.0, 0.0], 1.0), ("Storm", [2000.0, 0.0], 1.0)]);
    let hauler = spawn(&mut world, &database, "Hauler", 1, [100.0, 0.0]);
    let edge = spawn(&mut world, &database, "Hauler", 1, [500.0, 0.0]);
    let drifter = spawn(&mut world, &database, "Drifter", 1, [0.0, 0.0]);
    let guard = spawn(&mut world, &database, "Guard", 1, [2000.0, 0.0]);
    let bare = spawn(&mut world, &database, "Hauler", 1, [2000.0, 0.0]);
    let harmed: Vec<bool> = [hauler, edge, drifter, guard, bare].iter().map(|&id| world.in_hazard(id)).collect();
    assert_eq!(harmed, vec![true, false, false, true, false]);
    unit_mut(&mut world, hauler).order.through = 4;
    unit_mut(&mut world, guard).order.through = 8 | 4;
    assert!(!world.in_hazard(hauler) && !world.in_hazard(guard));
    unit_mut(&mut world, guard).order.through = 16;
    assert!(world.in_hazard(guard));
    assert!(!world.in_hazard(999));
}

#[test]
fn a_point_is_pushed_clear_of_the_fields_that_harm_a_unit_by_their_radius_and_its_room() {
    let database = database("");
    let mut world = world(&database, &[("Rocks", [100.0, 0.0], 1.0), ("Rocks", [-3000.0, 3000.0], 2.0)]);
    let hauler = spawn(&mut world, &database, "Hauler", 1, [0.0, 0.0]);
    let room = {
        let radius = unit(&world, hauler).radius;
        (if radius != 0.0 && !radius.is_nan() { radius } else { 40.0 }) + 60.0
    };
    assert_eq!(world.clear_of(hauler, [100.0, 300.0], 0), [100.0, 500.0 + room]);
    assert_eq!(world.clear_of(hauler, [100.0, 0.0], 0), [100.0 - 500.0 - room, 0.0]);
    assert_eq!(world.clear_of(hauler, [100.0, 300.0], 4), [100.0, 300.0]);
    assert_eq!(world.clear_of(hauler, [100.0, 600.0 + room], 0), [100.0, 600.0 + room]);
    assert_eq!(world.clear_of(hauler, [-3000.0, 3500.0], 0), [-3000.0, 4000.0]);
    let drifter = spawn(&mut world, &database, "Drifter", 1, [0.0, 0.0]);
    assert_eq!(world.clear_of(drifter, [100.0, 300.0], 0), [100.0, 300.0]);
    assert_eq!(world.clear_of(999, [100.0, 300.0], 0), [100.0, 300.0]);
}

#[test]
fn a_safe_move_sends_each_unit_to_a_point_clear_of_the_fields_that_harm_it() {
    let database = database("");
    let mut world = world(&database, &[("Rocks", [100.0, 0.0], 1.0)]);
    let hauler = spawn(&mut world, &database, "Hauler", 1, [100.0, -2000.0]);
    let safe = MoveOptions { safe: true, ..MoveOptions::default() };
    assert_eq!(world.order_move(&database, &[hauler], [100.0, 300.0], safe), 1);
    let point = unit(&world, hauler).order.point.unwrap();
    assert_eq!(point, world.clear_of(hauler, [100.0, 300.0], 0));
    assert!(point[1] > 500.0);
    world.order_move(&database, &[hauler], [100.0, 300.0], MoveOptions::default());
    assert_eq!(unit(&world, hauler).order.point, Some([100.0, 300.0]));
}

#[test]
fn a_unit_on_a_fields_very_edge_is_in_it() {
    let database = database("");
    let mut world = world(&database, &[("Cloud", [0.0, 0.0], 1.0)]);
    let edge = spawn(&mut world, &database, "Guard", 1, [0.0, 400.0]);
    let past = spawn(&mut world, &database, "Guard", 1, [0.0, 400.001]);
    turn(&mut world, &database, 0.25, 1);
    assert_eq!((unit(&world, edge).fields.nebula, unit(&world, past).fields.nebula), (true, false));
}

#[test]
fn an_ion_storm_noted_at_the_battles_start_holds_shields_and_for_five_seconds() {
    let database = database("<ShieldRechargeIntervalInSecs>10</ShieldRechargeIntervalInSecs>");
    let mut world = world(&database, &[("Storm", [0.0, 0.0], 1.0)]);
    let guard = spawn(&mut world, &database, "Guard", 1, [0.0, 0.0]);
    unit_mut(&mut world, guard).shield_tick = 10.0;
    world.update_units(&database, 0.0);
    assert_eq!(unit(&world, guard).fields.ion_storm_at, 0.0);
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "Shields do not work inside an ion storm");
    turn(&mut world, &database, 0.5, 9);
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "Shields do not work inside an ion storm");
    turn(&mut world, &database, 0.5, 1);
    assert_eq!((world.time, unit(&world, guard).fields.ion_storm_at), (5.0, 0.0));
    assert_eq!(using(&mut world, &database, guard, "DEFEND", true), "");
}

#[test]
fn asteroids_strike_only_hardpoints_that_can_fall_and_where_due_show_afresh() {
    let database = database("<Asteroid_Field_Damage_Rate>1</Asteroid_Field_Damage_Rate>");
    let mut world = world(&database, &[("Rocks", [0.0, 0.0], 1.0)]);
    let destroyer = spawn(&mut world, &database, "Destroyer", 1, [0.0, 0.0]);
    unit_mut(&mut world, destroyer).speed = 1.0;
    unit_mut(&mut world, destroyer).fields.shown_at = Some(0.25);
    turn(&mut world, &database, 0.25, 1);
    let healths: Vec<f64> = unit(&world, destroyer).hardpoints.iter().map(|point| point.health).collect();
    assert_eq!((healths[1], healths[0] + healths[2]), (300.0, 600.0 - 8.0 * 20.0));
    assert_eq!(unit(&world, destroyer).health, 1000.0);
    assert!(unit(&world, destroyer).fields.shown_at.is_some_and(|at| (0.85..=1.45).contains(&at)));
}

#[test]
fn a_draw_at_the_chance_itself_strikes() {
    let mut world = world(&database(""), &[("Rocks", [0.0, 0.0], 1.0)]);
    let hauler = spawn(&mut world, &database(""), "Hauler", 1, [0.0, 0.0]);
    unit_mut(&mut world, hauler).speed = 1.0;
    let mut stream = world.random.clone();
    let draws: Vec<f64> = (0..8).map(|_| stream.draw()).collect();
    let database = database(&format!("<Asteroid_Field_Damage_Rate>{:?}</Asteroid_Field_Damage_Rate>", draws[0]));
    turn(&mut world, &database, 0.25, 1);
    let strikes = draws.iter().filter(|&&draw| draw <= draws[0]).count();
    assert_eq!(unit(&world, hauler).health, 1000.0 - 20.0 * strikes as f64);
}

#[test]
fn asteroids_stop_striking_a_ship_once_it_falls() {
    let database = database("<Asteroid_Field_Damage_Rate>1</Asteroid_Field_Damage_Rate>");
    let mut world = world(&database, &[("Rocks", [0.0, 0.0], 1.0)]);
    let brittle = spawn(&mut world, &database, "Brittle", 1, [0.0, 0.0]);
    unit_mut(&mut world, brittle).speed = 1.0;
    let mut stream = world.random.clone();
    // Eight strikes, where they strike, when they show next, and the hardpoint of the one that fells it.
    for _ in 0..12 {
        stream.draw();
    }
    turn(&mut world, &database, 0.25, 1);
    assert!(unit(&world, brittle).dead);
    assert_eq!(world.random, stream);
}

#[test]
fn a_point_near_a_fields_middle_is_pushed_out_away_from_the_maps() {
    let database = database("");
    let mut world = world(&database, &[("Rocks", [100.0, 0.0], 1.0)]);
    let hauler = spawn(&mut world, &database, "Hauler", 1, [0.0, 0.0]);
    unit_mut(&mut world, hauler).radius = 0.0;
    assert_eq!(world.clear_of(hauler, [100.0, 300.0], 0), [100.0, 600.0]);
    assert_eq!(world.clear_of(hauler, [100.0, 0.5], 0), [-500.0, 0.0]);
    let mut middle = self::world(&database, &[("Rocks", [0.0, 0.0], 1.0)]);
    let hauler = spawn(&mut middle, &database, "Hauler", 1, [900.0, 0.0]);
    assert_eq!(middle.clear_of(hauler, [0.0, 0.0], 0), [0.0, 0.0]);
}

/// The reference's `tools/test-space-health.mjs`, its asteroid case: a ship standing still in a field takes no damage;
/// moving through it, the asteroids strike its hardpoints, whole strikes each on one, and leave its hull be.
#[test]
fn asteroids_strike_a_moving_ships_hardpoints_whole_and_not_its_hull() {
    let database = database("");
    let mut world = world(&database, &[("Rocks", [0.0, 0.0], 1.8)]);
    let destroyer = spawn(&mut world, &database, "Destroyer", 1, [0.0, 0.0]);
    let points = |world: &World| unit(world, destroyer).hardpoints.iter().map(|point| point.health).sum::<f64>();
    let full = points(&world);
    turn(&mut world, &database, 0.25, 80);
    assert_eq!((points(&world), unit(&world, destroyer).health), (full, 1000.0));
    let mut turns = 0;
    while points(&world) == full && turns < 40 {
        unit_mut(&mut world, destroyer).speed = 40.0;
        turn(&mut world, &database, 0.25, 1);
        turns += 1;
    }
    let struck = full - points(&world);
    assert!(struck > 0.0 && struck % 20.0 == 0.0, "struck {struck}");
    assert_eq!(unit(&world, destroyer).health, 1000.0);
}

/// The reference's `tools/test-space-hit-damage.mjs`, its ion storm case: shields that come due in a storm go on
/// recharging, but a hit passes them by to the hull without starting their depleted spell; once they come due outside,
/// they take hits again.
#[test]
fn shields_held_by_an_ion_storm_recharge_but_let_hits_through_until_due_outside() {
    let database = database("");
    let mut world = world(&database, &[("Storm", [0.0, 0.0], 1.0)]);
    let guard = spawn(&mut world, &database, "Guard", 2, [0.0, 0.0]);
    unit_mut(&mut world, guard).shield = 100.0;
    turn(&mut world, &database, 1.0 / 30.0, 120);
    assert!(unit(&world, guard).fields.ion_storm_at > 0.0);
    let shield = unit(&world, guard).shield;
    assert!(shield > 100.0, "shield {shield}");
    let hit = Hit { damage_type: "Damage_Default".to_owned(), shields: true, ..Hit::default() };
    world.damage(&database, guard, 50.0, &hit);
    let guarded = unit(&world, guard);
    assert_eq!((guarded.shield, guarded.health), (shield, 450.0));
    assert!(guarded.shield_down_timer <= 0.0);
    unit_mut(&mut world, guard).x = 5000.0;
    turn(&mut world, &database, 1.0 / 30.0, 120);
    assert_eq!(unit(&world, guard).fields.ion_storm_at, -1.0);
    let shield = unit(&world, guard).shield;
    world.damage(&database, guard, 10.0, &hit);
    assert!(unit(&world, guard).shield < shield);
}

#[test]
fn a_hunt_searches_a_point_clear_of_the_fields_that_harm_the_hunter() {
    let database = database("");
    let mut world = world(&database, &[("Rocks", [0.0, 0.0], 6.0)]);
    let hunter = spawn(&mut world, &database, "Hunter", 1, [3500.0, 3500.0]);
    world.use_ability(&database, hunter, "HUNT", true, None).unwrap();
    world.time += 0.1;
    world.file_solids(&database);
    let place = world.place_of(hunter).unwrap();
    world.update_ship(&database, place, 0.1);
    let order = unit(&world, hunter).order;
    assert_eq!((order.kind, order.hunt), (OrderKind::AttackMove, true));
    let point = order.point.unwrap();
    assert!(point[0] * point[0] + point[1] * point[1] > 3000.0 * 3000.0, "{point:?}");
    assert_eq!(world.clear_of(hunter, point, 0), point);
}

#[test]
fn a_nebula_entered_leaves_in_play_the_abilities_it_keeps() {
    let database = database("");
    let mut world = world(&database, &[("Cloud", [0.0, 0.0], 1.0)]);
    let keeper = spawn(&mut world, &database, "Keeper", 1, [0.0, 0.0]);
    for ability in &mut unit_mut(&mut world, keeper).abilities {
        ability.active = true;
        ability.timer = 10.0;
    }
    turn(&mut world, &database, 0.25, 1);
    let active: Vec<bool> = unit(&world, keeper).abilities.iter().map(|ability| ability.active).collect();
    assert_eq!(active, [vec![true; 12], vec![false]].concat());
}
