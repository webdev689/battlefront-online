//! Corruption: a dead actor refused; corrupt militia begun, completed with their bonus and unlock, and their leaving
//! turning the planet over to the neutral faction.

use std::collections::BTreeMap;

use galaxy::{
    CorruptionTurn, GalacticUnit, Galaxy, PanelSide, Planet, Player, choices_of, execute_corruption,
    set_corruption_now, step_corruption,
};
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Underworld\"><Benefits_From_Corruption>yes</Benefits_From_Corruption></Faction><Faction Name=\"Rebel\"/><Faction Name=\"Neutral\"><Is_Neutral>yes</Is_Neutral></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><GroundCompany Name=\"Thugs\"><Behavior>DUMMY_GROUND_COMPANY</Behavior><Company_Transport_Unit>Transport</Company_Transport_Unit></GroundCompany><SpaceUnit Name=\"Transport\"/><SpaceUnit Name=\"Base\"/><SpaceUnit Name=\"Agent\"/><SpaceUnit Name=\"Militia\"><Build_Cost_Credits>80</Build_Cost_Credits></SpaceUnit><Planet Name=\"Moon\"><Corruption_1_Type>Corrupt_Militia</Corruption_1_Type><Corruption_1_Credit_Cost>100</Corruption_1_Credit_Cost><Corruption_1_Success_Credit_Bonus>40</Corruption_1_Success_Credit_Bonus><Corruption_1_Success_Unlock_Unit_Type>Militia</Corruption_1_Success_Unlock_Unit_Type></Planet></Units>",
    ),
];

#[test]
fn corrupt_militia_begin_complete_and_leave_in_revolt() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let campaign = CampaignData::default();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let unit = |name: &str, owner: &str| GalacticUnit {
        kind: kind(name),
        owner: Some(owner.to_owned()),
        ..GalacticUnit::default()
    };
    let planet = Planet {
        kind: kind("Moon"),
        owner: Some("Rebel".to_owned()),
        station: Some(kind("Base")),
        space_level: 1.0,
        garrison: vec![unit("Thugs", "Rebel"), unit("Thugs", "Neutral")],
        ground_structures: vec![unit("Base", "Rebel")],
        ..Planet::default()
    };
    let players = vec![
        Player { faction: "Underworld".to_owned(), credits: 500.0, ..Player::default() },
        Player { faction: "Rebel".to_owned(), ..Player::default() },
    ];
    let mut galaxy = Galaxy { planets: vec![planet], links: vec![Vec::new()], players, time: 3.0, ..Galaxy::default() };
    let choice = choices_of(&database, &database.object_type("Moon").unwrap())[0].clone();
    assert_eq!((choice.kind, choice.cost), (4, 100.0));
    let turn = CorruptionTurn { side: PanelSide::Ai, missions: true, tactical_busy: false, story: true };
    let dead = GalacticUnit { dead: true, ..unit("Agent", "Underworld") };
    assert!(execute_corruption(&mut galaxy, &database, (&dead, Some("Underworld"), 0, None), &choice, turn).is_none());
    let agent = unit("Agent", "Underworld");
    assert!(execute_corruption(&mut galaxy, &database, (&agent, Some("Underworld"), 0, None), &choice, turn).is_some());
    let at = &galaxy.planets[0];
    assert_eq!((at.corruption_pending, at.corruption_end), (Some(4), 8.0));
    assert_eq!((galaxy.players[0].credits, galaxy.players[0].corruption_missions[4]), (400.0, 1.0));
    galaxy.time = 8.0;
    step_corruption(&mut galaxy, (&database, &campaign));
    assert_eq!(galaxy.planets[0].current_corruption, Some(4));
    assert_eq!(
        (galaxy.players[0].unlocked_types.clone(), galaxy.players[0].credits),
        (vec!["Militia".to_owned()], 440.0)
    );
    let changed = set_corruption_now(&mut galaxy, (&database, &campaign), 0, -1).unwrap();
    assert!(changed.revolt.is_some());
    let at = &galaxy.planets[0];
    assert_eq!((at.owner.as_deref(), at.station, at.ground_structures.len()), (Some("Neutral"), None, 0));
    assert_eq!(at.garrison.iter().map(|unit| unit.owner.as_deref()).collect::<Vec<_>>(), [Some("Neutral")]);
    let fleet = &galaxy.fleets[0];
    assert_eq!(
        (fleet.owner.as_deref(), fleet.units[0].kind, fleet.units[0].carries),
        (Some("Rebel"), kind("Transport"), Some(kind("Thugs")))
    );
    assert!(galaxy.players[0].unlocked_types.is_empty());
}

#[test]
fn a_named_hero_spent_leaves_to_respawn_and_its_empty_fleet_goes() {
    let units = FILES[3].1.replace("<SpaceUnit Name=\"Agent\"/>", "<SpaceUnit Name=\"Agent\"/><SpaceUnit Name=\"Smuggler\"><Is_Named_Hero>yes</Is_Named_Hero></SpaceUnit>").replace(
        "<Corruption_1_Credit_Cost>100</Corruption_1_Credit_Cost>",
        "<Corruption_1_Credit_Cost>100</Corruption_1_Credit_Cost><Corruption_1_Required_Unit_Type>Smuggler</Corruption_1_Required_Unit_Type><Corruption_1_Required_Unit_Count>1</Corruption_1_Required_Unit_Count>",
    );
    let constants = "<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet><Default_Hero_Respawn_Time>30</Default_Hero_Respawn_Time></GameConstants>";
    let files: BTreeMap<&str, &str> =
        [FILES[0], ("Data/XML/GameConstants.xml", constants), FILES[2], ("Data/XML/Units.xml", units.as_str())]
            .into_iter()
            .collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let fleet = |name: &str| galaxy::Fleet {
        owner: Some("Underworld".to_owned()),
        units: vec![GalacticUnit { kind: kind(name), ..GalacticUnit::default() }],
        ..galaxy::Fleet::default()
    };
    let planet = Planet { kind: kind("Moon"), owner: Some("Rebel".to_owned()), ..Planet::default() };
    let player = Player { faction: "Underworld".to_owned(), credits: 500.0, ..Player::default() };
    let mut galaxy = Galaxy {
        planets: vec![planet],
        links: vec![Vec::new()],
        fleets: vec![fleet("Smuggler"), fleet("Agent")],
        players: vec![player],
        time: 3.0,
        ..Galaxy::default()
    };
    let choice = choices_of(&database, &database.object_type("Moon").unwrap())[0].clone();
    let turn = CorruptionTurn { side: PanelSide::Ai, missions: true, tactical_busy: false, story: true };
    let agent = GalacticUnit { kind: kind("Agent"), owner: Some("Underworld".to_owned()), ..GalacticUnit::default() };
    assert!(execute_corruption(&mut galaxy, &database, (&agent, Some("Underworld"), 0, None), &choice, turn).is_some());
    let fleets: Vec<Vec<usize>> =
        galaxy.fleets.iter().map(|fleet| fleet.units.iter().map(|unit| unit.kind).collect()).collect();
    assert_eq!(fleets, [vec![kind("Agent")]]);
    let killed: Vec<&str> = galaxy.planets[0].killed_heroes.iter().map(|entry| entry.kind.as_str()).collect();
    assert_eq!(killed, ["Smuggler", "Agent"]);
}
