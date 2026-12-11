//! The AI's network: jumps' lengths, weights on enemies' planets, cheapest paths, kept for 3 seconds.

use ai::{GalacticForces, GalacticNetwork, Seen};
use galaxy::{Fleet, Galaxy, Planet};
use xml::CampaignData;

use crate::{database, kind, unit};

const FACTIONS: &str = "<Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction><Faction Name=\"Rebel\"/>";
const UNITS: &str =
    "<Planet Name=\"World\"/><SpaceUnit Name=\"Ship\"><AI_Combat_Power>250</AI_Combat_Power></SpaceUnit>";

/// Four planets in a square of side 40 with one more at its middle; jumps reach 45.
fn galaxy(database: &xml::Database) -> Galaxy {
    let world = kind(database, "World");
    let at = |x: f64, y: f64| Planet { kind: world, pos: [x, y, 0.0], ..Planet::default() };
    let mut planets = vec![at(0.0, 0.0), at(40.0, 0.0), at(40.0, 40.0), at(0.0, 40.0), at(20.0, 20.0)];
    for (index, planet) in planets.iter_mut().enumerate() {
        planet.index = index;
    }
    Galaxy { planets, ..Galaxy::default() }
}

fn path(network: &mut GalacticNetwork, database: &xml::Database, galaxy: &Galaxy, to: usize) -> Vec<usize> {
    let campaign = CampaignData::default();
    let forces = GalacticForces::new(database, galaxy);
    let seen = Seen { database, campaign: &campaign, galaxy, forces: &forces };
    network.path(seen, Some("Empire"), Some(0), Some(to))
}

#[test]
fn the_cheapest_path_goes_round_enemies_in_strength() {
    let database = database(FACTIONS, "<MaximumFleetMovementDistance>45</MaximumFleetMovementDistance>", UNITS);
    let mut galaxy = galaxy(&database);
    let mut network = GalacticNetwork::default();
    // Through the middle, a jump of 28.3 each, rather than round the side.
    assert_eq!(path(&mut network, &database, &galaxy, 2), [0, 4, 2]);
    let ship = unit(kind(&database, "Ship"), None);
    galaxy.fleets.push(Fleet { owner: Some("Rebel".to_owned()), units: vec![ship], planet: 4, ..Fleet::default() });
    // Kept for 3 seconds of game time, then made again: the enemy at the middle weighs 2 << 16.
    galaxy.time = 2.9;
    assert_eq!(path(&mut network, &database, &galaxy, 2), [0, 4, 2]);
    galaxy.time = 3.0;
    assert_eq!(path(&mut network, &database, &galaxy, 2), [0, 1, 2]);
    assert_eq!(path(&mut network, &database, &galaxy, 0), [0, 0]);
}

#[test]
fn a_planet_out_of_use_or_out_of_reach_has_no_path() {
    let database = database(FACTIONS, "<MaximumFleetMovementDistance>30</MaximumFleetMovementDistance>", UNITS);
    let mut galaxy = galaxy(&database);
    let mut network = GalacticNetwork::default();
    assert_eq!(path(&mut network, &database, &galaxy, 2), [0, 4, 2]);
    galaxy.planets[4].restricted = true;
    galaxy.time = 5.0;
    assert!(path(&mut network, &database, &galaxy, 2).is_empty());
    let campaign = CampaignData::default();
    let forces = GalacticForces::new(&database, &galaxy);
    let seen = Seen { database: &database, campaign: &campaign, galaxy: &galaxy, forces: &forces };
    assert!(network.path(seen, None, Some(0), Some(2)).is_empty());
    let matrix = network.matrix(seen, "Empire");
    assert_eq!(matrix.lengths[4], 282);
    assert_eq!(matrix.lengths[1], -1);
}
