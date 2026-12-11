//! A space battle fought out: the weaker side's ships die, its station goes with its orbital structures, and the battle
//! is kept.

use std::collections::BTreeMap;

use galaxy::{Battles, ContrastList, FightContext, Fleet, Fought, GalacticUnit, Galaxy, MoveHooks, Planet};
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Enemies>Rebel</Enemies></Faction>\
         <Faction Name=\"Rebel\"><Enemies>Empire</Enemies></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Destroyer\"><AI_Combat_Power>500</AI_Combat_Power><CategoryMask>Capital</CategoryMask>\
         <Behavior>DUMMY_STARSHIP</Behavior></SpaceUnit><SpaceUnit Name=\"Corvette\"><AI_Combat_Power>10</AI_Combat_Power>\
         <CategoryMask>Capital</CategoryMask><Behavior>DUMMY_STARSHIP</Behavior></SpaceUnit><SpaceUnit Name=\"Outpost\">\
         <AI_Combat_Power>20</AI_Combat_Power><Base_Level>1</Base_Level><Behavior>DUMMY_STAR_BASE</Behavior></SpaceUnit>\
         <SpaceUnit Name=\"Mine\"/><Planet Name=\"Moon\"/></Units>",
    ),
];

#[test]
fn the_weaker_side_loses_its_ships_and_station() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let campaign = CampaignData::load(&|_| None);
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let ship = |name: &str| GalacticUnit { kind: kind(name), ..GalacticUnit::default() };
    let fleet = |owner: &str, name: &str| Fleet {
        owner: Some(owner.to_owned()),
        units: vec![ship(name)],
        dest: -1,
        ..Fleet::default()
    };
    let rebel = Some("Rebel".to_owned());
    let mut galaxy = Galaxy {
        planets: vec![Planet {
            kind: kind("Moon"),
            owner: rebel.clone(),
            station: Some(kind("Outpost")),
            space_level: 1.0,
            orbital_structures: vec![GalacticUnit { owner: rebel, ..ship("Mine") }],
            ..Planet::default()
        }],
        links: vec![Vec::new()],
        fleets: vec![fleet("Empire", "Destroyer"), fleet("Rebel", "Corvette")],
        time: 4.0,
        ..Galaxy::default()
    };
    let contrast =
        vec![("CAPITAL".to_owned(), ContrastList { types: Vec::new(), kinds: vec![("Capital".to_owned(), 1.0)] })];
    let entry = |_: usize, _: usize| false;
    let hooks = MoveHooks { story_entry: &entry, ai: None };
    let is_human = |_: Option<&str>| false;
    let context = FightContext {
        data: (&database, &campaign),
        contrast: &contrast,
        story: true,
        bounty: (true, false),
        hooks: &hooks,
        is_human: &is_human,
    };
    let mut battles = Battles::default();
    let (row, events) = battles.space(&mut galaxy, &context, (0, Some("Empire"), Some("Rebel")));
    assert!(row.attacker_won);
    assert_eq!(galaxy.fleets.len(), 1);
    assert_eq!((galaxy.planets[0].station, galaxy.planets[0].space_level), (None, 0.0));
    assert!(galaxy.planets[0].orbital_structures.is_empty());
    assert!(events.iter().any(|event| matches!(event, Fought::StationChanged { new: None, .. })));
    assert_eq!((battles.history.len(), galaxy.planets[0].last_space_conflict), (1, Some(4.0)));
}
