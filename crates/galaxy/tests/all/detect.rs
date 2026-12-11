//! Detection: a generic hero finds a named one stealthed by surely, once its interval has passed, and the named hero's
//! fleet, left empty, is dropped.

use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, step_detection};

use crate::database;

const OBJECTS: &str = "<SpaceUnit Name=\"Hunter\"><Is_Generic_Hero>yes</Is_Generic_Hero><Abilities>\
    <Detect_Hero_Ability Name=\"Look\"><Detection_Chance>0</Detection_Chance>\
    <Detect_Interval_In_Seconds>2</Detect_Interval_In_Seconds></Detect_Hero_Ability>\
    <Eliminate_Hero_Ability><Activation_Style>Hero_Detected</Activation_Style></Eliminate_Hero_Ability>\
    </Abilities></SpaceUnit><SpaceUnit Name=\"Spy\"><Is_Named_Hero>yes</Is_Named_Hero><Abilities>\
    <Galactic_Stealth_Ability/></Abilities></SpaceUnit><Planet Name=\"Moon\"/>";

#[test]
fn a_generic_hero_surely_finds_a_named_one_once_its_interval_has_passed() {
    let database = database("<Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/>", OBJECTS);
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let hunter = GalacticUnit { kind: kind("Hunter"), owner: Some("Empire".to_owned()), ..GalacticUnit::default() };
    let spy = GalacticUnit { kind: kind("Spy"), ..GalacticUnit::default() };
    let mut galaxy = Galaxy {
        planets: vec![Planet { kind: kind("Moon"), garrison: vec![hunter], ..Planet::default() }],
        fleets: vec![Fleet { owner: Some("Rebel".to_owned()), units: vec![spy], planet: 0, ..Fleet::default() }],
        time: 1.0,
        ..Galaxy::default()
    };
    assert!(step_detection(&mut galaxy, &database).is_empty());
    assert_eq!(galaxy.planets[0].garrison[0].detect_next.get("LOOK"), Some(&3.0));
    galaxy.time = 3.0;
    let despawned = step_detection(&mut galaxy, &database);
    assert_eq!(despawned.iter().map(|unit| unit.kind).collect::<Vec<_>>(), [kind("Spy")]);
    assert!(galaxy.fleets.is_empty());
    assert_eq!(galaxy.planets[0].garrison[0].detect_next.get("LOOK"), Some(&5.0));
}
