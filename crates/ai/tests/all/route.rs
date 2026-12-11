//! How the AI's fleets may move: statuses, what entering a planet costs, first hops held back and planets reachable.

use ai::{AiRoute, hostile_place, reach_list, status_of};
use galaxy::{AiRoutes, Fleet, GalacticUnit, Galaxy, Link, Planet};

use crate::database;

const FACTIONS: &str = "<Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction>\
    <Faction Name=\"Rebel\"><Enemies>Empire</Enemies><Benefits_From_Corruption>yes</Benefits_From_Corruption></Faction>";

/// A line of planets, each linked to the next: the Empire's, the Rebels', none's and the Empire's.
fn galaxy() -> Galaxy {
    let owners = ["Empire", "Rebel", "", "Empire"];
    let planets = owners.iter().enumerate().map(|(index, owner)| Planet {
        index,
        owner: Some((*owner).to_owned()),
        revealed: true,
        ..Planet::default()
    });
    let links = (0..4).map(|at: usize| {
        let near = [at.checked_sub(1), (at < 3).then_some(at + 1)];
        near.into_iter().flatten().map(|to| Link { to, ..Link::default() }).collect()
    });
    let fleet =
        Fleet { owner: Some("Rebel".to_owned()), units: vec![GalacticUnit::default()], planet: 1, ..Fleet::default() };
    Galaxy { planets: planets.collect(), links: links.collect(), fleets: vec![fleet], ..Galaxy::default() }
}

#[test]
fn statuses_are_read_by_name_in_any_case() {
    assert_eq!(status_of(Some("any")), 5);
    assert_eq!(status_of(Some("Friendly_Only")), 0);
    assert_eq!(status_of(Some("Nonsense")), 2);
    assert_eq!(status_of(None), 2);
}

#[test]
fn a_fleet_enters_its_allies_planets_and_passes_others_only_where_safe() {
    let database = database(FACTIONS, "", "");
    let mut galaxy = galaxy();
    galaxy.fleets.push(Fleet { owner: Some("Empire".to_owned()), ..Fleet::default() });
    let routes = AiRoute { database: &database };
    assert!(hostile_place(&galaxy, &database, 1, Some("Empire")));
    assert_eq!(routes.penalty(&galaxy, 1, 0, (0, false, 3)), Some(0.0));
    // The Rebels' planet, with a Rebel fleet in orbit: a target from ENEMY_DESTINATION up, never passed.
    assert_eq!(routes.penalty(&galaxy, 1, 0, (1, true, 0)), None);
    assert_eq!(routes.penalty(&galaxy, 1, 2, (1, true, 0)), Some(0.0));
    assert_eq!(routes.penalty(&galaxy, 1, 3, (1, false, 0)), None);
    // None's planet: passed from ENEMY_UNDEFENDED up, where no enemy is.
    assert_eq!(routes.penalty(&galaxy, 1, 2, (2, false, 3)), None);
    assert_eq!(routes.penalty(&galaxy, 1, 3, (2, false, 3)), Some(0.0));
    galaxy.planets[2].restricted = true;
    assert_eq!(routes.penalty(&galaxy, 1, 5, (2, false, 3)), None);
}

#[test]
fn a_faction_that_benefits_passes_corrupted_planets_at_a_price() {
    let database = database(FACTIONS, "", "");
    let mut galaxy = galaxy();
    galaxy.planets[0].current_corruption = Some(2);
    galaxy.fleets.push(Fleet {
        owner: Some("Empire".to_owned()),
        units: vec![GalacticUnit::default()],
        planet: 0,
        ..Fleet::default()
    });
    let routes = AiRoute { database: &database };
    assert_eq!(routes.penalty(&galaxy, 0, 0, (0, false, 1)), Some(100.0));
    // A planet controlled by an enemy holds a fleet back below ENEMY_DESTINATION, unless it benefits and it is not
    // the destination.
    assert!(routes.hop_blocked(&galaxy, 0, (0, 0), 1));
    assert!(!routes.hop_blocked(&galaxy, 0, (0, 3), 1));
    assert!(!routes.hop_blocked(&galaxy, 0, (0, 0), 2));
}

#[test]
fn a_plan_reaches_a_target_from_its_allies_planets() {
    let database = database(FACTIONS, "", "");
    let galaxy = galaxy();
    // From the Empire's last planet, over none's and past the Rebels' to the first, where the Rebel fleet is no threat
    // in FRIENDLY_IGNORE_THREAT.
    assert_eq!(reach_list(&galaxy, &database, Some("Empire"), 3, 1), [3]);
    assert_eq!(reach_list(&galaxy, &database, Some("Empire"), 3, 5), [3, 0]);
    // A target not an ally's: the largest region of its neighbours, or all of them in SINGLE_HOP_DISCONNECTED.
    assert!(reach_list(&galaxy, &database, Some("Empire"), 1, 0).is_empty());
    assert_eq!(reach_list(&galaxy, &database, Some("Empire"), 1, 2), [0]);
    assert_eq!(reach_list(&galaxy, &database, Some("Empire"), 1, 4), [0, 3]);
}
