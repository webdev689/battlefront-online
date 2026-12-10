//! A space battle's sides and units on a database built here; every value expected is the reference's own `World`,
//! `Team`, `Player` and `spawn` on the same files, with the battle thread's `setUp` steps that need no model.

use std::collections::BTreeMap;

use xml::Database;

use space::{
    Adjust, MapObject, PlayerEntry, PlayerSetup, Refused, Setup, TeamSetup, World, craft_scale_for, is_build_pad_type,
};

const UNITS: &str = r#"
<SpaceUnit Name="Frigate">
  <Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Max_Speed>2</Max_Speed><Max_Rate_Of_Turn>3</Max_Rate_Of_Turn>
  <Tactical_Health>500</Tactical_Health><Shield_Points>100</Shield_Points><Shield_Refresh_Rate>8</Shield_Refresh_Rate>
  <HardPoints>HP_Laser, HP_Engine, Missing</HardPoints><Population_Value>2</Population_Value>
  <CategoryMask>Corvette</CategoryMask>
</SpaceUnit>
<SpaceUnit Name="Gunboat">
  <Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Energy_Capacity>50</Energy_Capacity>
  <Projectile_Types>Shot, Missing, Shot2</Projectile_Types><Population_Value>3</Population_Value>
  <Targeting_Max_Attack_Distance>700</Targeting_Max_Attack_Distance>
  <Abilities SubObjectList="Yes">
    <Permanent_Weapon_Swap_Ability Name="Swap"><Weapon_Index>5</Weapon_Index></Permanent_Weapon_Swap_Ability>
  </Abilities>
</SpaceUnit>
<StarBase Name="Station">
  <Behavior>SELECTABLE</Behavior><Base_Level>2</Base_Level><Additional_Population_Capacity>10</Additional_Population_Capacity>
  <Starting_Spawned_Units_Tech_1>Frigate, 2</Starting_Spawned_Units_Tech_1>
  <Reserve_Spawned_Units_Tech_1>Frigate, 3</Reserve_Spawned_Units_Tech_1>
  <Starting_Spawned_Units_Tech_2>Gunboat, 1</Starting_Spawned_Units_Tech_2>
  <Tactical_Buildable_Objects_Multiplayer>Empire, Frigate, Rebel, Gunboat</Tactical_Buildable_Objects_Multiplayer>
</StarBase>
<UpgradeObject Name="Upgrade"><Tactical_Build_Increments_Tech_Level>yes</Tactical_Build_Increments_Tech_Level></UpgradeObject>
<Projectile Name="Shot"><Projectile_Max_Flight_Distance>1000</Projectile_Max_Flight_Distance><Damage_Type>Damage_Ion</Damage_Type></Projectile>
<Projectile Name="Shot2">
  <Projectile_Max_Flight_Distance>500</Projectile_Max_Flight_Distance>
  <Projectile_Fire_Recharge_Seconds>2.5</Projectile_Fire_Recharge_Seconds>
</Projectile>
<Squadron Name="Wing"><Squadron_Units>Frigate</Squadron_Units></Squadron>
"#;

const HARDPOINTS: &str = r#"
<HardPoint Name="HP_Laser">
  <Type>Hard_Point_Weapon_Laser</Type><Health>50</Health><Collision_Mesh>HP_A</Collision_Mesh>
  <Fire_Projectile_Type>Shot</Fire_Projectile_Type><Fire_Range_Distance>900</Fire_Range_Distance>
  <Fire_Max_Recharge_Seconds>3</Fire_Max_Recharge_Seconds><Fire_Cone_Width>400</Fire_Cone_Width>
  <Fire_Inaccuracy_Distance>Fighter, 20</Fire_Inaccuracy_Distance><Fire_Inaccuracy_Distance>Bomber, 5</Fire_Inaccuracy_Distance>
  <Fire_Inaccuracy_Distance>fighter, 30</Fire_Inaccuracy_Distance>
  <Fire_Category_Restrictions>Fighter, Bomber fighter</Fire_Category_Restrictions>
</HardPoint>
<HardPoint Name="HP_Engine">
  <Type>HARD_POINT_ENGINE</Type><Collision_Mesh> hp_a</Collision_Mesh><Is_Destroyable>No</Is_Destroyable>
</HardPoint>
"#;

const CONSTANTS: &str = "<Object_Max_Health_Multiplier_Space>2</Object_Max_Health_Multiplier_Space>\
    <Object_Max_Speed_Multiplier_Space>1.5</Object_Max_Speed_Multiplier_Space>\
    <ShieldRechargeIntervalInSecs>4</ShieldRechargeIntervalInSecs>";

const FACTIONS: &str = r#"<Faction Name="Empire"><Space_Tactical_Unit_Cap>20</Space_Tactical_Unit_Cap></Faction>
    <Faction Name="Rebel"/><Faction Name="Neutral"/>"#;

fn database_of(constants: &str, units: &str, factions: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", format!("<Factions>{factions}</Factions>")),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{units}</Units>")),
        ("HardPoints.xml", format!("<HardPoints>{HARDPOINTS}</HardPoints>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

fn database_with(factions: &str) -> Database {
    database_of(CONSTANTS, UNITS, factions)
}

fn database() -> Database {
    database_with(FACTIONS)
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32) -> Option<u32> {
    world.spawn(database, &database.object_type(name).unwrap(), player, [10.0, 20.0, 0.5])
}

/// Two teams: players 1 and 2 of the Empire, player 3 of the Rebels held to a population of 7.
fn two_teams(database: &Database) -> World {
    let mut world = World::new(database, [-1000.0; 2], [1000.0; 2], 7).unwrap();
    assert_eq!((world.add_team("Empire"), world.add_team("Rebel")), (0, 1));
    world.add_player(database, 1, 0, &PlayerSetup { credits: 5000.0, ..PlayerSetup::default() }).unwrap();
    world.add_player(database, 2, 0, &PlayerSetup { human: true, ..PlayerSetup::default() }).unwrap();
    world.add_player(database, 3, 1, &PlayerSetup { pop_cap: 7.0, ..PlayerSetup::default() }).unwrap();
    world
}

#[test]
fn a_unit_is_made_as_its_type_says() {
    let database = database();
    let mut world = two_teams(&database);
    assert_eq!(spawn(&mut world, &database, "Frigate", 1), Some(1));
    let frigate = &world.units[0];
    assert_eq!((frigate.max_speed, frigate.turn_rate, frigate.acceleration), (90.0, 2.356_194_490_192_345, 54.0));
    assert_eq!((frigate.health, frigate.max_health, frigate.shield, frigate.shield_rate), (1000.0, 1000.0, 100.0, 2.0));
    assert_eq!((frigate.scan_timer, frigate.size_class, frigate.pop), (0.022_246_781_503_781_676, "CORVETTE", 2.0));
    assert_eq!((frigate.hardpoints_driven, frigate.hardpoints_kill, frigate.spawn_timer), (true, true, 0.0625));
    assert_eq!((frigate.max_range, frigate.engage_range, frigate.weapons.is_none()), (900.0, 900.0, true));
    let [laser, engine] = frigate.hardpoints.as_slice() else { panic!("two hardpoints") };
    assert_eq!((laser.kind.as_str(), laser.mesh.as_str(), laser.route), ("HARD_POINT_WEAPON_LASER", "HP_A", Some(0)));
    assert_eq!((laser.max_health, laser.cone_width, laser.cooldown), (100.0, 360.0, 2.545_436_148_298_904_3));
    let strays = vec![("FIGHTER".to_owned(), 30.0), ("BOMBER".to_owned(), 5.0)];
    assert_eq!((&laser.inaccuracy, &laser.restrict), (&strays, &vec!["FIGHTER".to_owned(), "BOMBER".to_owned()]));
    assert_eq!((engine.mesh.as_str(), engine.route, engine.max_health), ("HP_A", Some(0), 200.0));
    assert_eq!((engine.cooldown, engine.destroyable, engine.is_weapon()), (0.618_278_550_449_758_8, false, false));
    assert_eq!(world.random.draws(), 3);
}

#[test]
fn an_acceleration_past_the_largest_number_is_none() {
    // An override of 1e306 steps past the largest number and, times a speed multiplier of 0, is NaN.
    let units = UNITS.replace(
        "<Max_Speed>2</Max_Speed>",
        "<Max_Speed>2</Max_Speed><OverrideAcceleration>1e306</OverrideAcceleration>",
    );
    let database =
        database_of("<Object_Max_Speed_Multiplier_Space>0</Object_Max_Speed_Multiplier_Space>", &units, FACTIONS);
    let mut world = two_teams(&database);
    spawn(&mut world, &database, "Frigate", 1);
    let frigate = &world.units[0];
    assert_eq!((frigate.max_speed, frigate.turn_rate, frigate.acceleration), (0.0, 0.0, 10.0));
}

#[test]
fn a_unit_without_an_armed_hardpoint_fires_its_own_weapons() {
    let database = database();
    let mut world = two_teams(&database);
    spawn(&mut world, &database, "Frigate", 1);
    assert_eq!(spawn(&mut world, &database, "Gunboat", 3), Some(2));
    let gunboat = &world.units[1];
    let weapons = gunboat.weapons.as_ref().unwrap();
    let shown: Vec<_> =
        weapons.iter().map(|weapon| weapon.as_ref().map(|weapon| (weapon.cooldown, weapon.range))).collect();
    assert_eq!(shown, [Some((0.0, 700.0)), None, Some((2.2, 500.0))]);
    assert_eq!(weapons[0].as_ref().unwrap().damage_type, "Damage_Ion");
    assert_eq!(weapons[2].as_ref().unwrap().damage_type, "");
    // Its swap ability starts it on weapon 5, held to its last.
    assert_eq!(
        (gunboat.weapon_index, gunboat.weapon, gunboat.max_range, gunboat.engage_range),
        (2, Some(2), 700.0, 700.0)
    );
    let energy = gunboat.energy.unwrap();
    assert_eq!((energy.value, energy.cap, energy.every), (50.0, 50.0, 5.0));
    assert_eq!((gunboat.max_speed, gunboat.acceleration, gunboat.scan_timer), (0.0, 10.0, 0.157_264_127_978_123_72));
    assert_eq!(world.random.draws(), 6);
}

#[test]
fn stations_keep_units_by_tech_level_and_stand_for_their_team() {
    let database = database();
    let mut world = two_teams(&database);
    spawn(&mut world, &database, "Frigate", 1);
    spawn(&mut world, &database, "Gunboat", 3);
    let garrison = |world: &World, place: usize| -> Vec<(String, f64, f64)> {
        let name = |kind: usize| database.types.at(kind).unwrap().name().to_owned();
        world.units[place].garrison.iter().map(|kept| (name(kept.kind), kept.want, kept.remaining)).collect()
    };
    // At tech level 1, then 2 while the first stands; the second stays second.
    assert_eq!(spawn(&mut world, &database, "Station", 1), Some(3));
    assert_eq!(garrison(&world, 2), [("Frigate".to_owned(), 2.0, 5.0)]);
    let built: Vec<&str> =
        world.units[2].build_list.iter().map(|&kind| database.types.at(kind).unwrap().name()).collect();
    assert_eq!(built, ["Frigate"]);
    assert_eq!(spawn(&mut world, &database, "Station", 1), Some(4));
    assert_eq!(garrison(&world, 3), [("Gunboat".to_owned(), 1.0, 1.0)]);
    assert_eq!(world.teams[0].station, Some(3));
    // Once it is dead, a station made for a team mate takes its place, at tech level 1 and 1 for the upgrade.
    world.units[2].dead = true;
    world.teams[0].upgrades.insert("Upgrade".to_owned());
    assert_eq!(spawn(&mut world, &database, "Station", 2), Some(5));
    assert_eq!(garrison(&world, 4), [("Gunboat".to_owned(), 1.0, 1.0)]);
    assert_eq!((world.teams[0].station, world.teams[1].station), (Some(5), None));
    // The neutral side's units build and keep nothing.
    assert_eq!(spawn(&mut world, &database, "Frigate", -1), Some(6));
    assert_eq!(
        (world.units[5].scan_timer, world.units[5].spawn_timer, world.units[5].spawn_delay),
        (0.480_406_943_592_242_9, 0.0, None)
    );
    let counted: Vec<_> = world.players.iter().map(|player| (player.pop, player.pop_cap, player.pop_extra)).collect();
    assert_eq!(counted, [(2.0, 20.0, 20.0), (0.0, 20.0, 20.0), (3.0, 7.0, 0.0)]);
    let levels: Vec<f64> = world.players.iter().map(|player| world.tech_level(&database, player)).collect();
    assert_eq!(levels, [3.0, 3.0, 1.0]);
    assert_eq!(world.random.draws(), 12);
}

#[test]
fn unknown_owners_make_nothing() {
    let database = database();
    let mut world = two_teams(&database);
    assert_eq!(spawn(&mut world, &database, "Wing", 42), None);
    assert_eq!(spawn(&mut world, &database, "Frigate", 42), None);
    assert_eq!((world.units.len(), world.next_id, world.random.draws()), (0, 1, 0));
}

fn object(kind: &str, player: i32, map_index: usize) -> MapObject {
    MapObject { kind: kind.to_owned(), player, map_index, ..MapObject::default() }
}

fn setup() -> Setup {
    let adjust = Adjust { health: 0.5, shield: 2.0, damage: 1.0, credit: 1.0, build_space: 1.0 };
    let ace = PlayerSetup { name: "Ace".to_owned(), ..PlayerSetup::default() };
    Setup {
        seed: 3,
        teams: vec![
            TeamSetup {
                faction: "Empire".to_owned(),
                spawn_points: vec![[5.0, 6.0, f64::NAN]],
                station: Some(2),
                ..TeamSetup::default()
            },
            TeamSetup { faction: "rebel".to_owned(), station: Some(0), ..TeamSetup::default() },
        ],
        players: vec![
            PlayerEntry {
                id: 4,
                team: 0,
                setup: ace,
                adjust: Some(adjust),
                upgrades: vec!["Upgrade".to_owned()],
                ..PlayerEntry::default()
            },
            PlayerEntry { id: 9, team: 1, campaign_tech: Some(3.0), ..PlayerEntry::default() },
        ],
        map_objects: vec![
            MapObject { roll: 0.1, x: 1.0, y: 2.0, ..object("frigate", 4, 0) },
            object("Missing", 4, 1),
            MapObject { z: 30.0, ..object("Station", 4, 2) },
            object("Gunboat", 42, 3),
            object("Station", 9, 4),
            object("Gunboat", -1, 6),
        ],
        ..Setup::default()
    }
}

#[test]
fn a_setup_places_the_maps_objects_and_names_each_teams_station() {
    let database = database();
    let world = World::set_up(&database, &setup()).unwrap();
    let units: Vec<_> = world.units.iter().map(|unit| (unit.id, unit.player, unit.map_index, unit.z)).collect();
    assert_eq!(units, [(1, 4, Some(0), 0.0), (2, 4, Some(2), 30.0), (3, 9, Some(4), 0.0), (4, -1, Some(6), 0.0)]);
    // Player 4's adjustment halves health and doubles shields, hardpoints' too.
    let frigate = &world.units[0];
    assert_eq!((frigate.health, frigate.max_health, frigate.shield, frigate.roll), (500.0, 500.0, 200.0, 0.1));
    let hardpoints: Vec<_> =
        frigate.hardpoints.iter().map(|hardpoint| (hardpoint.max_health, hardpoint.health)).collect();
    assert_eq!(hardpoints, [(50.0, 50.0), (100.0, 100.0)]);
    assert_eq!(world.units[1].health, 100.0);
    // The setup names the Rebels' station as the map's first object, whosever it is.
    let stations: Vec<_> = world.teams.iter().map(|team| (team.station, team.first_station)).collect();
    assert_eq!(stations, [(Some(2), Some(2)), (Some(1), Some(1))]);
    assert_eq!(world.teams[0].players, [4]);
    let points: Vec<[f64; 2]> = world.teams[0].spawn_points.iter().map(|&[x, y, _]| [x, y]).collect();
    assert_eq!(points, [[5.0, 6.0]]);
    assert!(world.teams[0].spawn_points[0][2].is_nan(), "a spawn point with no facing keeps none");
    let players: Vec<_> = world
        .players
        .iter()
        .map(|player| (player.name.as_str(), player.pop, player.pop_cap, player.pop_extra))
        .collect();
    assert_eq!(players, [("Ace", 2.0, 20.0, 10.0), ("Bot 9", 0.0, 10.0, 10.0)]);
    let levels: Vec<f64> = world.players.iter().map(|player| world.tech_level(&database, player)).collect();
    assert_eq!(levels, [3.0, 3.0]);
    let gunboat = database.object_type("Gunboat").unwrap().place();
    assert!(world.units[1..3].iter().all(|station| station.garrison.iter().map(|kept| kept.kind).eq([gunboat])));
    assert_eq!(world.random.draws(), 8);
}

#[test]
fn a_build_list_naming_a_faction_names_no_type_built_in_place() {
    let units = r#"
    <SpaceUnit Name="Yard"><Behavior>TACTICAL_BUILD_OBJECTS</Behavior><Tactical_Health>10</Tactical_Health>
      <Tactical_Buildable_Objects_Multiplayer>Rebel</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
    <SpaceUnit Name="Dock"><Behavior>TACTICAL_BUILD_OBJECTS</Behavior><Tactical_Health>10</Tactical_Health>
      <Tactical_Buildable_Objects_Multiplayer>Rebel, Turret</Tactical_Buildable_Objects_Multiplayer></SpaceUnit>
    <SpaceUnit Name="Rebel"><Tactical_Buildable_Constructed>Yes</Tactical_Buildable_Constructed></SpaceUnit>
    <SpaceUnit Name="Turret"><Tactical_Buildable_Constructed>Yes</Tactical_Buildable_Constructed></SpaceUnit>"#;
    let database = database_of("", units, FACTIONS);
    let pad = |name: &str| {
        let kind = database.object_type(name).unwrap();
        is_build_pad_type(&database, &kind, &kind.behaviors())
    };
    assert_eq!((pad("Yard"), pad("Dock")), (false, true));
}

#[test]
fn only_fighters_and_bombers_that_fly_as_fighters_take_the_craft_scale() {
    let units = r#"
    <SpaceUnit Name="Tie"><Behavior>FIGHTER_LOCOMOTOR</Behavior><CategoryMask>Fighter</CategoryMask></SpaceUnit>
    <SpaceUnit Name="Bomber"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Ship_Class>bomber</Ship_Class></SpaceUnit>
    <SpaceUnit Name="Gunship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><CategoryMask>Fighter</CategoryMask></SpaceUnit>
    <SpaceUnit Name="Shuttle"><Behavior>FIGHTER_LOCOMOTOR</Behavior><CategoryMask>Corvette</CategoryMask></SpaceUnit>"#;
    let database = database_of("", units, FACTIONS);
    let scales = |craft_scale: f64| -> Vec<f64> {
        let scale = |name: &str| {
            let kind = database.object_type(name).unwrap();
            craft_scale_for(&database, &kind, &kind.behaviors(), craft_scale)
        };
        ["Tie", "Bomber", "Gunship", "Shuttle"].into_iter().map(scale).collect()
    };
    assert_eq!(scales(2.0), [2.0, 2.0, 1.0, 1.0]);
    assert!([1.0, 0.0, f64::NAN, -3.0].into_iter().all(|craft_scale| scales(craft_scale) == [1.0; 4]));
}

#[test]
fn a_teams_bit_wraps_as_the_references_shift_does() {
    let database = database();
    let mut world = World::new(&database, [-1000.0; 2], [1000.0; 2], 7).unwrap();
    for _ in 0..34 {
        world.add_team("Empire");
    }
    let bits: Vec<i32> = world.teams[31..].iter().map(|team| team.bit).collect();
    assert_eq!(bits, [i32::MIN, 1, 2]);
}

#[test]
fn a_map_object_without_a_height_stands_at_0() {
    let mut setup = setup();
    setup.map_objects = vec![MapObject { z: f64::NAN, ..object("Frigate", 4, 0) }];
    let world = World::set_up(&database(), &setup).unwrap();
    assert_eq!(world.units[0].z, 0.0);
}

#[test]
fn a_setup_is_refused_where_the_reference_fails() {
    let database = database();
    let mut unknown = setup();
    unknown.teams[1].faction = "Nobody".to_owned();
    assert_eq!(World::set_up(&database, &unknown).err(), Some(Refused::UnknownFaction("Nobody".to_owned())));
    // A team of an unknown faction with no players is no failure.
    unknown.players.pop();
    assert!(World::set_up(&database, &unknown).is_ok());
    let without_neutral = database_with(r#"<Faction Name="Empire"/><Faction Name="Rebel"/>"#);
    let refused = World::set_up(&without_neutral, &setup()).err();
    assert_eq!(refused, Some(Refused::UnknownFaction("Neutral".to_owned())));
    let mut twice = setup();
    twice.players[1].id = 4;
    assert_eq!(World::set_up(&database, &twice).err(), Some(Refused::DuplicatePlayer(4)));
    let mut no_team = setup();
    no_team.players[1].team = 2;
    assert_eq!(World::set_up(&database, &no_team).err(), Some(Refused::UnknownTeam(2)));
}
