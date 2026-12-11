//! Hits and deaths in a space battle on a database built here; every value expected is the reference's own `World`'s
//! `damage`, `kill` and `respawnDue`, set up as the battle thread's `setUp` does, on the same files and steps.

use std::collections::BTreeMap;

use xml::Database;

use space::{Adjust, Event, Hit, MapObject, PlayerEntry, PlayerSetup, Setup, TeamSetup, World};

const UNITS: &str = r#"
<SpaceUnit Name="Frigate">
  <Behavior>SELECTABLE, STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>400</Tactical_Health>
  <Shield_Points>100</Shield_Points><Armor_Type>Armor_Frigate</Armor_Type>
  <Shield_Armor_Type>Shield_Frigate</Shield_Armor_Type><CategoryMask>Frigate</CategoryMask>
  <Tactical_Respawn_Time_In_Secs>10</Tactical_Respawn_Time_In_Secs>
  <Destruction_Survivors>Pod, 1</Destruction_Survivors><Maximum_Destruction_Survivor_Count>2</Maximum_Destruction_Survivor_Count>
  <Override_Bounty_SP>80</Override_Bounty_SP>
</SpaceUnit>
<SpaceUnit Name="Gunboat">
  <Behavior>STARSHIP_LOCOMOTOR, POWERED</Behavior><Tactical_Health>200</Tactical_Health>
  <Energy_Capacity>50</Energy_Capacity>
  <Abilities SubObjectList="Yes">
    <Bounty_On_Faction_Ability><Bounty_Percentage_Amount>0.25</Bounty_Percentage_Amount>
      <Target_Faction_Names>Empire</Target_Faction_Names></Bounty_On_Faction_Ability>
  </Abilities>
</SpaceUnit>
<SpaceUnit Name="Pod"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>10</Tactical_Health></SpaceUnit>
<StarBase Name="Station">
  <Behavior>SELECTABLE</Behavior><Base_Level>2</Base_Level><Tactical_Health>1000</Tactical_Health>
  <HardPoints>HP_Plate, HP_Wall, HP_Generator</HardPoints>
  <Should_Be_Destroyed_When_All_Hardpoints_Destroyed>Yes</Should_Be_Destroyed_When_All_Hardpoints_Destroyed>
  <Shield_Points>50</Shield_Points>
</StarBase>
<SpaceUnit Name="Hulk">
  <Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>300</Tactical_Health><HardPoints>HP_Engine, HP_Plate</HardPoints>
  <Should_Be_Destroyed_When_All_Hardpoints_Destroyed>No</Should_Be_Destroyed_When_All_Hardpoints_Destroyed>
</SpaceUnit>
<StarBase Name="Outpost">
  <Behavior>SELECTABLE</Behavior><Base_Level>4</Base_Level><Tactical_Health>500</Tactical_Health>
  <HardPoints>HP_Plate, HP_Wall</HardPoints>
</StarBase>
<Projectile Name="Drain"><Projectile_Does_Energy_Damage>Yes</Projectile_Does_Energy_Damage></Projectile>
<Projectile Name="Bolt"><Internal_Damage_Type>Damage_Normal</Internal_Damage_Type></Projectile>
<Projectile Name="Sapper">
  <Internal_Damage_Type>Damage_Ion</Internal_Damage_Type><Projectile_Combat_Mod>Combat_Mod_Defense</Projectile_Combat_Mod>
  <Projectile_Combat_Mod_Duration>5</Projectile_Combat_Mod_Duration><Projectile_Combat_Mod_Value>-0.5</Projectile_Combat_Mod_Value>
</Projectile>
"#;

const HARDPOINTS: &str = r#"
<HardPoint Name="HP_Plate"><Type>Hard_Point_Armor</Type><Health>40</Health><Collision_Mesh>Plate</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Engine">
  <Type>Hard_Point_Engine</Type><Is_Destroyable>No</Is_Destroyable><Collision_Mesh>Engine</Collision_Mesh>
</HardPoint>
<HardPoint Name="HP_Wall"><Type>Hard_Point_Armor</Type><Health>40</Health><Collision_Mesh>Wall</Collision_Mesh></HardPoint>
<HardPoint Name="HP_Generator">
  <Type>Hard_Point_Shield_Generator</Type><Health>30</Health><Collision_Mesh>Core</Collision_Mesh>
</HardPoint>
"#;

const CONSTANTS: &str = "<Damage_To_Armor_Mod>Damage_Laser, Shield_Frigate, 0.5</Damage_To_Armor_Mod>\
    <Damage_To_Armor_Mod>Damage_Laser, Armor_Frigate, 2</Damage_To_Armor_Mod>\
    <Diminishing_Firepower>0, 0.25, 2, 1</Diminishing_Firepower>\
    <Depleted_Shield_Disable_Time>6</Depleted_Shield_Disable_Time>\
    <Damage_To_Armor_Mod>Damage_Missile, Shield_Default, 0</Damage_To_Armor_Mod>\
    <Damage_To_Armor_Mod>Damage_Proton, Shield_Default, 4</Damage_To_Armor_Mod>";

fn database() -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{CONSTANTS}</GameConstants>")),
        (
            "Factions.xml",
            r#"<Factions><Faction Name="Empire"/><Faction Name="Rebel"/><Faction Name="Neutral"/></Factions>"#
                .to_owned(),
        ),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("HardPointDataFiles.xml", "<Files><File>HardPoints.xml</File></Files>".to_owned()),
        ("Units.xml", format!("<Units>{UNITS}</Units>")),
        ("HardPoints.xml", format!("<HardPoints>{HARDPOINTS}</HardPoints>")),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

fn object(kind: &str, player: i32, map_index: usize) -> MapObject {
    MapObject { kind: kind.to_owned(), player, map_index, ..MapObject::default() }
}

/// The Empire's player 1, human, and the Rebels' player 2, whose damage counts half again and credits twice; the
/// Empire's main station is the map's object named.
fn world(database: &Database, map_objects: Vec<MapObject>, station: Option<usize>) -> World {
    let adjust = Adjust { health: 1.0, shield: 1.0, damage: 1.5, credit: 2.0, build_space: 1.0 };
    let human = PlayerSetup { human: true, credits: 100.0, ..PlayerSetup::default() };
    let setup = Setup {
        seed: 7,
        min: [-4000.0; 2],
        max: [4000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), station, ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![
            PlayerEntry { id: 1, team: 0, setup: human, ..PlayerEntry::default() },
            PlayerEntry {
                id: 2,
                team: 1,
                setup: PlayerSetup { credits: 100.0, ..PlayerSetup::default() },
                adjust: Some(adjust),
                ..PlayerEntry::default()
            },
        ],
        map_objects,
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, [0.0; 3]).unwrap()
}

fn projectile(database: &Database, name: &str) -> Option<usize> {
    database.object_type(name).map(|kind| kind.place())
}

/// An ion hit past the shields, which no armour in these files changes.
fn ion() -> Hit {
    Hit { damage_type: "Damage_Ion".to_owned(), shields: false, ..Hit::default() }
}

#[test]
fn shields_take_a_hit_by_their_armour_and_pass_the_rest_to_the_hull() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    let laser = Hit { damage_type: "Damage_Laser".to_owned(), ..Hit::default() };
    world.damage(&database, frigate, 150.0, &laser);
    // Shield_Frigate takes half of a laser's 150.
    assert_eq!((world.units[0].shield, world.units[0].health, world.units[0].loss_rate), (25.0, 400.0, 75.0));
    world.damage(&database, frigate, 100.0, &laser);
    // 25 of its 50 empty the shields, down for 6 seconds; the 50 before them strike Armor_Frigate twice over.
    let unit = &world.units[0];
    assert_eq!((unit.shield, unit.shield_down_timer, unit.health, unit.loss_rate), (0.0, 6.0, 300.0, 125.0));
    world.units[0].shield_down_timer = 2.0;
    world.damage(&database, frigate, 10.0, &laser);
    // A hit while they are down holds them down 7 steps longer.
    let unit = &world.units[0];
    assert_eq!((unit.shield_down_timer, unit.health, unit.loss_rate), (2.233_333_333_333_333_4, 280.0, 130.0));
    assert_eq!((unit.loss_at, unit.last_hit_time, unit.last_normal_hit, unit.hurt_by.len()), (0.0, 0.0, None, 0));
    assert_eq!(world.random.draws(), 1);
}

#[test]
fn a_normal_hit_soon_after_another_is_worth_less() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2);
    let bolt = Hit { from: Some(gunboat), projectile: projectile(&database, "Bolt"), ..ion() };
    let hurt = |world: &World| -> Vec<(u32, f64, f64, f64)> {
        world.units[0].hurt_by.iter().map(|hurt| (hurt.from, hurt.value, hurt.at, hurt.tracked)).collect()
    };
    world.damage(&database, frigate, 100.0, &bolt);
    assert_eq!((world.units[0].health, world.units[0].last_normal_hit), (300.0, Some(0.0)));
    assert_eq!((hurt(&world), world.units[0].hurt_by_next), (vec![(gunboat, 100.0, 0.0, 100.0)], Some(1.0 / 30.0)));
    world.time += 1.0;
    world.damage(&database, frigate, 100.0, &bolt);
    assert_eq!((world.units[0].health, world.units[0].loss_rate), (237.5, 61.576_532_985_631_67));
    assert_eq!(hurt(&world), [(gunboat, 147.148_172_489_061_4, 1.0, 162.5)]);
    // At once again, and by player 2, whose damage counts half again.
    world.damage(&database, frigate, 100.0, &Hit { attacker: Some(2), ..bolt.clone() });
    assert_eq!((world.units[0].health, world.units[0].loss_rate), (200.0, 80.326_532_985_631_67));
    world.time += 3.0;
    world.damage(&database, frigate, 100.0, &ion());
    let unit = &world.units[0];
    assert_eq!((unit.health, unit.last_normal_hit, unit.loss_rate), (100.0, Some(1.0), 67.923_272_169_252_13));
    assert_eq!((unit.loss_at, unit.last_hit_time, unit.hurt_by_next), (4.0, 4.0, Some(1.0 / 30.0)));
    assert_eq!(hurt(&world), [(gunboat, 184.648_172_489_061_4, 1.0, 200.0)]);
    assert_eq!(world.random.draws(), 2);
}

#[test]
fn a_hit_from_one_let_go_diminishes_as_its_hits_did_when_it_went() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    let (keeps, plain) = (spawn(&mut world, &database, "Gunboat", 2), spawn(&mut world, &database, "Gunboat", 2));
    for _ in 0..63 {
        spawn(&mut world, &database, "Pod", 1);
    }
    for dead in [keeps, plain] {
        world.kill(&database, dead, None);
    }
    let place = world.place_of(plain).unwrap();
    world.units[place].mods.diminish = false;
    for _ in 0..4 {
        world.time += 1.0;
        world.update_end(&database, 1.0);
    }
    assert!(world.unit(keeps).is_none() && world.unit(plain).is_none());
    let bolt = |from| Hit { from: Some(from), projectile: projectile(&database, "Bolt"), ..ion() };
    let state = |world: &World| {
        let unit = world.unit(frigate).unwrap();
        (unit.health, unit.last_normal_hit, unit.loss_rate, unit.hurt_by.len())
    };
    world.time = 5.0;
    world.damage(&database, frigate, 100.0, &bolt(keeps));
    assert_eq!(state(&world), (300.0, Some(5.0), 50.0, 0));
    world.time = 6.0;
    world.damage(&database, frigate, 100.0, &bolt(keeps));
    assert_eq!(state(&world), (237.5, Some(6.0), 61.576_532_985_631_67, 0));
    world.damage(&database, frigate, 100.0, &bolt(plain));
    assert_eq!(state(&world), (137.5, Some(6.0), 111.576_532_985_631_67, 0));
}

#[test]
fn a_draining_hit_takes_energy_before_the_hull() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2);
    let drain = Hit { projectile: projectile(&database, "Drain"), ..ion() };
    world.damage(&database, gunboat, 80.0, &drain);
    let energy = world.units[0].energy.unwrap();
    assert_eq!((energy.value, energy.cap, world.units[0].health, world.units[0].loss_rate), (0.0, 50.0, 170.0, 40.0));
    // Player 2's damage adjustment is for others' units, not their own.
    world.damage(&database, gunboat, 20.0, &Hit { attacker: Some(2), ..drain });
    assert_eq!((world.units[0].health, world.units[0].loss_rate), (150.0, 50.0));
}

#[test]
fn a_projectiles_combat_mod_weakens_the_defense_of_what_it_hits() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    world.damage(&database, frigate, 10.0, &Hit { projectile: projectile(&database, "Sapper"), ..ion() });
    // The hit that brings the mod is not changed by it; the next is.
    assert_eq!((world.units[0].health, world.units[0].bonus.defense), (390.0, 1.5));
    world.damage(&database, frigate, 10.0, &ion());
    assert_eq!((world.units[0].health, world.units[0].loss_rate), (375.0, 12.5));
}

#[test]
fn a_script_hits_the_invulnerable_and_some_cannot_die() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    world.units[0].invulnerable = true;
    world.damage(&database, frigate, 50.0, &ion());
    assert_eq!((world.units[0].health, world.units[0].last_hit_time), (400.0, -100.0));
    world.damage(&database, frigate, 50.0, &Hit { script: true, ..ion() });
    assert_eq!((world.units[0].health, world.units[0].loss_rate), (350.0, 25.0));
    world.units[0].invulnerable = false;
    world.units[0].cannot_die = true;
    world.damage(&database, frigate, 1000.0, &ion());
    assert_eq!((world.units[0].health, world.units[0].dead, world.units[0].loss_rate), (1.0, false, 525.0));
    // Out of the battle, it takes nothing.
    world.units[0].cannot_die = false;
    world.units[0].limbo = true;
    world.damage(&database, frigate, 1000.0, &ion());
    assert_eq!((world.units[0].health, world.units[0].dead, world.units[0].loss_rate), (1.0, false, 525.0));
    assert!(world.events.is_empty());
}

#[test]
fn a_kill_leaves_survivors_pays_bounties_and_the_map_object_comes_back() {
    let database = database();
    let frigate = MapObject { x: 100.0, y: 50.0, heading: 0.5, ..object("Frigate", 1, 0) };
    let mut world = world(&database, vec![frigate], None);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2);
    // Player 2 takes a quarter of the Empire's losses' worth, 80 for a frigate, as their gunboat's bounty.
    let kind = database.object_type("Gunboat").unwrap();
    let ability = &kind.sub("Abilities")[0].children[0];
    world.bounty.add(2, ability, "GUNBOAT", &[2]);
    world.kill(&database, 1, Some(2));
    assert!(world.units[0].dead);
    let pod = &world.units[2];
    assert_eq!((pod.id, pod.player, pod.x, pod.y), (3, 1, 104.246_206_327_897_13, 89.773_983_102_285_92));
    assert_eq!(pod.heading, 0.5);
    let players: Vec<_> = world
        .players
        .iter()
        .map(|player| (player.credits, player.bounty, player.stats.lost, player.stats.killed))
        .collect();
    assert_eq!(players, [(100.0, 0.0, 1.0, 0.0), (140.0, 20.0, 0.0, 1.0)]);
    assert_eq!(world.events, [Event::Killed { unit: 1, killer: Some(2) }, Event::Died { unit: 1 }]);
    let respawns: Vec<_> =
        world.respawns.iter().map(|respawn| (respawn.at, respawn.owner, respawn.old, respawn.map_index)).collect();
    assert_eq!((respawns, world.map_gone.iter().copied().collect::<Vec<_>>()), (vec![(10.0, 1, 1, 0)], vec![0]));
    assert_eq!(world.random.draws(), 6);
    world.time += 9.0;
    world.respawn_due(&database);
    assert_eq!((world.units.len(), world.respawns.len()), (3, 1));
    world.time += 1.0;
    world.respawn_due(&database);
    let back = &world.units[3];
    assert_eq!((back.id, back.player, back.x, back.y, back.heading, back.map_index), (4, 1, 100.0, 50.0, 0.5, Some(0)));
    assert_eq!((world.units[0].map_index, world.respawns.len(), world.map_gone.len()), (None, 0, 0));
    assert_eq!((world.units[1].id, gunboat, world.random.draws()), (2, 2, 7));
}

#[test]
fn a_main_station_falls_with_its_hardpoints_and_its_side_is_beaten() {
    let database = database();
    let objects = vec![object("Station", 1, 0), object("Frigate", 1, 1), object("Gunboat", 2, 2)];
    let mut world = world(&database, objects, Some(0));
    world.kill(&database, 2, Some(2));
    let plate = |at: usize| Hit { hardpoint: Some((1, at)), ..ion() };
    world.damage(&database, 1, 50.0, &plate(0));
    // Its human team hears of the attack once; one hardpoint of three leaves its level of 2.
    let alive: Vec<_> = world.units[0].hardpoints.iter().map(|hardpoint| (hardpoint.health, hardpoint.alive)).collect();
    assert_eq!(alive, [(0.0, false), (40.0, true), (30.0, true)]);
    assert_eq!((world.units[0].health, world.units[0].station_level), (1000.0, None));
    assert_eq!(world.events[2..], [Event::BaseAttacked { unit: 1 }]);
    world.damage(&database, 1, 50.0, &plate(1));
    assert_eq!(world.units[0].station_level, Some(1.0));
    assert_eq!(world.events[3..], [Event::StationLevelLost { unit: 1, level: 1.0 }]);
    // With its shield generator its shields fall, and with its last hardpoint the station.
    world.time += 10.0;
    world.damage(&database, 1, 50.0, &Hit { attacker: Some(2), ..plate(2) });
    let station = &world.units[0];
    assert_eq!((station.dead, station.health, station.shield, station.shield_down_timer), (true, 0.0, 0.0, 6.0));
    assert_eq!((station.station_level, station.loss_rate), (Some(0.0), 37.836_897_349_954_27));
    let fallen = [
        Event::StationLevelLost { unit: 1, level: 0.0 },
        Event::Killed { unit: 1, killer: Some(2) },
        Event::Died { unit: 1 },
        Event::GameOver { winner: 1 },
    ];
    assert_eq!(world.events[4..], fallen);
    assert_eq!((world.winner, world.teams[0].defeated, world.teams[0].station), (Some(1), true, Some(1)));
    let stats: Vec<_> = world.players.iter().map(|player| (player.stats.lost, player.stats.killed)).collect();
    assert_eq!(stats, [(2.0, 0.0), (0.0, 2.0)]);
    // A beaten side's map object comes back the neutral side's.
    world.respawn_due(&database);
    let back = &world.units[4];
    assert_eq!((back.id, back.player, back.map_index), (5, -1, Some(1)));
    assert_eq!(world.map_gone.iter().copied().collect::<Vec<_>>(), [0]);
    assert_eq!(world.random.draws(), 11);
}

#[test]
fn who_hurt_a_unit_is_forgotten_once_more_than_12_are_kept() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    let pods: Vec<u32> = (0..14).map(|_| spawn(&mut world, &database, "Pod", 2)).collect();
    let hurt = |world: &World| -> Vec<u32> { world.units[0].hurt_by.iter().map(|hurt| hurt.from).collect() };
    for &pod in &pods[..13] {
        world.damage(&database, frigate, 1.0, &Hit { from: Some(pod), ..ion() });
    }
    assert_eq!(hurt(&world), (2..15).collect::<Vec<u32>>());
    world.damage(&database, frigate, 1.0, &Hit { from: Some(pods[13]), ..ion() });
    assert_eq!((hurt(&world), world.units[0].health, world.random.draws()), (vec![15], 386.0, 15));
}

#[test]
fn who_hurt_a_unit_next_fades_after_now() {
    // Unit 1 fades at 1/30 of a second past each 5: hit at that moment, it next fades 5 seconds on.
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2);
    world.time += 1.0 / 30.0;
    world.damage(&database, frigate, 10.0, &Hit { from: Some(gunboat), ..ion() });
    assert_eq!((world.units[0].hurt_by_next, world.units[0].health), (Some(5.033_333_333_333_333), 390.0));
}

#[test]
fn a_team_hears_of_an_attack_on_its_station_once_in_30_seconds() {
    let database = database();
    let mut world = world(&database, vec![object("Station", 1, 0)], Some(0));
    world.damage(&database, 1, 10.0, &ion());
    world.time += 30.0;
    world.damage(&database, 1, 10.0, &ion());
    assert_eq!((world.events.len(), world.base_alerts.as_slice()), (1, &[(0, 0.0)][..]));
    world.time += 0.5;
    world.damage(&database, 1, 10.0, &ion());
    assert_eq!(world.events, [Event::BaseAttacked { unit: 1 }, Event::BaseAttacked { unit: 1 }]);
    assert_eq!((world.base_alerts.as_slice(), world.units[0].health), (&[(0, 30.5)][..], 970.0));
}

#[test]
fn a_drain_reckons_by_the_shields_armour_and_1_where_that_is_none() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let gunboat = spawn(&mut world, &database, "Gunboat", 2);
    let drain = |damage_type: &str| Hit {
        damage_type: damage_type.to_owned(),
        projectile: projectile(&database, "Drain"),
        ..Hit::default()
    };
    // Shield_Default takes nothing of a missile: a drain counts it as 1.
    world.damage(&database, gunboat, 10.0, &drain("Damage_Missile"));
    assert_eq!((world.units[0].energy.unwrap().value, world.units[0].health), (40.0, 200.0));
    // Four times over a proton's 20 drains the 40 left; the 40 more, a quarter of it, strikes the hull.
    world.damage(&database, gunboat, 20.0, &drain("Damage_Proton"));
    let unit = &world.units[0];
    assert_eq!((unit.energy.unwrap().value, unit.health, unit.loss_rate), (0.0, 190.0, 15.0));
}

#[test]
fn a_hit_on_a_hardpoint_that_cannot_fall_strikes_the_hull() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let hulk = spawn(&mut world, &database, "Hulk", 1);
    world.damage(&database, hulk, 50.0, &Hit { hardpoint: Some((hulk, 0)), ..ion() });
    let state = |world: &World| -> Vec<(f64, bool)> {
        world.units[0].hardpoints.iter().map(|hardpoint| (hardpoint.health, hardpoint.alive)).collect()
    };
    assert_eq!((world.units[0].health, state(&world)), (250.0, vec![(100.0, true), (40.0, true)]));
    // Its last hardpoint that can fall falls, and it stands: its type does not fall with them.
    world.damage(&database, hulk, 50.0, &Hit { hardpoint: Some((hulk, 1)), ..ion() });
    assert_eq!((world.units[0].health, world.units[0].dead), (250.0, false));
    assert_eq!((state(&world), world.random.draws()), (vec![(100.0, true), (0.0, false)], 3));
}

#[test]
fn a_hit_on_a_fallen_hardpoint_does_nothing() {
    let database = database();
    let mut world = world(&database, vec![object("Station", 1, 0)], Some(0));
    let generator = Hit { hardpoint: Some((1, 2)), ..ion() };
    world.damage(&database, 1, 50.0, &generator);
    assert_eq!((world.units[0].shield, world.units[0].shield_down_timer), (0.0, 6.0));
    // Were its shields up again, its fallen generator struck again would not take them down.
    world.units[0].shield = 50.0;
    world.units[0].shield_down_timer = 0.0;
    world.damage(&database, 1, 50.0, &generator);
    let station = &world.units[0];
    assert_eq!(
        (station.shield, station.shield_down_timer, station.health, station.loss_rate),
        (50.0, 0.0, 1000.0, 50.0)
    );
    assert_eq!((station.hardpoints[2].health, station.station_level, world.events.len()), (0.0, None, 1));
}

#[test]
fn a_shield_generator_falling_keeps_a_wait_already_running() {
    let database = database();
    let mut world = world(&database, vec![object("Station", 1, 0)], Some(0));
    // Shields down for 2 seconds more, as the step leaves them, are held down no longer when the generator falls.
    world.units[0].shield_down_timer = 2.0;
    world.damage(&database, 1, 50.0, &Hit { hardpoint: Some((1, 2)), ..ion() });
    let station = &world.units[0];
    assert_eq!((station.shield, station.shield_down_timer, station.hardpoints[2].alive), (0.0, 2.0, false));
}

#[test]
fn a_station_of_a_level_above_its_hardpoints_keeps_it_as_they_fall() {
    let database = database();
    // Made for a team without a main station, the outpost is the Empire's.
    let mut world = world(&database, vec![object("Outpost", 1, 0)], None);
    let plate = |at: usize| Hit { hardpoint: Some((1, at)), ..ion() };
    world.damage(&database, 1, 50.0, &plate(0));
    assert_eq!((world.units[0].station_level, world.events.as_slice()), (None, &[Event::BaseAttacked { unit: 1 }][..]));
    world.damage(&database, 1, 50.0, &plate(1));
    let fallen = [
        Event::BaseAttacked { unit: 1 },
        Event::Killed { unit: 1, killer: None },
        Event::Died { unit: 1 },
        Event::GameOver { winner: 1 },
    ];
    assert_eq!((world.units[0].dead, world.units[0].station_level, world.events.as_slice()), (true, None, &fallen[..]));
}

#[test]
fn the_survivors_of_a_unit_facing_no_number_face_0() {
    let database = database();
    let mut world = world(&database, Vec::new(), None);
    let frigate = spawn(&mut world, &database, "Frigate", 1);
    world.units[0].heading = f64::NAN;
    world.kill(&database, frigate, Some(2));
    let pods: Vec<_> = world.units[1..].iter().map(|pod| (pod.x, pod.y, pod.heading)).collect();
    let made =
        [(4.246_206_327_897_132_5, 39.773_983_102_285_925, 0.0), (14.722_161_975_554_95, 37.192_175_881_030_73, 0.0)];
    assert_eq!((pods.as_slice(), world.random.draws()), (&made[..], 8));
}
