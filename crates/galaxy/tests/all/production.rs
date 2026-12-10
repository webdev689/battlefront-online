//! Production: prices and times cut by abilities and corruption, what may be built, and an item queued and built.

use std::collections::BTreeMap;

use galaxy::{
    GalacticUnit, Galaxy, Planet, Player, population_cap, population_used, production_block, production_context,
    production_cost, production_time, queue_unit, step_production, strategic_prerequisite,
};
use xml::Database;

const FILES: [(&str, &str); 5] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Production_Speed_Mod_Base_Vs_Tech_0>0.5</Production_Speed_Mod_Base_Vs_Tech_0></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Base_Population_Capacity>10</Base_Population_Capacity><Corruption_Galactic_Production_Price_Multipliers>1, 1.5</Corruption_Galactic_Production_Price_Multipliers></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><Planet Name=\"Kuat\"/><SpaceUnit Name=\"Station\"><Behavior>DUMMY_STAR_BASE</Behavior><Base_Level>2</Base_Level><Affiliation>Empire</Affiliation><Build_Cost_Credits>500</Build_Cost_Credits><Build_Time_Seconds>20</Build_Time_Seconds><Additional_Population_Capacity>5</Additional_Population_Capacity></SpaceUnit><SpaceUnit Name=\"Yard\"><Behavior>DUMMY_GROUND_STRUCTURE</Behavior><Abilities><Reduce_Production_Price_Ability><Price_Reduction_Percentage>0.2</Price_Reduction_Percentage><Applicable_Unit_Categories>Capital</Applicable_Unit_Categories></Reduce_Production_Price_Ability><Reduce_Production_Time_Ability><Galaxy_Wide>yes</Galaxy_Wide><Time_Reduction_Percentage>0.5</Time_Reduction_Percentage><Applicable_Unit_Types>Ship</Applicable_Unit_Types></Reduce_Production_Time_Ability></Abilities></SpaceUnit><SpaceUnit Name=\"Ship\"><Behavior>DUMMY_STARSHIP</Behavior><Affiliation>Empire</Affiliation><CategoryMask>Capital</CategoryMask><Build_Cost_Credits>401</Build_Cost_Credits><Build_Time_Seconds>15</Build_Time_Seconds><Tech_Level>1</Tech_Level><Required_Star_Base_Level>1</Required_Star_Base_Level><Population_Value>3</Population_Value></SpaceUnit></Units>",
    ),
    (
        "Data/XML/Enum/GameObjectCategoryType.xml",
        "<GameObjectCategoryType><X><Capital>1</Capital></X></GameObjectCategoryType>",
    ),
];

fn setting() -> (Database, Galaxy) {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let empire = Some("Empire".to_owned());
    let yard = GalacticUnit { kind: kind("Yard"), owner: empire.clone(), ..GalacticUnit::default() };
    let first = Planet {
        kind: kind("Kuat"),
        owner: empire.clone(),
        station: Some(kind("Station")),
        space_level: 2.0,
        ground_structures: vec![yard],
        ..Planet::default()
    };
    let second =
        Planet { kind: kind("Kuat"), index: 1, owner: empire, current_corruption: Some(2), ..Planet::default() };
    let player =
        Player { faction: "Empire".to_owned(), credits: 1000.0, tech: 1.0, max_tech: 5.0, ..Player::default() };
    let galaxy = Galaxy {
        planets: vec![first, second],
        players: vec![player],
        active: "Empire".to_owned(),
        ..Galaxy::default()
    };
    (database, galaxy)
}

#[test]
fn a_yard_cuts_its_planets_price_and_every_planets_time() {
    let (database, galaxy) = setting();
    let ship = database.object_type("Ship").unwrap().place();
    let priced = |planet: usize| {
        let context = production_context(&galaxy, &database, planet, Some("Empire"));
        (
            production_cost(&galaxy, &database, planet, Some("Empire"), ship, &context),
            production_time(&galaxy, &database, planet, Some("Empire"), ship, &context),
            production_block(&galaxy, &database, (planet, "Empire", ship), &context),
        )
    };
    assert_eq!(priced(0), (321.0, 3.733_333_333_333_333_4, None));
    // Corruption raises the price where no station stands to build it.
    assert_eq!(priced(1), (602.0, 7.5, Some("Requires a starbase")));
    let station = database.object_type("Station").unwrap().place();
    assert_eq!(strategic_prerequisite(&galaxy, &database, (0, "Empire", station)), Some("Invalid starbase level"));
    assert_eq!(
        (population_cap(&galaxy, &database, "Empire"), population_used(&galaxy, &database, "Empire")),
        (15.0, 0.0)
    );
}

#[test]
fn a_human_pays_as_an_item_is_built() {
    let (database, mut galaxy) = setting();
    let ship = database.object_type("Ship").unwrap().place();
    assert_eq!(queue_unit(&mut galaxy, &database, 0, "Empire", ship), None);
    let item = &galaxy.planets[0].production.space[0];
    assert_eq!((item.cost, item.total, item.pay_as_you_go, item.paid), (321.0, 3.733_333_333_333_333_4, true, 0.0));
    assert_eq!(galaxy.players[0].credits, 1000.0);
    let built = step_production(&mut galaxy, &database, 10.0, None, &|_| false);
    assert_eq!(built.completed.iter().map(|done| (done.planet, done.kind)).collect::<Vec<_>>(), [(0, ship)]);
    assert_eq!((galaxy.players[0].credits, galaxy.fleets.len()), (679.0, 1));
    assert_eq!(galaxy.players[0].built_counts.get("Ship"), Some(&1.0));
    assert!(galaxy.planets[0].production.space.is_empty());
    assert!(step_production(&mut galaxy, &database, 10.0, None, &|_| false).completed.is_empty());
}
