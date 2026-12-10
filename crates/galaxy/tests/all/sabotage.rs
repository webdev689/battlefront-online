//! Sabotage: a price raised by the sabotage before, and a starbase lowered with its queued upgrade given back.

use std::collections::BTreeMap;

use galaxy::{
    GalacticUnit, Galaxy, PanelSide, Planet, Player, Production, ProductionItem, Sabotaged, activate_sabotage,
    sabotage_options, sabotage_price, type_abilities,
};
use game::Random;
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>"),
    ("Data/XML/Factions.xml", "<Factions><Faction Name=\"Rebel\"/><Faction Name=\"Empire\"/></Factions>"),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Barracks\"><Sabotage_Cost_Credits>100</Sabotage_Cost_Credits></SpaceUnit><SpaceUnit Name=\"S1\"><Base_Level>1</Base_Level></SpaceUnit><SpaceUnit Name=\"S2\"><Base_Level>2</Base_Level><Next_Level_Base>S3</Next_Level_Base><Prev_Level_Base>S1</Prev_Level_Base></SpaceUnit><SpaceUnit Name=\"S3\"><Base_Level>3</Base_Level></SpaceUnit><SpaceUnit Name=\"Saboteur\"><Abilities><Sabotage_Ability><Can_Reduce_Starbase_Level>yes</Can_Reduce_Starbase_Level><Sabotage_Cost_Increase_Factor>1.5</Sabotage_Cost_Increase_Factor></Sabotage_Ability></Abilities></SpaceUnit><Planet Name=\"Moon\"/></Units>",
    ),
];

#[test]
fn a_starbase_lowered_gives_back_its_queued_upgrade() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let ability = type_abilities(&database, kind("Saboteur"))[0];
    let empire = Some("Empire".to_owned());
    let upgrade = ProductionItem { kind: kind("S3"), owner: empire.clone(), cost: 100.0, ..ProductionItem::default() };
    let planet = Planet {
        kind: kind("Moon"),
        owner: empire.clone(),
        station: Some(kind("S2")),
        space_level: 2.0,
        ground_structures: vec![GalacticUnit { kind: kind("Barracks"), owner: empire, ..GalacticUnit::default() }],
        production: Production { space: vec![upgrade], ground: Vec::new() },
        sabotage_count: 3.0,
        ..Planet::default()
    };
    let player = |faction: &str, credits: f64| Player { faction: faction.to_owned(), credits, ..Player::default() };
    let players = vec![player("Rebel", 1000.0), player("Empire", 5.0)];
    let mut galaxy = Galaxy { planets: vec![planet], players, random: Random::seeded(11), ..Galaxy::default() };
    assert_eq!(sabotage_price(&database, ability, (&galaxy.planets[0], kind("Barracks")), false), 338.0);
    assert_eq!(sabotage_options(ability, &galaxy.planets[0], Some("Rebel")), [1]);
    let saboteur = GalacticUnit { kind: kind("Saboteur"), owner: Some("Rebel".to_owned()), ..GalacticUnit::default() };
    let done = activate_sabotage(&mut galaxy, &database, (&saboteur, Some("Rebel"), 0), ability, PanelSide::Ai);
    assert_eq!(done, Sabotaged::Done { code: 1, done: true });
    let at = &galaxy.planets[0];
    assert_eq!((at.station, at.space_level, at.production.space.len()), (Some(kind("S1")), 1.0, 0));
    assert_eq!(galaxy.players.iter().map(|player| player.credits).collect::<Vec<_>>(), [1000.0, 105.0]);
    assert_eq!(galaxy.random.state(), [3_949_341_626, 191_452_755, 663_667_362, 28]);
}
