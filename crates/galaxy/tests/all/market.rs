//! The black market: items read from their file, an uncommon item priced up, and the AI buying one by a draw.

use std::collections::BTreeMap;

use galaxy::{
    GalacticUnit, Galaxy, MarketActivation, MarketRow, PanelSide, Planet, Player, activate_black_market,
    black_market_items, buy_item, offers, type_abilities,
};
use game::Random;
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Rebel\"><Is_Playable>yes</Is_Playable></Faction><Faction Name=\"Underworld\"><Is_Playable>yes</Is_Playable></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Buyer\"><Abilities><Black_Market_Ability><Price_Modifier>1.5</Price_Modifier><Min_Respawn_Times>10, 20, 30</Min_Respawn_Times><Max_Respawn_Times>20, 40, 60</Max_Respawn_Times></Black_Market_Ability></Abilities></SpaceUnit><Planet Name=\"Moon\"><Planet_Black_Market_Modifier>50</Planet_Black_Market_Modifier></Planet></Units>",
    ),
];

const ITEMS: &str = "<BlackMarketItems><Item Name=\"Cloak\"><Faction>Underworld</Faction><Tech_Level>3</Tech_Level><Ability_Names>Cloak_Ability</Ability_Names><Base_Cost_Credits>200</Base_Cost_Credits><Uncommon_Price_Multiplier>2</Uncommon_Price_Multiplier></Item><Item Name=\"Gun\"><Faction>Underworld</Faction><Tech_Level>1</Tech_Level><Base_Cost_Credits>100</Base_Cost_Credits></Item><Item><Faction>Underworld</Faction></Item></BlackMarketItems>";

#[test]
fn the_ai_buys_from_a_corrupted_planets_market() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let items = black_market_items(Some(ITEMS.as_bytes()));
    let read: Vec<_> = items.iter().map(|item| (item.name.as_str(), item.tech, item.cost, item.uncommon)).collect();
    assert_eq!(read, [("Cloak", 3.0, 200.0, 2.0), ("Gun", 1.0, 100.0, 1.0)]);
    let buyer = database.object_type("Buyer").unwrap().place();
    let ability = type_abilities(&database, buyer)[0];
    let planet = Planet {
        kind: database.object_type("Moon").unwrap().place(),
        owner: Some("Underworld".to_owned()),
        current_corruption: Some(6),
        ..Planet::default()
    };
    let player =
        |faction: &str, credits: f64| Player { faction: faction.to_owned(), credits, tech: 2.0, ..Player::default() };
    let players = vec![player("Rebel", 1000.0), player("Underworld", 0.0)];
    let mut galaxy = Galaxy { planets: vec![planet], players, random: Random::seeded(9), ..Galaxy::default() };
    let prices: Vec<f64> =
        offers(&galaxy, &database, &items, (0, 0), Some(ability)).iter().map(|row| row.price).collect();
    assert_eq!(prices, [750.0, 225.0]);
    let actor = GalacticUnit { kind: buyer, owner: Some("Rebel".to_owned()), ..GalacticUnit::default() };
    let done = activate_black_market(
        &mut galaxy,
        &database,
        Some(&items),
        (&actor, Some("Rebel"), 0),
        (ability, PanelSide::Ai),
    );
    assert!(matches!(done, MarketActivation::Bought(Some(row)) if row.item == 1));
    assert_eq!((galaxy.players[0].credits, galaxy.players[0].black_market.clone()), (775.0, vec!["Gun".to_owned()]));
    assert_eq!(galaxy.planets[0].killed_heroes[0].due, 708.0);
    assert_eq!(galaxy.random.state(), [2_101_608_176, 2_866_509_267, 2_483_250_720, 26]);
}

#[test]
fn an_item_beyond_the_buyers_credits_is_not_bought() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let items = black_market_items(Some(ITEMS.as_bytes()));
    let player = Player { faction: "Rebel".to_owned(), credits: 100.0, ..Player::default() };
    let mut galaxy = Galaxy { players: vec![player], ..Galaxy::default() };
    let row = MarketRow { item: 0, price: 750.0, bought: false };
    assert!(!buy_item(&mut galaxy, &database, &items, 0, &row));
    assert_eq!((galaxy.players[0].credits, galaxy.players[0].black_market.len()), (100.0, 0));
}
