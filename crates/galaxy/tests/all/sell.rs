//! Selling: a company led by a hero is kept, a hero always sellable is sold, a fleet emptied goes, and a cost below
//! 0 pays nothing but sells for 1.

use std::collections::BTreeMap;

use galaxy::{Fleet, GalacticUnit, Galaxy, Planet, Player, UnitPlace, can_sell, sell_record};
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants><Credit_Cap_Per_Planet>-1</Credit_Cap_Per_Planet></GameConstants>"),
    ("Data/XML/Factions.xml", "<Factions><Faction Name=\"Empire\"/></Factions>"),
    (
        "Data/XML/Units.xml",
        "<Units><GroundCompany Name=\"Company\"><Company_Units>Man, Leader</Company_Units><Build_Cost_Credits>300</Build_Cost_Credits></GroundCompany><GroundInfantry Name=\"Man\"/><GroundInfantry Name=\"Leader\"><Is_Generic_Hero>yes</Is_Generic_Hero></GroundInfantry><SpaceUnit Name=\"Cruiser\"><Build_Cost_Credits>-31</Build_Cost_Credits></SpaceUnit><SpaceUnit Name=\"Ace\"><Is_Named_Hero>yes</Is_Named_Hero><Is_Sellable>Sellable_Always</Is_Sellable><Build_Cost_Credits>91</Build_Cost_Credits></SpaceUnit><Planet Name=\"Moon\"/></Units>",
    ),
];

#[test]
fn heroes_are_kept_unless_always_sellable_and_sales_pay_half() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let unit = |name: &str| GalacticUnit { kind: kind(name), ..GalacticUnit::default() };
    let empire = Some("Empire".to_owned());
    let fleet = |name: &str| Fleet { owner: empire.clone(), planet: 0, units: vec![unit(name)], ..Fleet::default() };
    let planet = Planet {
        kind: kind("Moon"),
        owner: empire.clone(),
        garrison: vec![GalacticUnit { owner: empire.clone(), ..unit("Company") }],
        ..Planet::default()
    };
    let players = vec![Player { faction: "Empire".to_owned(), credits: 10.0, ..Player::default() }];
    let mut galaxy =
        Galaxy { planets: vec![planet], fleets: vec![fleet("Cruiser"), fleet("Ace")], players, ..Galaxy::default() };
    let (company, cruiser) = (UnitPlace::Garrison { planet: 0, unit: 0 }, UnitPlace::Fleet { fleet: 0, unit: 0 });
    assert!(!can_sell(&galaxy, &database, company, Some("empire")));
    assert!(can_sell(&galaxy, &database, UnitPlace::Fleet { fleet: 1, unit: 0 }, Some("Empire")));
    assert_eq!(sell_record(&mut galaxy, &database, cruiser, Some("EMPIRE")), 1.0);
    assert_eq!((galaxy.fleets.len(), galaxy.players[0].credits), (1, 10.0));
    assert_eq!(sell_record(&mut galaxy, &database, UnitPlace::Fleet { fleet: 0, unit: 0 }, Some("Empire")), 45.0);
    assert_eq!(galaxy.players[0].credits, 55.0);
}
