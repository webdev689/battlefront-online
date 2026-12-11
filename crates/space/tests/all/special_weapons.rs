//! Special weapons fired from off the map (`superweapon.js`): placed in a skirmish for each player numbered 0 or more
//! whose faction names them, at the map's first source or the middle, afresh each time; fired only charged, enabled
//! (in a skirmish, by the upgrades the team holds, which firing takes) and at a valid target (a live enemy or neutral,
//! no pad, of the categories named, a squadron's by its first fighter); their pulses, each a shot launched from the
//! weapon with no unit behind it at the hardpoint its own priority set picks, following the delay and stopping once
//! the target is dead or a squadron has no fighters; their charge and readiness again; the least pulses and recharge,
//! a bomb's heading and a projectile missing. Every value expected is the reference's own, on the same units.

use std::collections::BTreeMap;

use space::{Event, PlayerEntry, Setup, SpecialWeapon, TeamSetup, World, special_weapon_source};
use xml::{Database, PrioritySets};

use crate::moving::unit;

const UNITS: &str = r#"<Units>
<SpecialStructure Name="Ion_Cannon"><Is_Special_Weapon_In_Space>Yes</Is_Special_Weapon_In_Space>
<Special_Weapon_Index>1</Special_Weapon_Index><Special_Weapon_Target_Action_Index>2</Special_Weapon_Target_Action_Index>
<Projectile_Types>Ion_Blast</Projectile_Types><Projectile_Fire_Pulse_Count>3</Projectile_Fire_Pulse_Count>
<Projectile_Fire_Pulse_Delay_Seconds>0.5</Projectile_Fire_Pulse_Delay_Seconds>
<Projectile_Fire_Recharge_Seconds>10</Projectile_Fire_Recharge_Seconds>
<Special_Weapon_Valid_Targets>Frigate | fighter</Special_Weapon_Valid_Targets>
<Targeting_Fire_Inaccuracy_Fixed_Radius>20</Targeting_Fire_Inaccuracy_Fixed_Radius></SpecialStructure>
<SpecialStructure Name="Hyper_Gun"><Is_Special_Weapon_In_Space>Yes</Is_Special_Weapon_In_Space>
<Projectile_Types>Bomb_Shot</Projectile_Types><Projectile_Fire_Pulse_Count>-2</Projectile_Fire_Pulse_Count>
<Projectile_Fire_Recharge_Seconds>0.01</Projectile_Fire_Recharge_Seconds></SpecialStructure>
<SpecialStructure Name="Plain_Gun"><Is_Special_Weapon_In_Space>Yes</Is_Special_Weapon_In_Space>
<Projectile_Types>Ion_Blast</Projectile_Types></SpecialStructure>
<SpecialStructure Name="Dud_Gun"><Is_Special_Weapon_In_Space>Yes</Is_Special_Weapon_In_Space>
<Projectile_Types>Missing, Ion_Blast</Projectile_Types></SpecialStructure>
<SpecialStructure Name="Picky_Gun"><Is_Special_Weapon_In_Space>Yes</Is_Special_Weapon_In_Space>
<Projectile_Types>Ion_Blast</Projectile_Types><Targeting_Priority_Set>Spare</Targeting_Priority_Set></SpecialStructure>
<SpecialStructure Name="Not_Space"><Projectile_Types>Ion_Blast</Projectile_Types></SpecialStructure>
<SpaceProp Name="Source"><Behavior>DUMMY_SPECIAL_WEAPON_SOURCE</Behavior></SpaceProp>
<SpaceProp Name="Rock"><Behavior>SELECTABLE</Behavior></SpaceProp>
<SpaceUnit Name="Frigate_Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<CategoryMask>Frigate</CategoryMask><Max_Speed>2</Max_Speed></SpaceUnit>
<SpaceUnit Name="Corvette_Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<CategoryMask>Corvette</CategoryMask><Max_Speed>2</Max_Speed></SpaceUnit>
<SpaceUnit Name="Carrier_Ship"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<CategoryMask>Frigate</CategoryMask><HardPoints>HP_Shield, HP_Engine</HardPoints></SpaceUnit>
<SpaceUnit Name="Bomber_Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health>
<CategoryMask>Bomber</CategoryMask><Max_Speed>5</Max_Speed></SpaceUnit>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health>
<CategoryMask>Fighter</CategoryMask><Max_Speed>5</Max_Speed></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<Squadron Name="Mixed_Squadron"><Squadron_Units>Bomber_Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<UpgradeObject Name="Plain"/>
<UpgradeObject Name="Enabler"><Enable_Special_Weapons>Yes</Enable_Special_Weapons></UpgradeObject>
<UpgradeObject Name="Super"><Is_Skirmish_Tactical_Super_Weapon>Yes</Is_Skirmish_Tactical_Super_Weapon></UpgradeObject>
<Projectile Name="Ion_Blast"><Max_Speed>20</Max_Speed><Projectile_Damage>50</Projectile_Damage>
<Projectile_Category>Laser</Projectile_Category></Projectile>
<Projectile Name="Bomb_Shot"><Max_Speed>10</Max_Speed><Projectile_Damage>80</Projectile_Damage>
<Projectile_Category>Bomb</Projectile_Category></Projectile>
</Units>
"#;

const FACTIONS: &str = r#"<Factions><Faction Name="Empire">
<Standalone_Space_Maps_Special_Weapon_A> ion_cannon </Standalone_Space_Maps_Special_Weapon_A>
<Standalone_Space_Maps_Special_Weapon_B>Hyper_Gun</Standalone_Space_Maps_Special_Weapon_B></Faction>
<Faction Name="Rebel"><Standalone_Space_Maps_Special_Weapon_A>Not_Space</Standalone_Space_Maps_Special_Weapon_A>
<Standalone_Space_Maps_Special_Weapon_B>Dud_Gun</Standalone_Space_Maps_Special_Weapon_B></Faction>
<Faction Name="Neutral"/></Factions>
"#;

const HARDPOINTS: &str = r#"<HardPoints><HardPoint Name="HP_Shield"><Type>HARD_POINT_SHIELD_GENERATOR</Type></HardPoint>
<HardPoint Name="HP_Engine"><Type>HARD_POINT_ENGINE</Type></HardPoint></HardPoints>"#;

const PRIORITIES: &str = r#"<Priority_Sets><Priority_Set Name="Spare">
<Hard_Point_Exclusions>SHIELD_GENERATOR</Hard_Point_Exclusions></Priority_Set></Priority_Sets>"#;

fn files() -> BTreeMap<String, Vec<u8>> {
    [
        ("GameConstants.xml", "<GameConstants/>"),
        ("Factions.xml", FACTIONS),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>"),
        ("Units.xml", UNITS),
        ("HardPoints.xml", HARDPOINTS),
        ("TargetingPrioritySetFiles.xml", "<Files><File>Priorities.xml</File></Files>"),
        ("Priorities.xml", PRIORITIES),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.as_bytes().to_vec()))
    .collect()
}

fn database() -> Database {
    let files = files();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// The map's objects by type and place: where special weapons fire from.
fn source(database: &Database, objects: &[(&str, [f64; 3])]) -> Option<[f64; 3]> {
    let named = objects.iter().filter_map(|&(name, place)| Some((database.object_type(name)?.place(), place)));
    special_weapon_source(database, named.collect::<Vec<_>>())
}

/// Players 1 and 3 of the Empire, 2 of the Rebels, in a skirmish or not, special weapons firing from a source given.
fn world(database: &Database, skirmish: bool, source: Option<[f64; 3]>) -> World {
    world_of(database, skirmish, source, &[(1, 0), (2, 1), (3, 0)])
}

/// Players by their number and team, the Empire's 0 and the Rebels' 1, the fog off and the priority sets read.
fn world_of(database: &Database, skirmish: bool, source: Option<[f64; 3]>, players: &[(i32, i32)]) -> World {
    let player = |&(id, team)| PlayerEntry { id, team, ..PlayerEntry::default() };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        skirmish,
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: players.iter().map(player).collect(),
        special_weapon_source: source,
        ..Setup::default()
    };
    let mut world = World::set_up(database, &setup).unwrap();
    world.fog = false;
    let files = files();
    world.priority_sets = PrioritySets::load(&|path| files.get(path).cloned());
    world
}

/// A special weapon: its type, player, place, index, announcements' place and the categories it may be fired at.
type Placed = (String, i32, [f64; 3], f64, f64, Vec<String>);

fn placed(database: &Database, world: &World) -> Vec<Placed> {
    let one = |weapon: &SpecialWeapon| {
        let name = database.types.at(weapon.kind).unwrap().name().to_owned();
        (name, weapon.player, [weapon.x, weapon.y, weapon.z], weapon.index, weapon.action, weapon.valid.clone())
    };
    world.special_weapons.iter().map(one).collect()
}

/// When a special weapon last fired and is ready, the pulses left, when the next is due and the seconds between them,
/// its target and its projectile.
type State = (f64, f64, f64, f64, f64, Option<u32>, Option<String>);

fn state(database: &Database, weapon: &SpecialWeapon) -> State {
    let projectile = weapon.projectile.map(|place| database.types.at(place).unwrap().name().to_owned());
    (weapon.fired_at, weapon.ready_at, weapon.left, weapon.next_at, weapon.delay, weapon.target, projectile)
}

/// A shot in flight: where it is, its speed, its target, the player it is of, the unit it is from, its team and its
/// damage.
type Flying = ([f64; 3], [f64; 3], Option<u32>, i32, Option<u32>, i32, f64);

fn shots(world: &World) -> Vec<Flying> {
    let one = |shot: &space::Shot| {
        let row = &world.shots[shot.row];
        ([row.x, row.y, row.z], [row.vx, row.vy, row.vz], shot.target, shot.owner, shot.from, shot.team, shot.damage)
    };
    world.projectiles.iter().map(one).collect()
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

#[test]
fn a_skirmish_places_each_players_special_weapons_in_space_at_the_maps_first_source() {
    let database = database();
    let objects = [("Rock", [1.0, 2.0, 3.0]), ("Source", [100.0, 200.0, f64::NAN]), ("Source", [5.0; 3])];
    let at = source(&database, &objects);
    assert_eq!(at, Some([100.0, 200.0, 0.0]));
    assert_eq!(source(&database, &[("Rock", [1.0, 2.0, 3.0])]), None);
    let ion = |player, place| ("Ion_Cannon".to_owned(), player, place, 1.0, 2.0, names(&["FRIGATE", "FIGHTER"]));
    let hyper = |player, place| ("Hyper_Gun".to_owned(), player, place, 0.0, 0.0, Vec::new());
    let dud = |player, place| ("Dud_Gun".to_owned(), player, place, 0.0, 0.0, Vec::new());
    let all = |place| vec![ion(1, place), hyper(1, place), dud(2, place), ion(3, place), hyper(3, place)];
    assert_eq!(placed(&database, &world(&database, true, at)), all([100.0, 200.0, 0.0]));
    assert_eq!(placed(&database, &world(&database, true, None)), all([0.0; 3]));
    let outside = world(&database, false, at);
    assert_eq!((outside.special_weapons.len(), outside.special_weapon_source), (0, at));
}

#[test]
fn placing_again_starts_afresh_and_passes_over_a_player_numbered_below_0() {
    let database = database();
    let at = source(&database, &[("Source", [100.0, 200.0, 0.0])]);
    let mut again = world_of(&database, true, at, &[(1, 0), (2, 1), (3, 0), (-2, 0)]);
    again.place_special_weapons(&database);
    let first = placed(&database, &world(&database, true, at));
    assert_eq!((first.len(), placed(&database, &again)), (5, first));
}

/// A ship of a type for a player at a place, by number.
fn ship(world: &mut World, database: &Database, name: &str, player: i32, [x, y]: [f64; 2]) -> u32 {
    let place = unit(world, database, name, player, [x, y, 0.0]);
    world.units[place].id
}

/// A special weapon of a type for a player at a place, put in the world.
fn put(world: &mut World, database: &Database, name: &str, player: i32, at: [f64; 3]) {
    world.special_weapons.push(SpecialWeapon::new(&database.object_type(name).unwrap(), player, at));
}

/// Every special weapon's turn.
fn update(world: &mut World, database: &Database) {
    for weapon in 0..world.special_weapons.len() {
        world.update_special(database, weapon);
    }
}

#[test]
fn a_special_weapon_fires_only_charged_enabled_and_at_a_valid_target_and_takes_the_upgrades_that_let_it() {
    let database = database();
    let at = source(&database, &[("Source", [100.0, 200.0, 0.0])]);
    let mut world = world(&database, true, at);
    let enemy = ship(&mut world, &database, "Frigate_Ship", 2, [1000.0, 500.0]);
    let ally = ship(&mut world, &database, "Frigate_Ship", 3, [900.0, 0.0]);
    let corvette = ship(&mut world, &database, "Corvette_Ship", 2, [800.0, 0.0]);
    let dead = ship(&mut world, &database, "Frigate_Ship", 2, [700.0, 0.0]);
    let pad = ship(&mut world, &database, "Frigate_Ship", 2, [600.0, 0.0]);
    assert_eq!([enemy, ally, corvette, dead, pad], [1, 2, 3, 4, 5]);
    world.units[3].dead = true;
    world.units[4].is_pad = true;
    world.events.clear();
    world.time = 2.0;
    assert_eq!(world.fire_special(&database, 0, enemy), Some("Purchase a special weapon upgrade"));
    world.team_mut(0).unwrap().upgrades.extend(names(&["Plain", "Enabler", "Super"]));
    let answers = [ally, corvette, dead, pad, u32::MAX].map(|target| world.fire_special(&database, 0, target));
    assert_eq!(answers, [Some("Not a valid target"); 5]);
    assert_eq!(world.fire_special(&database, 0, enemy), None);
    let left: Vec<&String> = world.team(0).unwrap().upgrades.iter().collect();
    assert_eq!(left, ["Plain"]);
    let fired = (2.0, 12.0, 2.0, 2.5, 0.5, Some(1), Some("Ion_Blast".to_owned()));
    assert_eq!(state(&database, &world.special_weapons[0]), fired);
    let speed = [575.112_843_077_398_8, 170.247_005_356_596_87, -16.160_906_365_115_235];
    assert_eq!(shots(&world), [([100.0, 200.0, 0.0], speed, Some(1), 1, None, 0, 50.0)]);
    assert_eq!(world.events, [Event::SpecialWeaponFired { weapon: 0, target: 1 }]);
    assert_eq!(world.fire_special(&database, 0, enemy), Some("Not ready"));
    assert_eq!(world.special_weapons[0].charge(7.0), 0.5);
    world.time = 12.0;
    update(&mut world, &database);
    let ion = &world.special_weapons[0];
    assert_eq!((ion.ready_at, ion.charge(12.0), world.events.len()), (12.0, 1.0, 1));
    assert_eq!(world.fire_special(&database, 0, enemy), Some("Purchase a special weapon upgrade"));
    assert_eq!(world.fire_special(&database, 3, enemy), Some("Purchase a special weapon upgrade"));
}

#[test]
fn pulses_follow_the_delay_and_stop_once_the_target_is_dead_and_the_weapon_is_ready_again_after_its_recharge() {
    let database = database();
    let mut world = world(&database, false, None);
    let enemy = ship(&mut world, &database, "Frigate_Ship", 2, [1000.0, 0.0]);
    put(&mut world, &database, "Ion_Cannon", 1, [0.0, 0.0, 50.0]);
    world.events.clear();
    world.time = 1.0;
    assert_eq!(world.fire_special(&database, 0, enemy), None);
    let mut pulses = Vec::new();
    for _ in 0..5 {
        world.time += 0.25;
        update(&mut world, &database);
        let ion = &world.special_weapons[0];
        pulses.push((world.time, world.projectiles.len(), ion.left, ion.next_at));
    }
    let due = [(1.25, 1, 2.0, 1.5), (1.5, 2, 1.0, 2.0), (1.75, 2, 1.0, 2.0), (2.0, 3, 0.0, 2.5), (2.25, 3, 0.0, 2.5)];
    assert_eq!(pulses, due);
    let shot = |speed| ([0.0, 0.0, 50.0], speed, Some(1), 1, None, 0, 50.0);
    let speeds = [
        [598.744_059_969_044, -8.894_183_332_171_218, -37.768_295_627_940_18],
        [597.982_174_844_832_5, 18.122_361_704_389_654, -45.704_469_957_538_166],
        [599.806_360_343_784_7, -12.918_453_967_047_974, -8.089_724_237_765_71],
    ];
    assert_eq!(shots(&world), speeds.map(shot));
    world.time = 11.0;
    update(&mut world, &database);
    let online = [Event::SpecialWeaponFired { weapon: 0, target: 1 }, Event::SpecialWeaponOnline { weapon: 0 }];
    assert_eq!((world.special_weapons[0].ready_at, world.events.clone()), (0.0, online.to_vec()));
    assert_eq!(world.fire_special(&database, 0, enemy), None);
    world.time += 0.5;
    world.units[0].dead = true;
    world.update_special(&database, 0);
    assert_eq!((world.projectiles.len(), world.special_weapons[0].left), (4, 0.0));
}

#[test]
fn a_squadron_is_fired_at_through_its_first_fighter_and_its_pulses_stop_once_it_has_none() {
    let database = database();
    let mut world = world(&database, false, None);
    let kind = database.object_type("Wing_Squadron").unwrap();
    let squad = world.spawn(&database, &kind, 2, [1500.0, 0.0, 0.0]).unwrap();
    put(&mut world, &database, "Ion_Cannon", 1, [0.0; 3]);
    let place = world.squad_place(squad).unwrap();
    assert_eq!((squad, world.squads[place].fighters.clone()), (1, vec![2, 3]));
    assert_eq!(world.fire_special(&database, 0, squad), None);
    let speed = [599.884_233_507_537_7, -6.886_509_172_425_193_4, 9.564_642_204_081_38];
    assert_eq!(shots(&world), [([0.0; 3], speed, Some(2), 1, None, 0, 50.0)]);
    world.squads[place].fighters.clear();
    world.time += 0.5;
    world.update_special(&database, 0);
    assert_eq!((world.projectiles.len(), world.special_weapons[0].left), (1, 0.0));
}

#[test]
fn a_neutral_is_a_valid_target_and_pulses_and_recharge_have_their_least_and_a_bomb_heads_as_the_weapon_heads() {
    let database = database();
    let mut world = world(&database, false, None);
    let enemy = ship(&mut world, &database, "Frigate_Ship", 2, [0.0, 800.0]);
    for name in ["Hyper_Gun", "Plain_Gun", "Dud_Gun"] {
        put(&mut world, &database, name, 2, [10.0, 20.0, 30.0]);
    }
    let target = ship(&mut world, &database, "Frigate_Ship", -1, [0.0, -800.0]);
    assert_eq!([enemy, target], [1, 2]);
    world.time = 3.0;
    let answers: Vec<Option<&str>> = (0..3).map(|weapon| world.fire_special(&database, weapon, target)).collect();
    assert_eq!(answers, [None, None, Some("No projectile")]);
    let states: Vec<State> = world.special_weapons.iter().map(|weapon| state(&database, weapon)).collect();
    let fired = |ready, name: &str| (3.0, ready, 0.0, 3.0, 0.0, Some(2), Some(name.to_owned()));
    assert_eq!(states, [fired(3.1, "Bomb_Shot"), fired(33.0, "Ion_Blast"), (0.0, 0.0, 0.0, 0.0, 0.0, None, None)]);
    let speed = [-7.311_638_219_992_389, -599.554_334_039_375_9, -21.934_914_659_977_167];
    let flying = [
        ([10.0, 20.0, 30.0], [300.0, 0.0, 0.0], Some(2), 2, None, 1, 80.0),
        ([10.0, 20.0, 30.0], speed, Some(2), 2, None, 1, 50.0),
    ];
    assert_eq!(shots(&world), flying);
}

#[test]
fn a_squadron_of_two_types_is_judged_by_its_first_fighter() {
    let database = database();
    let mut world = world(&database, false, None);
    let kind = database.object_type("Mixed_Squadron").unwrap();
    let squad = world.spawn(&database, &kind, 2, [1500.0, 0.0, 0.0]).unwrap();
    put(&mut world, &database, "Ion_Cannon", 1, [0.0; 3]);
    let place = world.squad_place(squad).unwrap();
    let fighters: Vec<(u32, String)> = world.squads[place]
        .fighters
        .iter()
        .map(|&id| (id, database.types.at(world.unit(id).unwrap().kind).unwrap().name().to_owned()))
        .collect();
    assert_eq!((squad, fighters), (1, vec![(2, "Bomber_Wing".to_owned()), (3, "Wing".to_owned())]));
    assert_eq!(world.fire_special(&database, 0, squad), Some("Not a valid target"));
}

#[test]
fn a_shot_at_a_ship_aims_at_the_hardpoint_the_weapons_own_priority_set_picks() {
    let database = database();
    let mut world = world(&database, false, None);
    let carrier = ship(&mut world, &database, "Carrier_Ship", 2, [800.0, 0.0]);
    put(&mut world, &database, "Picky_Gun", 1, [0.0; 3]);
    put(&mut world, &database, "Plain_Gun", 1, [0.0; 3]);
    assert_eq!([0, 1].map(|weapon| world.fire_special(&database, weapon, carrier)), [None; 2]);
    let aimed: Vec<Option<usize>> = world.projectiles.iter().map(|shot| shot.target_hardpoint).collect();
    assert_eq!(aimed, [Some(1), Some(0)]);
    let shot = ([0.0; 3], [600.0, 0.0, 0.0], Some(carrier), 1, None, 0, 50.0);
    assert_eq!((carrier, shots(&world)), (1, vec![shot; 2]));
}
