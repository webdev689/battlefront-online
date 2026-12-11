//! The story's wipes: a faction's forces at a planet go by their own owners, a fleet left empty with them; a planet
//! handed over loses its station and ground structures.

use galaxy::{Fleet, GalacticUnit, Galaxy, Pause, Planet, Wiped, obliterate, planet_faction_change};

use crate::database;

#[test]
fn a_wipe_takes_a_factions_units_by_their_own_owners() {
    let database = database("<Faction Name=\"Empire\"/>", "<SpaceUnit Name=\"Ship\"/><Planet Name=\"Moon\"/>");
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let unit =
        |owner: &str| GalacticUnit { kind: kind("Ship"), owner: Some(owner.to_owned()), ..GalacticUnit::default() };
    let mut galaxy = Galaxy {
        planets: vec![Planet {
            kind: kind("Moon"),
            owner: Some("Empire".to_owned()),
            station: Some(kind("Ship")),
            space_level: 2.0,
            garrison: vec![unit("Rebel"), unit("empire")],
            ..Planet::default()
        }],
        fleets: vec![Fleet {
            owner: Some("Empire".to_owned()),
            units: vec![unit("Empire")],
            planet: 0,
            ..Fleet::default()
        }],
        ..Galaxy::default()
    };
    let wiped = obliterate(&mut galaxy, 0, Some("EMPIRE"));
    assert_eq!(wiped.len(), 3);
    assert_eq!(wiped[0], Wiped::StationLost(kind("Ship")));
    assert!(galaxy.fleets.is_empty());
    assert_eq!(galaxy.planets[0].garrison, [unit("Rebel")]);
    let (wiped, handover) = planet_faction_change(&mut galaxy, &database, 0, "Rebel").unwrap();
    assert!(wiped.is_empty() && handover.changed);
    assert!(planet_faction_change(&mut galaxy, &database, 0, "REBEL").is_none());
}

#[test]
fn pauses_nest_and_the_players_is_one_of_them() {
    let mut pause = Pause::default();
    assert!(!pause.pause(true));
    assert_eq!(pause.user_pause(true), (false, false));
    assert!(pause.pause(false) && !pause.paused);
    assert_eq!(pause.user_pause(true), (true, false));
    assert_eq!(pause.user_pause(false), (true, true));
}
