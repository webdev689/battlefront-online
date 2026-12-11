//! The AI's picture of forces: power at planets, units and objects, and the sums asked of it.

use ai::{GalacticForces, Side};
use galaxy::{Fleet, Galaxy, Leg, Planet, Player};

use crate::{database, kind, unit};

const FACTIONS: &str = "<Faction Name=\"Empire\"><Enemies>Rebel</Enemies><Maintenance_Cost>2</Maintenance_Cost></Faction>\
    <Faction Name=\"Rebel\"><Enemies>Empire</Enemies></Faction>";
const UNITS: &str = "<SpaceUnit Name=\"Destroyer\"><Behavior>DUMMY_STARSHIP</Behavior><CategoryMask>Capital</CategoryMask>\
    <AI_Combat_Power>100</AI_Combat_Power><Build_Cost_Credits>3000</Build_Cost_Credits>\
    <Build_Time_Seconds>50.7</Build_Time_Seconds><Maintenance_Cost>0.5</Maintenance_Cost>\
    <Starting_Spawned_Units_Tech_1>Fighter, 2</Starting_Spawned_Units_Tech_1></SpaceUnit>\
    <SpaceUnit Name=\"Fighter\"><Behavior>DUMMY_SPACE_FIGHTER_SQUADRON</Behavior><CategoryMask>Fighter</CategoryMask>\
    <AI_Combat_Power>5</AI_Combat_Power></SpaceUnit>\
    <SpaceUnit Name=\"Troops\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><CategoryMask>Infantry</CategoryMask>\
    <AI_Combat_Power>20</AI_Combat_Power></SpaceUnit>\
    <SpaceUnit Name=\"Platform\"><Behavior>DUMMY_ORBITAL_STRUCTURE</Behavior><AI_Combat_Power>30</AI_Combat_Power>\
    <Space_Or_Garrison_Category>Corvette||Frigate,</Space_Or_Garrison_Category></SpaceUnit>\
    <Planet Name=\"Kuat\"/>";

fn galaxy(database: &xml::Database) -> Galaxy {
    let planet = Planet {
        kind: kind(database, "Kuat"),
        owner: Some("Empire".to_owned()),
        garrison: vec![unit(kind(database, "Troops"), Some("Empire"))],
        orbital_structures: vec![unit(kind(database, "Platform"), Some("Empire"))],
        ..Planet::default()
    };
    let fleet = |owner: &str, jumping: bool| Fleet {
        owner: Some(owner.to_owned()),
        units: vec![unit(kind(database, "Destroyer"), None)],
        planet: 0,
        leg: jumping.then(Leg::default),
        ..Fleet::default()
    };
    let player = Player { faction: "Empire".to_owned(), tech: 1.0, ..Player::default() };
    Galaxy {
        planets: vec![planet],
        fleets: vec![fleet("Rebel", false), fleet("Rebel", true), fleet("Empire", false)],
        players: vec![player],
        ..Galaxy::default()
    }
}

#[test]
fn a_planets_space_holds_ships_in_orbit_their_spawns_and_structures() {
    let database = database(FACTIONS, "", UNITS);
    let galaxy = galaxy(&database);
    let forces = GalacticForces::new(&database, &galaxy);
    let space: Vec<(f64, Option<&str>)> =
        forces.space[0].iter().map(|entry| (entry.power, entry.owner.as_deref())).collect();
    // The platform, then the Rebel destroyer (no technology, no spawns), then the Empire's with its two fighters.
    assert_eq!(
        space,
        [(30.0, Some("Empire")), (100.0, Some("Rebel")), (100.0, Some("Empire")), (10.0, Some("Empire"))]
    );
    let platform: Vec<&str> = forces.space[0][0].categories.iter().map(String::as_str).collect();
    assert_eq!(platform, ["CORVETTE", "FRIGATE", ""]);
    assert_eq!(forces.ground[0].len(), 1);
    assert_eq!(forces.units.len(), 4);
    assert_eq!(forces.objects.len(), 6);
}

#[test]
fn totals_count_friends_or_enemies_of_the_categories_named() {
    let database = database(FACTIONS, "", UNITS);
    let galaxy = galaxy(&database);
    let forces = GalacticForces::new(&database, &galaxy);
    let empire = Side { owner: Some("Empire"), friendly: true };
    let rebels = Side { owner: Some("Empire"), friendly: false };
    assert_eq!(forces.total(&database, &galaxy, empire, true, &[], Some(0)), 140.0);
    assert_eq!(forces.total(&database, &galaxy, rebels, true, &[], None), 100.0);
    assert_eq!(forces.total(&database, &galaxy, empire, true, &["fighter", "corvette"], Some(0)), 40.0);
    assert_eq!(forces.aggregate(&database, &galaxy, empire, false, None, true), 20.0);
}

#[test]
fn an_owner_holds_its_ships_structures_and_their_exact_spawns() {
    let database = database(FACTIONS, "", UNITS);
    let galaxy = galaxy(&database);
    let forces = GalacticForces::new(&database, &galaxy);
    assert_eq!(forces.self_total(&database, &galaxy, Some("EMPIRE"), true, &[]), 140.0);
    // On the ground, the company and what the destroyer spawns, which counts in either.
    assert_eq!(forces.self_total(&database, &galaxy, Some("Empire"), false, &[]), 30.0);
    assert_eq!(forces.self_total(&database, &galaxy, Some("Empire"), true, &["Capital"]), 100.0);
}

#[test]
fn maintenance_is_each_ships_cost_a_frame_times_both_rates() {
    let database = database(FACTIONS, "<Production_Speed_Factor>2</Production_Speed_Factor>", UNITS);
    let galaxy = galaxy(&database);
    let forces = GalacticForces::new(&database, &galaxy);
    assert_eq!(forces.maintenance(&database, Some("Empire")), 3000.0 / 100.0 / 30.0 * (0.5 * 2.0));
    assert_eq!(forces.maintenance(&database, Some("Rebel")), 0.0);
}
