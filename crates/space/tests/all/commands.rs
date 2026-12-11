//! A player's commands (`commands.js`'s `execute`) on a database built here: each acts only on the player's own that
//! live, its points held within the battle and numbers not finite taken as 0; what each answers; and what a player
//! fires at will (`superweapon.js`'s `playerSpecial`, `specialTargets`): their special weapon, else their station's
//! hardpoint fired by hand (`assignManual`). Every value expected is the reference's own: its `execute` on the same
//! units.

use std::collections::BTreeMap;

use xml::Database;

use space::{
    Answer, Barred, Command, Event, Order, OrderKind, PlayerEntry, PlayerSetup, PlayerSpecial, Refusal, Setup,
    TeamSetup, Unbuildable, Why, World, faction_weapon_index,
};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Frigate"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>4</Max_Speed><Max_Rate_Of_Turn>2</Max_Rate_Of_Turn><Space_Layer>Frigate</Space_Layer>
<CategoryMask>Frigate</CategoryMask><Population_Value>1</Population_Value><Build_Cost_Credits>100</Build_Cost_Credits>
</SpaceUnit>
<SpaceUnit Name="Corvette"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>4</Max_Speed><CategoryMask>Corvette</CategoryMask><Population_Value>1</Population_Value>
<Build_Cost_Credits>100</Build_Cost_Credits></SpaceUnit>
<SpaceUnit Name="Hunter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>2</Max_Speed><Space_Layer>Frigate</Space_Layer><Unit_Abilities_Data SubObjectList="Yes">
<Unit_Ability><Type>HUNT</Type></Unit_Ability>
<Unit_Ability><Type>TURBO</Type><Supports_Autofire>Yes</Supports_Autofire>
<Mod_Multiplier>MAX_SPEED_MULTIPLIER, 1.5</Mod_Multiplier></Unit_Ability>
<Unit_Ability><Type>LURE</Type><Supports_Autofire>Yes</Supports_Autofire></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Drifter"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>2</Max_Speed><Space_Layer> </Space_Layer><Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>HUNT</Type></Unit_Ability>
</Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Buoy"><Tactical_Health>50</Tactical_Health></SpaceUnit>
<SpaceUnit Name="Respawner"><Tactical_Health>50</Tactical_Health>
<Tactical_Respawn_Time_In_Secs>20</Tactical_Respawn_Time_In_Secs></SpaceUnit>
<SpaceUnit Name="Platform"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health>
<Max_Speed>1</Max_Speed><CategoryMask>Structure</CategoryMask></SpaceUnit>
<SpaceUnit Name="Ion"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>100</Tactical_Health><Max_Speed>2</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>ION_CANNON_SHOT</Type>
<Projectile_Types_Override>Bolt</Projectile_Types_Override></Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<SpaceUnit Name="Mine_Pad"><Behavior>CAPTURE_POINT</Behavior></SpaceUnit>
<StarBase Name="Station"><Tactical_Health>1000</Tactical_Health><HardPoints>HP_Gen, HP_Hand</HardPoints>
<Tactical_Buildable_Objects_Multiplayer>Empire, Frigate, Corvette, Rebel, Frigate, Corvette
</Tactical_Buildable_Objects_Multiplayer></StarBase>
<SpaceUnit Name="Wing"><Behavior>FIGHTER_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health><Max_Speed>5</Max_Speed>
<Unit_Abilities_Data SubObjectList="Yes"><Unit_Ability><Type>TURBO</Type><Supports_Autofire>Yes</Supports_Autofire>
<Mod_Multiplier>MAX_SPEED_MULTIPLIER, 1.5</Mod_Multiplier>
</Unit_Ability></Unit_Abilities_Data></SpaceUnit>
<Squadron Name="Wing_Squadron"><Squadron_Units>Wing, Wing</Squadron_Units><Squadron_Offsets>0, 0</Squadron_Offsets>
<Squadron_Offsets>-20, 20</Squadron_Offsets></Squadron>
<SpecialStructure Name="Ion_Cannon"><Is_Special_Weapon_In_Space>Yes</Is_Special_Weapon_In_Space>
<Special_Weapon_Index>1</Special_Weapon_Index><Projectile_Types>Bolt</Projectile_Types>
<Special_Weapon_Valid_Targets>Frigate</Special_Weapon_Valid_Targets></SpecialStructure>
<UpgradeObject Name="Enabler"><Enable_Special_Weapons>Yes</Enable_Special_Weapons></UpgradeObject>
<MarkerObject Name="Beacon_E"><Beacon_Lifetime_In_Secs>3</Beacon_Lifetime_In_Secs></MarkerObject>
<Projectile Name="Bolt"><Max_Speed>20</Max_Speed><Projectile_Damage>10</Projectile_Damage></Projectile>
</Units>"#;

const HARDPOINTS: &str = r#"<HardPoints><HardPoint Name="HP_Gen"><Type>HARD_POINT_SHIELD_GENERATOR</Type>
<Health>100</Health></HardPoint>
<HardPoint Name="HP_Hand"><Type>HARD_POINT_WEAPON_LASER</Type><Health>100</Health>
<Fire_Projectile_Type>Bolt</Fire_Projectile_Type><Fire_Cone_Width>360</Fire_Cone_Width>
<Fire_Range_Distance>1000</Fire_Range_Distance><Requires_Manual_Target_Assignment>Yes</Requires_Manual_Target_Assignment>
<Manual_Hardpoint_Firing_Cooldown_Secs>4</Manual_Hardpoint_Firing_Cooldown_Secs>
<Fire_Category_Restrictions>Corvette</Fire_Category_Restrictions></HardPoint></HardPoints>"#;

const FACTIONS: &str = r#"<Factions><Faction Name="Empire"><Multiplayer_Beacon_Type>beacon_e</Multiplayer_Beacon_Type>
<Standalone_Space_Maps_Special_Weapon_A> Ion_Cannon </Standalone_Space_Maps_Special_Weapon_A></Faction>
<Faction Name="Rebel"><Benefits_From_Corruption>Yes</Benefits_From_Corruption></Faction>
<Faction Name="Neutral"/></Factions>"#;

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", "<GameConstants><BeaconPlaceDelay>2000</BeaconPlaceDelay></GameConstants>"),
        ("Factions.xml", FACTIONS),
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

/// The Empire's players 1 and 3 and the Rebels' player 2, each with room for 20 and 10,000 credits, the fog off; in
/// a skirmish, special weapons fire from the centre.
fn world(database: &Database, skirmish: bool) -> World {
    let player = |id, team| {
        let setup = PlayerSetup { pop_cap: 20.0, credits: 10_000.0, ..PlayerSetup::default() };
        PlayerEntry { id, team, setup, ..PlayerEntry::default() }
    };
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        skirmish,
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![player(1, 0), player(2, 1), player(3, 0)],
        special_weapon_source: skirmish.then_some([0.0; 3]),
        ..Setup::default()
    };
    let mut world = World::set_up(database, &setup).unwrap();
    world.fog = false;
    world
}

/// A unit or squadron of a type for a player, by its number.
fn spawn(world: &mut World, database: &Database, name: &str, player: i32, x: f64, y: f64) -> u32 {
    let id = world.spawn(database, &database.object_type(name).unwrap(), player, [x, y, 0.0]).unwrap();
    if let Some(place) = world.place_of(id) {
        world.units[place].z = 0.0;
    }
    id
}

fn unit(world: &World, id: u32) -> usize {
    world.place_of(id).unwrap()
}

fn order(world: &World, id: u32) -> Order {
    world.squad(id).map_or_else(|| world.units[unit(world, id)].order, |squad| squad.order)
}

/// Whether each of a unit's abilities is on, and fires by itself.
fn abilities(world: &World, id: u32) -> Vec<(bool, bool)> {
    world.units[unit(world, id)].abilities.iter().map(|state| (state.active, state.auto)).collect()
}

#[test]
fn units_are_placed_by_the_player_s_own_that_move_at_points_held_within_the_battle() {
    let database = database();
    let mut world = world(&database, false);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 500.0, 0.0);
    let dead = spawn(&mut world, &database, "Frigate", 1, 0.0, 500.0);
    let buoy = spawn(&mut world, &database, "Buoy", 1, 0.0, -500.0);
    let squad = spawn(&mut world, &database, "Wing_Squadron", 1, -500.0, 0.0);
    let place = unit(&world, dead);
    world.units[place].dead = true;
    let placed = [(frigate, 1e9, f64::NAN), (enemy, 0.0, 0.0), (dead, 0.0, 0.0), (buoy, 0.0, 0.0), (0, 0.0, 0.0)];
    let placed = [placed.as_slice(), &[(999, 0.0, 0.0), (squad, -1e9, 50.0)]].concat();
    let command = Command::Placed { placed, heading: f64::INFINITY, attack: false };
    assert_eq!(world.execute(&database, 1, &command), Answer::Nothing);
    let moved = |order: Order| (order.kind, order.point, order.face, order.group);
    // The point is held within the battle, and a move then 100 within its edge.
    assert_eq!(moved(order(&world, frigate)), (OrderKind::Move, Some([19_900.0, 0.0]), Some(0.0), 2.0));
    assert_eq!(moved(order(&world, squad)), (OrderKind::Move, Some([-19_900.0, 50.0]), None, 2.0));
    for left in [enemy, dead, buoy] {
        assert_eq!(order(&world, left).kind, OrderKind::Idle);
    }
}

#[test]
fn a_move_orders_the_player_s_own_that_move_or_are_armed_and_ends_their_hunt() {
    let database = database();
    let mut world = world(&database, false);
    let hunter = spawn(&mut world, &database, "Hunter", 1, 0.0, 0.0);
    let buoy = spawn(&mut world, &database, "Buoy", 1, 0.0, -500.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 500.0, 0.0);
    let hunt = Command::Ability { units: vec![hunter], kind: "HUNT".to_owned(), on: true, target: 0, point: None };
    assert_eq!(world.execute(&database, 1, &hunt), Answer::Used);
    assert!(abilities(&world, hunter)[0].0);
    let to = |attack| Command::Move {
        units: vec![hunter, buoy, enemy],
        x: 300.0,
        y: 0.0,
        attack,
        waypoint: false,
        fast: true,
    };
    assert_eq!(world.execute(&database, 1, &to(false)), Answer::Nothing);
    let given = order(&world, hunter);
    assert_eq!((given.kind, given.through), (OrderKind::Move, 28));
    assert!(!abilities(&world, hunter)[0].0);
    assert_eq!([order(&world, buoy).kind, order(&world, enemy).kind], [OrderKind::Idle; 2]);
    // Fast and attacking, it passes through no fields.
    world.execute(&database, 1, &to(true));
    let given = order(&world, hunter);
    assert_eq!((given.kind, given.through), (OrderKind::AttackMove, 0));
    // A waypoint is added after the move under way; another move takes its place.
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 900.0);
    let to = |x, waypoint| Command::Move { units: vec![frigate], x, y: 900.0, attack: false, waypoint, fast: false };
    world.execute(&database, 1, &to(2000.0, false));
    let first = order(&world, frigate).point;
    world.execute(&database, 1, &to(4000.0, true));
    assert_eq!((order(&world, frigate).point, world.units[unit(&world, frigate)].queue.len()), (first, 1));
    world.execute(&database, 1, &to(4000.0, false));
    assert!(world.units[unit(&world, frigate)].queue.is_empty());
}

#[test]
fn facing_turns_the_player_s_ships_alone_dropping_their_queues_and_ending_their_hunt() {
    let database = database();
    let mut world = world(&database, false);
    let hunter = spawn(&mut world, &database, "Hunter", 1, 0.0, 0.0);
    let station = spawn(&mut world, &database, "Station", 1, 2000.0, 0.0);
    let squad = spawn(&mut world, &database, "Wing_Squadron", 1, -500.0, 0.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 500.0, 0.0);
    let platform = spawn(&mut world, &database, "Platform", 1, 0.0, 900.0);
    let moving = &world.units[unit(&world, platform)];
    assert_eq!((moving.is_mobile, moving.size_class), (true, "STRUCTURE"));
    world.use_ability(&database, hunter, "HUNT", true, None).unwrap();
    let place = unit(&world, hunter);
    world.units[place].queue.push(Order::of(OrderKind::Move));
    let command = Command::Face { units: vec![hunter, station, squad, enemy, platform], heading: 7.0 };
    assert_eq!(world.execute(&database, 1, &command), Answer::Nothing);
    let given = order(&world, hunter);
    assert_eq!((given.kind, given.face), (OrderKind::Idle, Some(0.716_814_692_820_413_5)));
    assert!(world.units[place].queue.is_empty());
    assert!(!abilities(&world, hunter)[0].0);
    for left in [station, squad, enemy, platform] {
        assert_eq!(order(&world, left).face, None);
    }
    // A heading not finite faces 0.
    world.execute(&database, 1, &Command::Face { units: vec![hunter], heading: f64::NAN });
    assert_eq!(order(&world, hunter).face, Some(0.0));
}

#[test]
fn an_attack_is_at_an_enemy_and_no_pad_at_the_hardpoint_given_where_the_target_has_it() {
    let database = database();
    let mut world = world(&database, false);
    let squad = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 0.0);
    let ally = spawn(&mut world, &database, "Frigate", 3, 0.0, 500.0);
    let pad = spawn(&mut world, &database, "Mine_Pad", 2, 500.0, 500.0);
    let rock = spawn(&mut world, &database, "Buoy", -1, -500.0, 500.0);
    let station = spawn(&mut world, &database, "Station", 2, 1500.0, 0.0);
    let buoy = spawn(&mut world, &database, "Buoy", 1, 0.0, -500.0);
    let attack = |target, hardpoint| Command::Attack { units: vec![squad], target, hardpoint };
    for target in [ally, pad, rock, 0, 999] {
        world.execute(&database, 1, &attack(target, None));
        assert_eq!(order(&world, squad).kind, OrderKind::Idle);
    }
    // One of the map's that would come back may be attacked.
    let respawner = spawn(&mut world, &database, "Respawner", -1, -500.0, -500.0);
    world.execute(&database, 1, &attack(respawner, None));
    assert_eq!(order(&world, squad).kind, OrderKind::Idle);
    let at = unit(&world, respawner);
    world.units[at].map_index = Some(0);
    world.execute(&database, 1, &attack(respawner, None));
    assert_eq!((order(&world, squad).kind, order(&world, squad).target), (OrderKind::Attack, Some(respawner)));
    // One with nothing that moves or fires orders none.
    world.execute(&database, 1, &Command::Attack { units: vec![buoy], target: station, hardpoint: None });
    assert_eq!(order(&world, buoy).kind, OrderKind::Idle);
    let aimed = |world: &World| (order(world, squad).kind, order(world, squad).target, order(world, squad).hardpoint);
    assert_eq!(world.execute(&database, 1, &attack(station, Some(1.0))), Answer::Nothing);
    assert_eq!(aimed(&world), (OrderKind::Attack, Some(station), Some((station, 1))));
    for hardpoint in [Some(1.5), Some(2.0), Some(-1.0), Some(f64::NAN), None] {
        world.execute(&database, 1, &attack(station, hardpoint));
        assert_eq!(aimed(&world), (OrderKind::Attack, Some(station), None));
    }
}

#[test]
fn a_guard_is_of_an_ally_named_else_of_a_point() {
    let database = database();
    let mut world = world(&database, false);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 0.0);
    let ally = spawn(&mut world, &database, "Frigate", 3, 0.0, 500.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 500.0, 0.0);
    let guard = |target| Command::Guard { units: vec![frigate], target, x: 1e9, y: 30.0 };
    for target in [enemy, 999] {
        assert_eq!(world.execute(&database, 1, &guard(target)), Answer::Nothing);
        assert_eq!(order(&world, frigate).kind, OrderKind::Idle);
    }
    world.execute(&database, 1, &guard(ally));
    assert_eq!((order(&world, frigate).kind, order(&world, frigate).target), (OrderKind::Guard, Some(ally)));
    world.execute(&database, 1, &guard(0));
    assert_eq!((order(&world, frigate).kind, order(&world, frigate).target), (OrderKind::Guard, None));
}

#[test]
fn a_stop_ends_the_hunt_of_ships_on_a_layer_alone() {
    let database = database();
    let mut world = world(&database, false);
    let hunter = spawn(&mut world, &database, "Hunter", 1, 0.0, 0.0);
    let drifter = spawn(&mut world, &database, "Drifter", 1, 0.0, 500.0);
    for id in [hunter, drifter] {
        world.use_ability(&database, id, "HUNT", true, None).unwrap();
        world.execute(
            &database,
            1,
            &Command::Move { units: vec![id], x: 900.0, y: 0.0, attack: false, waypoint: false, fast: false },
        );
        world.use_ability(&database, id, "HUNT", true, None).unwrap();
    }
    assert_eq!(world.execute(&database, 1, &Command::Stop { units: vec![hunter, drifter] }), Answer::Nothing);
    assert_eq!([order(&world, hunter).kind, order(&world, drifter).kind], [OrderKind::Idle; 2]);
    assert_eq!([abilities(&world, hunter)[0].0, abilities(&world, drifter)[0].0], [false, true]);
}

#[test]
fn a_repair_is_of_a_worn_hardpoint_of_a_station_of_the_player_s_team() {
    let database = database();
    let mut world = world(&database, false);
    let station = spawn(&mut world, &database, "Station", 2, 0.0, 0.0);
    let place = unit(&world, station);
    world.units[place].hardpoints[0].health = 40.0;
    let repair = |target, hardpoint| Command::Repair { target, hardpoint };
    // An enemy's station, or none: nothing, and none repaired.
    for (player, target) in [(1, station), (2, 0), (2, 999)] {
        assert_eq!(world.execute(&database, player, &repair(target, 0.0)), Answer::Nothing);
    }
    assert!(world.repairs.is_empty());
    assert_eq!(world.execute(&database, 2, &repair(station, f64::NAN)), Answer::Nothing);
    assert_eq!(world.repairs.iter().copied().collect::<Vec<_>>(), [(station, 0)]);
    for hardpoint in [0.0, 1.0, 0.5, -1.0, 9.0] {
        assert_eq!(world.execute(&database, 2, &repair(station, hardpoint)), Answer::Refused(Why::NothingToRepair));
    }
}

#[test]
fn an_ability_is_used_by_those_of_the_player_s_own_that_hold_it_where_any_may_else_the_first_refusal() {
    let database = database();
    let mut world = world(&database, false);
    let [first, second] = [0.0, 500.0].map(|y| spawn(&mut world, &database, "Hunter", 1, 0.0, y));
    let frigate = spawn(&mut world, &database, "Frigate", 1, 0.0, 900.0);
    let ability =
        |units: Vec<u32>, target| Command::Ability { units, kind: "HUNT".to_owned(), on: true, target, point: None };
    assert_eq!(world.execute(&database, 1, &ability(vec![frigate], 0)), Answer::Nothing);
    assert_eq!(world.execute(&database, 2, &ability(vec![first], 0)), Answer::Nothing);
    assert_eq!(world.execute(&database, 1, &ability(vec![first], 999)), Answer::Refused(Why::NotAValidTarget));
    let [one, two] = [first, second].map(|id| unit(&world, id));
    world.units[one].abilities[0].cooldown = 2.5;
    world.units[two].abilities[0].cooldown = 0.4;
    let refused = Answer::Refused(Why::Ability(Refusal::Recharging(3.0)));
    assert_eq!(world.execute(&database, 1, &ability(vec![frigate, first, second], 0)), refused);
    world.units[two].abilities[0].cooldown = 0.0;
    assert_eq!(world.execute(&database, 1, &ability(vec![first, second], 0)), Answer::Used);
    assert_eq!([abilities(&world, first)[0].0, abilities(&world, second)[0].0], [false, true]);
}

#[test]
fn an_ability_used_at_a_unit_beyond_its_reach_closes_on_it_first() {
    let database = database();
    let mut world = world(&database, false);
    let ion = spawn(&mut world, &database, "Ion", 1, 0.0, 0.0);
    let enemy = spawn(&mut world, &database, "Frigate", 2, 3000.0, 0.0);
    let kind = "ION_CANNON_SHOT".to_owned();
    let shot = Command::Ability { units: vec![ion], kind, on: true, target: enemy, point: None };
    assert_eq!(world.execute(&database, 1, &shot), Answer::Used);
    assert_eq!((order(&world, ion).kind, order(&world, ion).target), (OrderKind::Attack, Some(enemy)));
    let pending = world.units[unit(&world, ion)].pending_ability.as_ref().map(|pending| pending.target);
    assert_eq!(pending, Some(enemy));
}

#[test]
fn autofire_sets_every_ability_of_the_player_s_units_that_may_and_auto_the_first_of_a_kind() {
    let database = database();
    let mut world = world(&database, false);
    let hunter = spawn(&mut world, &database, "Hunter", 1, 0.0, 0.0);
    let squad = spawn(&mut world, &database, "Wing_Squadron", 1, 0.0, 500.0);
    let enemy = spawn(&mut world, &database, "Hunter", 2, 500.0, 0.0);
    let fighters = world.squad(squad).unwrap().fighters.clone();
    let autos = |world: &World, id| abilities(world, id).iter().map(|&(_, auto)| auto).collect::<Vec<_>>();
    let before = autos(&world, enemy);
    assert_eq!(world.execute(&database, 1, &Command::Autofire { on: false }), Answer::Nothing);
    assert_eq!(world.player(1).unwrap().autofire, Some(false));
    assert_eq!(autos(&world, hunter)[1..], [false, false]);
    assert_eq!(fighters.iter().map(|&id| autos(&world, id)).collect::<Vec<_>>(), [[false], [false]]);
    let auto = |kind: &str, on| Command::Auto { units: vec![hunter, squad, enemy], kind: kind.to_owned(), on };
    assert_eq!(world.execute(&database, 1, &auto("TURBO", true)), Answer::Nothing);
    assert_eq!(autos(&world, hunter)[1..], [true, false]);
    assert_eq!(fighters.iter().map(|&id| autos(&world, id)).collect::<Vec<_>>(), [[true], [true]]);
    assert_eq!(autos(&world, enemy), before);
    // One that may not fire by itself is let be.
    let hunt = autos(&world, hunter)[0];
    world.execute(&database, 1, &auto("HUNT", !hunt));
    assert_eq!(autos(&world, hunter)[0], hunt);
    world.execute(&database, 1, &Command::Autofire { on: true });
    assert_eq!(autos(&world, hunter)[1..], [true, true]);
}

#[test]
fn a_beacon_of_the_faction_s_type_is_placed_within_the_battle_once_the_wait_since_the_last_is_over() {
    let database = database();
    let mut world = world(&database, false);
    let kind = database.object_type("Beacon_E").unwrap().place();
    let beacon = |x, y| Command::Beacon { x, y, z: f64::NAN };
    world.time = 10.0;
    assert_eq!(world.execute(&database, 1, &beacon(1e9, f64::NEG_INFINITY)), Answer::Nothing);
    let placed = Event::Beacon { player: 1, kind, at: [20_000.0, 0.0, 0.0], until: 13.0 };
    assert_eq!(world.events.last(), Some(&placed));
    let count = world.events.len();
    world.time = 11.5;
    world.execute(&database, 1, &beacon(5.0, 6.0));
    world.execute(&database, 2, &beacon(5.0, 6.0));
    assert_eq!(world.events.len(), count);
    world.execute(&database, 3, &beacon(5.0, 6.0));
    world.time = 12.0;
    world.execute(&database, 1, &beacon(5.0, 6.0));
    let placed = [(3, [5.0, 6.0, 0.0], 14.5), (1, [5.0, 6.0, 0.0], 15.0)];
    let placed = placed.map(|(player, at, until)| Event::Beacon { player, kind, at, until });
    assert_eq!(world.events[count..], placed);
    assert_eq!(world.beacons.live(world.time).map(|beacon| beacon.owner).collect::<Vec<_>>(), [3, 1]);
}

/// A builder's queue's types by name.
fn queued(world: &World, database: &Database, builder: u32, queue: &str) -> Vec<String> {
    let queues = &world.units[unit(world, builder)].building.queues;
    let name = |item: &space::Queued| database.types.at(item.kind).unwrap().name().to_owned();
    queues.get(queue).map_or_else(Vec::new, |items| items.iter().map(name).collect())
}

#[test]
fn a_build_is_asked_one_to_five_times_until_refused_and_says_why_where_asked_once() {
    let database = database();
    let mut world = world(&database, false);
    let station = spawn(&mut world, &database, "Station", 2, 0.0, 0.0);
    let build = |kind: &str, count| Command::Build { builder: station, kind: kind.to_owned(), count };
    let length = |world: &World| queued(world, &database, station, "2:Tactical_Units").len();
    for (count, length_after) in [(7.9, 5), (-3.0, 6), (4_294_967_298.0, 8), (f64::NAN, 9)] {
        assert_eq!(world.execute(&database, 2, &build("Frigate", count)), Answer::Nothing);
        assert_eq!(length(&world), length_after);
    }
    // Not the player's to build at, nothing to build, or no builder: nothing.
    for (player, command) in [(1, build("Frigate", 1.0)), (2, build("Missing", 1.0))] {
        assert_eq!(world.execute(&database, player, &command), Answer::Nothing);
    }
    let missing = Command::Build { builder: 999, kind: "Frigate".to_owned(), count: 1.0 };
    assert_eq!(world.execute(&database, 2, &missing), Answer::Nothing);
    world.player_mut(2).unwrap().credits = 0.0;
    assert_eq!(world.execute(&database, 2, &build("Frigate", 3.0)), Answer::Nothing);
    let refused = Answer::Refused(Why::Build(Unbuildable::NoCredits));
    assert_eq!(world.execute(&database, 2, &build("Frigate", 1.0)), refused);
    assert_eq!(length(&world), 9);
}

#[test]
fn a_cancel_takes_the_type_at_the_place_given_else_its_last_from_a_queue_of_the_player_s() {
    let database = database();
    let mut world = world(&database, false);
    let station = spawn(&mut world, &database, "Station", 2, 0.0, 0.0);
    for kind in ["Frigate", "Corvette", "Frigate", "Corvette"] {
        world.execute(&database, 2, &Command::Build { builder: station, kind: kind.to_owned(), count: 1.0 });
    }
    let queue = "2:Tactical_Units";
    let cancel =
        |index, kind: &str| Command::Cancel { builder: station, queue: queue.to_owned(), index, kind: kind.to_owned() };
    // Another player's queue, or one not held: let be.
    assert_eq!(world.execute(&database, 1, &cancel(0.0, "Frigate")), Answer::Nothing);
    let other = Command::Cancel {
        builder: station,
        queue: "1:Tactical_Units".to_owned(),
        index: 0.0,
        kind: "Frigate".to_owned(),
    };
    world.execute(&database, 1, &other);
    assert_eq!(queued(&world, &database, station, queue), ["Frigate", "Corvette", "Frigate", "Corvette"]);
    world.execute(&database, 2, &cancel(0.0, "Frigate"));
    assert_eq!(queued(&world, &database, station, queue), ["Corvette", "Frigate", "Corvette"]);
    world.execute(&database, 2, &cancel(1.0, "Corvette"));
    assert_eq!(queued(&world, &database, station, queue), ["Corvette", "Frigate"]);
    world.execute(&database, 2, &cancel(0.5, "Frigate"));
    world.execute(&database, 2, &cancel(f64::NAN, "Missing"));
    assert_eq!(queued(&world, &database, station, queue), ["Corvette"]);
}

#[test]
fn a_reinforcement_is_called_in_by_its_name_where_it_waits_and_says_why_not() {
    let database = database();
    let mut world = world(&database, false);
    let frigate = database.object_type("Frigate").unwrap().place();
    world.player_mut(1).unwrap().reinforcements = vec![frigate];
    let reinforce = |kind: &str, x| Command::Reinforce { kind: kind.to_owned(), x, y: 0.0, heading: f64::NAN };
    assert_eq!(world.execute(&database, 1, &reinforce("Corvette", 500.0)), Answer::Nothing);
    world.player_mut(1).unwrap().pop = 21.0;
    let refused = Answer::Refused(Why::Reinforce(Barred::PopulationCap));
    assert_eq!(world.execute(&database, 1, &reinforce("Frigate", 500.0)), refused);
    world.player_mut(1).unwrap().pop = 20.0;
    let count = world.units.len();
    assert_eq!(world.execute(&database, 1, &reinforce("Frigate", 500.0)), Answer::Nothing);
    assert_eq!((world.units.len(), world.player(1).unwrap().reinforcements.len()), (count + 1, 0));
    // A heading not finite faces it 0.
    assert_eq!(world.units.last().unwrap().heading, 0.0);
}

#[test]
fn a_special_weapon_fires_by_command_at_what_it_may_once_enabled_and_charged() {
    let database = database();
    let mut world = world(&database, true);
    let [empire, rebel] = ["Empire", "Rebel"].map(|name| database.faction(name).unwrap());
    assert_eq!([faction_weapon_index(&database, &empire), faction_weapon_index(&database, &rebel)], [1.0, -1.0]);
    let weapon = world.special_weapons.iter().position(|weapon| weapon.player == 1).unwrap();
    let special = world.player_special(&database, 1).unwrap();
    assert_eq!(special, PlayerSpecial::Weapon { weapon, charge: 1.0 });
    let frigate = spawn(&mut world, &database, "Frigate", 2, 500.0, 0.0);
    let hunter = spawn(&mut world, &database, "Hunter", 2, 500.0, 500.0);
    assert_eq!([frigate, hunter].map(|id| world.special_targets(&database, &special, id)), [true, false]);
    let fire = |target| Command::Special { target };
    for target in [hunter, 0, 999] {
        assert_eq!(world.execute(&database, 1, &fire(target)), Answer::Refused(Why::NotAValidTarget));
    }
    let unbought = Answer::Refused(Why::Special("Purchase a special weapon upgrade"));
    assert_eq!(world.execute(&database, 1, &fire(frigate)), unbought);
    world.team_mut(0).unwrap().upgrades.insert("Enabler".to_owned());
    assert_eq!(world.execute(&database, 1, &fire(frigate)), Answer::Nothing);
    assert_eq!(world.special_weapons[weapon].target, Some(frigate));
    assert!(world.team(0).unwrap().upgrades.is_empty());
    assert_eq!(world.execute(&database, 1, &fire(frigate)), Answer::Refused(Why::Special("Not ready")));
    // A faction whose weapon is not on the field has nothing to fire.
    world.special_weapons.retain(|weapon| weapon.player != 3);
    assert_eq!(
        (world.player_special(&database, 3), world.execute(&database, 3, &fire(frigate))),
        (None, Answer::Nothing)
    );
}

#[test]
fn a_station_s_hardpoint_fired_by_hand_is_set_by_command_on_an_enemy_it_bears_on_and_charges_as_the_wait_passes() {
    let database = database();
    let mut world = world(&database, false);
    let station = spawn(&mut world, &database, "Station", 2, 0.0, 0.0);
    let frigate = spawn(&mut world, &database, "Frigate", 1, 300.0, 0.0);
    let far = spawn(&mut world, &database, "Frigate", 3, 3000.0, 0.0);
    let rock = spawn(&mut world, &database, "Buoy", -1, 0.0, 300.0);
    let pad = spawn(&mut world, &database, "Mine_Pad", 1, 0.0, -300.0);
    let barred = spawn(&mut world, &database, "Corvette", 1, -300.0, 0.0);
    let place = unit(&world, station);
    let special = world.player_special(&database, 2).unwrap();
    assert_eq!(special, PlayerSpecial::Station { station: place, hardpoint: Some(1), charge: 1.0 });
    let targets = [frigate, far, rock, station, pad, barred].map(|id| world.special_targets(&database, &special, id));
    assert_eq!(targets, [true, true, false, false, false, false]);
    // The Empire's weapon is not on the field outside a skirmish.
    assert_eq!(world.player_special(&database, 1), None);
    let fire = |target| Command::Special { target };
    for target in [rock, far, 0] {
        assert_eq!(world.execute(&database, 2, &fire(target)), Answer::Refused(Why::NotAValidTarget));
    }
    // Not with the hardpoint lost, nor at a unit the station's player does not see.
    world.units[place].hardpoints[1].alive = false;
    assert_eq!(world.execute(&database, 2, &fire(frigate)), Answer::Refused(Why::NotAValidTarget));
    world.units[place].hardpoints[1].alive = true;
    world.fog = true;
    let seen = unit(&world, frigate);
    world.units[seen].seen_by = 0;
    assert_eq!(world.execute(&database, 2, &fire(frigate)), Answer::Refused(Why::NotAValidTarget));
    world.units[seen].seen_by = world.team(1).unwrap().bit;
    assert_eq!(world.execute(&database, 2, &fire(frigate)), Answer::Nothing);
    let hardpoint = &world.units[place].hardpoints[1];
    assert_eq!((hardpoint.manual, hardpoint.manual_by), (Some(frigate), Some(2)));
    assert_eq!(world.execute(&database, 2, &fire(frigate)), Answer::Refused(Why::NotAValidTarget));
    world.player_mut(2).unwrap().manual_start = 10.0;
    world.player_mut(2).unwrap().manual_span = 4.0;
    world.time = 11.0;
    let charge = |world: &World| match world.player_special(&database, 2) {
        Some(PlayerSpecial::Station { charge, .. }) => charge,
        other => panic!("{other:?}"),
    };
    assert_eq!(charge(&world), 0.25);
    world.time = 14.0;
    assert_eq!(charge(&world), 1.0);
    world.units[place].hardpoints[1].health = 0.0;
    assert_eq!(charge(&world), 0.0);
    world.units[place].dead = true;
    assert_eq!(world.player_special(&database, 2), None);
}

#[test]
fn a_retreat_asked_leaves_the_world_be_and_a_player_who_leaves_is_marked() {
    let database = database();
    let mut world = world(&database, false);
    assert_eq!(world.execute(&database, 1, &Command::Retreat), Answer::Nothing);
    assert!(!world.player(1).unwrap().left);
    assert_eq!(world.execute(&database, 1, &Command::Left), Answer::Nothing);
    assert_eq!([1, 2].map(|player| world.player(player).unwrap().left), [true, false]);
}
