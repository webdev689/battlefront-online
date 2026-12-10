//! The slicer: a draw a little above the chance still succeeds, as the reference scales its draw by 0.999.

use std::collections::BTreeMap;

use galaxy::{GalacticUnit, Galaxy, Planet, Player, SliceRow, execute_slice};
use game::Random;
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    ("Data/XML/Factions.xml", "<Factions><Faction Name=\"Rebel\"/><Faction Name=\"Empire\"/></Factions>"),
    ("Data/XML/Units.xml", "<Units><SpaceUnit Name=\"Slicer\"/><SpaceUnit Name=\"X\"/><Planet Name=\"Moon\"/></Units>"),
];

#[test]
fn a_draw_just_above_the_chance_still_slices() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let draw = Random::seeded(7).draw();
    assert_eq!(draw, 0.044_493_563_007_563_35);
    let chance = draw * 0.9995;
    let player = Player { faction: "Rebel".to_owned(), credits: 100.0, tech: 1.0, max_tech: 5.0, ..Player::default() };
    let planet = Planet { kind: kind("Moon"), owner: Some("Empire".to_owned()), ..Planet::default() };
    let mut galaxy = Galaxy {
        planets: vec![planet],
        players: vec![player],
        time: 2.0,
        random: Random::seeded(7),
        ..Galaxy::default()
    };
    let slicer = GalacticUnit { kind: kind("Slicer"), ..GalacticUnit::default() };
    let row = SliceRow { kind: kind("X"), cost: 40.0, chance };
    let done = execute_slice(&mut galaxy, &database, (&slicer, Some("Rebel"), 0), &row, (false, 10.0)).unwrap();
    assert!(done.success);
    assert_eq!((galaxy.players[0].credits, galaxy.players[0].unlocked_types.clone()), (60.0, vec!["X".to_owned()]));
    let killed = &galaxy.planets[0].killed_heroes[0];
    assert_eq!((killed.kind.as_str(), killed.due), ("Slicer", 360.0));
    assert_eq!(galaxy.random.state(), [1_169_273_848, 2_474_914_466, 1_303_655_298, 23]);
}
