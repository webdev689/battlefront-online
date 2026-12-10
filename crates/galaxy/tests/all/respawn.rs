//! Heroes respawning: a hero tied to a structure tries only the nearest planet holding one, and waits a frame where
//! that refuses it.

use std::collections::BTreeMap;

use galaxy::{GalacticUnit, Galaxy, Planet, schedule_hero_respawn, step_hero_respawns};
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    ("Data/XML/Factions.xml", "<Factions><Faction Name=\"Empire\"/><Faction Name=\"Rebel\"/></Factions>"),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Hero\"><Behavior>DUMMY_GROUND_STRUCTURE</Behavior><Is_Named_Hero>yes</Is_Named_Hero><Respawn_Tied_To_Structure>Shipyard</Respawn_Tied_To_Structure></SpaceUnit><SpaceUnit Name=\"Shipyard\"><Behavior>DUMMY_ORBITAL_STRUCTURE</Behavior></SpaceUnit><Planet Name=\"Moon\"/><Planet Name=\"Gas\"><Planet_Surface_Accessible>no</Planet_Surface_Accessible></Planet></Units>",
    ),
];

#[test]
fn a_tied_hero_tries_only_the_nearest_planet_holding_its_structure() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let shipyard = GalacticUnit { kind: kind("Shipyard"), owner: Some("Empire".to_owned()), ..GalacticUnit::default() };
    let planet = |index: usize, type_name: &str, x: f64| Planet {
        index,
        kind: kind(type_name),
        pos: [x, 0.0, 0.0],
        owner: Some("Empire".to_owned()),
        orbital_structures: vec![shipyard.clone()],
        ..Planet::default()
    };
    let mut galaxy =
        Galaxy { planets: vec![planet(0, "Gas", 0.0), planet(1, "Moon", 10.0)], time: 1.0, ..Galaxy::default() };
    let hero = GalacticUnit { kind: kind("Hero"), ..GalacticUnit::default() };
    assert!(schedule_hero_respawn(&mut galaxy, &database, (&hero, 0), (Some("Empire"), Some("Rebel")), (2.0, false)));
    let entry = &galaxy.planets[0].killed_heroes[0];
    assert_eq!((entry.due, entry.start, galaxy.hero_respawn_next), (90.0, 30.0, Some(90.0)));
    galaxy.time = 5.0;
    assert!(step_hero_respawns(&mut galaxy, &database).is_empty());
    assert_eq!((galaxy.planets[0].killed_heroes.len(), galaxy.hero_respawn_next), (1, Some(151.0)));
    assert!(galaxy.planets[1].ground_structures.is_empty());
}
