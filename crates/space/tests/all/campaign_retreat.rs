//! A campaign's space battle as it is fought, on a database built here: a side's retreat asked, refused, cancelled,
//! counted down and flown out, the enemy winning; damage and pursuit while it goes; and a story's cinematic sending a
//! side's ships out. The values are worked from `spacecampaign.js`'s `spaceRetreat`, `startCinematicRetreat` and
//! `stepCinematicJumps` with `retreat.js`, on the same files, which `space-world` compares.

use std::collections::BTreeMap;

use xml::Database;

use space::{
    CampaignBattle, CampaignPlay, CampaignSide, CampaignTold, Hit, Interdictor, PlayerEntry, Setup, TeamSetup, World,
};

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Jumper"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Hyperspace>Yes</Hyperspace>
<Tactical_Health>1000</Tactical_Health><SFXEvent_Retreat_Engines_Jump>Jump</SFXEvent_Retreat_Engines_Jump>
</SpaceUnit>
<SpaceUnit Name="Stayer"><Behavior>STARSHIP_LOCOMOTOR</Behavior><Tactical_Health>1000</Tactical_Health></SpaceUnit>
</Units>"#;

/// The Empire counts down a second and its retreat is hurt half as much; the Rebels pursue twice as fast.
const FACTIONS: &str = r#"<Factions>
<Faction Name="Empire"><Is_Playable>Yes</Is_Playable><Space_Retreat_Countdown_Seconds>1</Space_Retreat_Countdown_Seconds>
<Space_Retreat_Units_Damaged_Mod_Factor>0.5</Space_Retreat_Units_Damaged_Mod_Factor>
<Space_Retreat_Begin_SFXEvent>Begin</Space_Retreat_Begin_SFXEvent></Faction>
<Faction Name="Rebel"><Is_Playable>Yes</Is_Playable>
<Space_Retreat_Pursue_Max_Speed_Mod_Factor>2</Space_Retreat_Pursue_Max_Speed_Mod_Factor></Faction>
<Faction Name="Neutral"/></Factions>"#;

fn database(constants: &str) -> Database {
    let files: BTreeMap<String, Vec<u8>> = [
        ("GameConstants.xml", format!("<GameConstants>{constants}</GameConstants>")),
        ("Factions.xml", FACTIONS.to_owned()),
        ("GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>".to_owned()),
        ("Units.xml", UNITS.to_owned()),
    ]
    .into_iter()
    .map(|(path, text)| (format!("Data/XML/{path}"), text.into_bytes()))
    .collect();
    Database::load(&|path| files.get(path).cloned()).unwrap()
}

/// Retreats allowed from the start, and none lost as they go.
fn ready() -> Database {
    database("<Space_Retreat_Allowed_Countdown_Seconds>0</Space_Retreat_Allowed_Countdown_Seconds>")
}

/// The Empire's player 1 on team 0 attacks the Rebels' player 2 on team 1.
fn world(database: &Database) -> World {
    let setup = Setup {
        seed: 7,
        min: [-20_000.0; 2],
        max: [20_000.0; 2],
        teams: vec![
            TeamSetup { faction: "Empire".to_owned(), ..TeamSetup::default() },
            TeamSetup { faction: "Rebel".to_owned(), ..TeamSetup::default() },
        ],
        players: vec![
            PlayerEntry { id: 1, team: 0, ..PlayerEntry::default() },
            PlayerEntry { id: 2, team: 1, ..PlayerEntry::default() },
        ],
        ..Setup::default()
    };
    World::set_up(database, &setup).unwrap()
}

fn play(world: &World) -> CampaignPlay {
    let battle = CampaignBattle {
        attacker: CampaignSide { team: 0, ..CampaignSide::default() },
        defender: CampaignSide { team: 1, ..CampaignSide::default() },
        ..CampaignBattle::default()
    };
    CampaignPlay::new(world, &battle, None, false)
}

fn spawn(world: &mut World, database: &Database, name: &str, player: i32) -> u32 {
    world.spawn(database, &database.object_type(name).unwrap(), player, [0.0; 3]).unwrap()
}

#[test]
fn a_retreat_waits_for_the_battle_to_allow_it() {
    let database = database("");
    let mut world = world(&database);
    let mut play = play(&world);
    spawn(&mut world, &database, "Jumper", 1);
    assert_eq!(play.request_retreat(&mut world, &database, 1), 2);
    world.time = 30.0;
    assert_eq!(play.can_retreat(&mut world, &database, 1), 0);
}

#[test]
fn an_enemy_interdictor_stops_a_retreat() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    world.interdictors.push(Interdictor { team: 1, x: 0.0, y: 0.0 });
    assert_eq!(play.request_retreat(&mut world, &database, 1), 3);
}

#[test]
fn what_jumps_goes_and_holds_its_fire_until_asked_again() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    let jumper = spawn(&mut world, &database, "Jumper", 1);
    let stayer = spawn(&mut world, &database, "Stayer", 1);
    assert_eq!(play.request_retreat(&mut world, &database, 1), 0);
    assert_eq!(world.retreat_state.as_ref().unwrap().list, vec![jumper]);
    let unit = world.unit(jumper).unwrap();
    assert!(unit.hold_fire && !unit.targetable_unit);
    assert!(!world.unit(stayer).unwrap().hold_fire);
    let told = play.take_told();
    assert!(told.contains(&CampaignTold::Sound { sound: "Begin".to_owned(), player: Some(1), at: None }));
    assert_eq!(play.request_retreat(&mut world, &database, 1), 0);
    let unit = world.unit(jumper).unwrap();
    assert!(!unit.hold_fire && unit.targetable_unit);
    assert!(world.retreat_state.is_none());
}

#[test]
fn a_retreat_is_hurt_less_while_it_counts_down_and_not_at_all_as_it_flies() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    let jumper = spawn(&mut world, &database, "Jumper", 1);
    let health = world.unit(jumper).unwrap().health;
    play.request_retreat(&mut world, &database, 1);
    world.damage(&database, jumper, 100.0, &Hit::default());
    assert_eq!(world.unit(jumper).unwrap().health, health - 50.0);
    play.step(&mut world, &database, 1.0);
    world.damage(&database, jumper, 100.0, &Hit::default());
    assert_eq!(world.unit(jumper).unwrap().health, health - 50.0);
}

#[test]
fn the_side_flies_out_west_and_the_enemy_wins() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    let jumper = spawn(&mut world, &database, "Jumper", 1);
    let stayer = spawn(&mut world, &database, "Stayer", 1);
    play.request_retreat(&mut world, &database, 1);
    play.step(&mut world, &database, 1.0);
    let unit = world.unit(jumper).unwrap();
    assert!(unit.retreat_flight);
    assert_eq!(unit.heading, std::f64::consts::PI);
    let told = play.take_told();
    let camera = CampaignTold::CameraStart { station: None, flyers: true, direction: None, marker: None };
    assert!(told.contains(&camera));
    // 150 frames with ships and no station: 29 at 8.125, then let go at 500 a frame until the 89th.
    play.step(&mut world, &database, 5.0);
    let unit = world.unit(jumper).unwrap();
    assert!(unit.dead && world.retreated.contains_key(&jumper));
    assert_eq!(unit.x, -(29.0 * 8.125 + 59.0 * 500.0));
    let left = world.unit(stayer).unwrap();
    assert!(left.dead && !world.retreated.contains_key(&stayer));
    assert!(play.retreat.done());
    let win = play.victory.winner().unwrap();
    assert_eq!((win.team, win.kind), (1, 12));
}

#[test]
fn the_pursuers_close_faster() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    spawn(&mut world, &database, "Jumper", 1);
    let pursuer = spawn(&mut world, &database, "Jumper", 2);
    let place = world.place_of(pursuer).unwrap();
    world.units[place].max_speed = 10.0;
    play.request_retreat(&mut world, &database, 1);
    let order = space::Order { point: Some([5_000.0, 0.0]), ..space::Order::of(space::OrderKind::Move) };
    world.set_order(place, order, false);
    world.update_ship(&database, place, 0.1);
    assert_eq!(world.units[place].cruise, 20.0);
}

#[test]
fn a_cinematic_sends_ships_out_after_its_wait() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    let jumper = spawn(&mut world, &database, "Stayer", 1);
    play.start_cinematic_retreat(&world, &database, 1, 1.0);
    play.step(&mut world, &database, 0.5);
    let unit = world.unit(jumper).unwrap();
    assert!(!unit.retreat_flight);
    assert_eq!(unit.x, 8.125 * 15.0);
    // The world's step moves its time on.
    world.time = 1.0;
    play.step(&mut world, &database, 0.5);
    assert!(world.unit(jumper).unwrap().retreat_flight);
    play.step(&mut world, &database, 2.5);
    assert!(world.unit(jumper).unwrap().dead);
    assert!(play.jumps.is_empty());
}

#[test]
fn a_ship_that_retreated_lives_on_in_the_result_once_dropped() {
    let database = ready();
    let mut world = world(&database);
    let mut play = play(&world);
    let jumper = spawn(&mut world, &database, "Jumper", 1);
    play.request_retreat(&mut world, &database, 1);
    play.step(&mut world, &database, 1.0);
    play.step(&mut world, &database, 5.0);
    world.units.retain(|unit| !unit.dead);
    let mut book = space::CampaignBook::default();
    book.entity.insert("0:0".to_owned(), jumper);
    let battle = CampaignBattle {
        attacker: CampaignSide { team: 0, ..CampaignSide::default() },
        defender: CampaignSide { team: 1, ..CampaignSide::default() },
        ..CampaignBattle::default()
    };
    let result = world.battle_result(&database, &book, &battle, 1);
    assert_eq!(result.alive, vec!["0:0".to_owned()]);
}
