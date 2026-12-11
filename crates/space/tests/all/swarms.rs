//! Swarms on a space world built here (`sim.js`'s `spawnSwarm` and `updateSwarm`): buzz droids whose spec names a
//! type make one of it, which wears itself away, chases the nearest enemy within its reach and stings every enemy
//! within its damage radius. Every value expected is the reference's own, on the same units.

use std::collections::BTreeMap;

use space::{AbilityTarget, Jump, PlayerEntry, Refusal, Setup, Swarm, TeamSetup, Unit, World};
use xml::Database;

const UNITS: &str = r#"
<SpaceUnit Name="Droider"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>BUZZ_DROIDS</Type>
    <GUI_Activated_Ability_Name>Swarm_Spec</GUI_Activated_Ability_Name></Unit_Ability></Unit_Abilities_Data>
  <Abilities SubObjectList="Yes"><Unit_Ability_Spec Name="Swarm_Spec"><Object_Type>droid</Object_Type>
    <Chase_Radius>500</Chase_Radius><Damage_Radius>30</Damage_Radius><Enemy_Damage_Per_Second>10</Enemy_Damage_Per_Second>
    <Own_Damage_Per_Second>20</Own_Damage_Per_Second></Unit_Ability_Spec></Abilities></SpaceUnit>
<SpaceUnit Name="Launcher"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>500</Tactical_Health>
  <Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>BUZZ_DROIDS</Type>
    <GUI_Activated_Ability_Name>Wing_Spec</GUI_Activated_Ability_Name></Unit_Ability></Unit_Abilities_Data>
  <Abilities SubObjectList="Yes"><Unit_Ability_Spec Name="Wing_Spec"><Object_Type>Buzzer</Object_Type>
    <Enemy_Damage_Per_Second>10</Enemy_Damage_Per_Second></Unit_Ability_Spec></Abilities></SpaceUnit>
<SpaceUnit Name="Droid"><Tactical_Health>100</Tactical_Health><Max_Speed>3</Max_Speed></SpaceUnit>
<SpaceUnit Name="Buzzer"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Max_Speed>5</Max_Speed><Tactical_Health>10</Tactical_Health>
  <Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>BUZZ_DROIDS</Type>
    <GUI_Activated_Ability_Name>Swarm_Spec</GUI_Activated_Ability_Name></Unit_Ability></Unit_Abilities_Data>
  <Abilities SubObjectList="Yes"><Unit_Ability_Spec Name="Swarm_Spec"><Object_Type>Droid</Object_Type>
    </Unit_Ability_Spec></Abilities></SpaceUnit>
<Squadron Name="Buzzers"><Squadron_Units>Buzzer, Buzzer</Squadron_Units></Squadron>
<SpaceUnit Name="Frigate"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health>
  <Shield_Points>100</Shield_Points></SpaceUnit>
"#;

fn database() -> Database {
    let constants = "<Object_Max_Speed_Multiplier_Space>2</Object_Max_Speed_Multiplier_Space>\
        <Damage_To_Armor_Mod>Damage_Default, Armor_Default, 0.5</Damage_To_Armor_Mod>";
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{UNITS}</Units>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The Empire's player 1 and the Rebels' player 2.
fn world(database: &Database) -> World {
    let player = |id, team| PlayerEntry { id, team, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-4000.0; 2],
        max: [4000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1)],
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32, [x, y, heading]: [f64; 3]) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, [x, y, heading]).unwrap()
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

/// Buzz droids used at a point; why they were refused, empty where they were used.
fn buzz(world: &mut World, database: &Database, user: u32, [x, y]: [f64; 2]) -> String {
    let target = Some(AbilityTarget::Point { x, y });
    world.use_ability(database, user, "BUZZ_DROIDS", true, target).err().map_or_else(String::new, Refusal::message)
}

/// A Droider of player 1 at the centre facing 0.5, its swarm made at 300 along, and the swarm's number.
fn swarming(world: &mut World, database: &Database) -> u32 {
    let droider = spawn(world, database, "Droider", 1, [0.0, 0.0, 0.5]);
    assert_eq!(buzz(world, database, droider, [300.0, 0.0]), "");
    world.units.last().unwrap().id
}

#[test]
fn buzz_droids_whose_spec_names_a_type_make_a_swarm_of_it_where_sent_facing_as_their_unit() {
    let database = database();
    let mut world = world(&database);
    let swarm = swarming(&mut world, &database);
    let made = unit(&world, swarm);
    assert_eq!((made.player, made.x, made.y, made.heading), (1, 300.0, 0.0, 0.5));
    let expected = Swarm { chase: 500.0, reach: 30.0, enemy_damage: 10.0, own_damage: 20.0, speed: 180.0 };
    assert_eq!(made.swarm, Some(expected));
    // A squadron is made as it is, no swarm; of a squadron, its first fighter's droids alone make one.
    let launcher = spawn(&mut world, &database, "Launcher", 1, [0.0, 500.0, 0.0]);
    let units = world.units.len();
    assert_eq!(buzz(&mut world, &database, launcher, [0.0, 600.0]), "");
    assert_eq!(world.squads.len(), 1);
    assert!(world.units[units..].iter().all(|unit| unit.swarm.is_none()));
    let buzzers = world.squads[0].id;
    let units = world.units.len();
    assert_eq!(buzz(&mut world, &database, buzzers, [0.0, 700.0]), "");
    assert_eq!(world.units.len(), units + 1);
    assert_eq!(world.units[units].swarm.map(|swarm| swarm.speed), Some(180.0));
}

#[test]
fn a_swarm_wears_itself_away_and_falls_at_none_left() {
    let database = database();
    let mut world = world(&database);
    let swarm = swarming(&mut world, &database);
    turn(&mut world, &database, 0.5, 9);
    assert_eq!((unit(&world, swarm).health, unit(&world, swarm).dead), (10.0, false));
    turn(&mut world, &database, 0.5, 1);
    assert!(unit(&world, swarm).dead);
}

#[test]
fn a_swarm_flies_at_the_last_nearest_enemy_it_may_go_for_until_half_its_hit_radius_off() {
    let database = database();
    let mut world = world(&database);
    let swarm = swarming(&mut world, &database);
    let hidden = spawn(&mut world, &database, "Frigate", 2, [310.0, 0.0, 0.0]);
    unit_mut(&mut world, hidden).targetable_unit = false;
    // Nearer, one held in limbo and one jumping in, not yet shown and where it stands until its own turn.
    let held = spawn(&mut world, &database, "Frigate", 2, [300.0, 100.0, 0.0]);
    unit_mut(&mut world, held).limbo = true;
    let jumping = spawn(&mut world, &database, "Frigate", 2, [400.0, 0.0, 0.0]);
    unit_mut(&mut world, jumping).hyper = Some(Jump { frame: 0.0, to: [400.0, 0.0], heading: 0.0, shown: false });
    spawn(&mut world, &database, "Frigate", 1, [300.0, 20.0, 0.0]);
    spawn(&mut world, &database, "Frigate", 2, [300.0, 300.0, 0.0]);
    let last = spawn(&mut world, &database, "Frigate", 2, [300.0, -300.0, 0.0]);
    spawn(&mut world, &database, "Frigate", 2, [801.0, 0.0, 0.0]);
    turn(&mut world, &database, 0.5, 1);
    let place = |world: &World| [unit(world, swarm).x, unit(world, swarm).y, unit(world, swarm).heading];
    assert_eq!(place(&world), [300.0, -90.0, -std::f64::consts::FRAC_PI_2]);
    turn(&mut world, &database, 0.5, 3);
    assert_eq!(place(&world), [300.0, -290.0, -std::f64::consts::FRAC_PI_2]);
    // Its prey gone, and none left within its reach, it stays.
    unit_mut(&mut world, last).dead = true;
    turn(&mut world, &database, 0.5, 1);
    assert_eq!(place(&world), [300.0, -290.0, -std::f64::consts::FRAC_PI_2]);
}

/// A swarm made at 300 with enemy frigates at 340 and at 330 along and 50 up, an ally beside it, after a half
/// second's turn: the health of each frigate and their shields, and the draws; or its damage to deal changed first.
/// The frigates' armour takes half of `Damage_Default`.
fn stung(damage: f64) -> (Vec<[f64; 2]>, u64) {
    let database = database();
    let mut world = world(&database);
    let swarm = swarming(&mut world, &database);
    unit_mut(&mut world, swarm).swarm.as_mut().unwrap().enemy_damage = damage;
    let frigates = [
        spawn(&mut world, &database, "Frigate", 2, [340.0, 0.0, 0.0]),
        spawn(&mut world, &database, "Frigate", 2, [330.0, 50.0, 0.0]),
        spawn(&mut world, &database, "Frigate", 2, [330.0, 51.0, 0.0]),
        spawn(&mut world, &database, "Frigate", 1, [305.0, 0.0, 0.0]),
    ];
    let draws = world.random.draws();
    turn(&mut world, &database, 0.5, 1);
    let left = frigates.iter().map(|&frigate| [unit(&world, frigate).health, unit(&world, frigate).shield]);
    (left.collect(), world.random.draws() - draws)
}

#[test]
fn a_swarm_stings_each_enemy_within_its_damage_radius_past_their_shields_drawing_for_sparks() {
    let (still, quiet) = stung(0.0);
    assert_eq!(still, [[400.0, 100.0]; 4]);
    // It closes to 330, 10 off the first; the second is just within 30 and its hit radius of 20, the third not.
    let (left, draws) = stung(10.0);
    assert_eq!(left, [[397.5, 100.0], [397.5, 100.0], [400.0, 100.0], [400.0, 100.0]]);
    // A draw for each sting, below three times the half second always, so two more for where the sparks fly.
    assert_eq!(draws, quiet + 6);
}

#[test]
fn a_swarm_without_damage_to_deal_neither_chases_nor_stings() {
    let database = database();
    let mut world = world(&database);
    let swarm = swarming(&mut world, &database);
    unit_mut(&mut world, swarm).swarm.as_mut().unwrap().enemy_damage = f64::NAN;
    let frigate = spawn(&mut world, &database, "Frigate", 2, [340.0, 0.0, 0.0]);
    turn(&mut world, &database, 0.5, 1);
    assert_eq!([unit(&world, swarm).x, unit(&world, frigate).health], [300.0, 400.0]);
    assert_eq!(unit(&world, swarm).health, 90.0);
}
