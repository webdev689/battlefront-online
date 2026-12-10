//! What planets' abilities give and the economy: a small galaxy whose values the reference gave.

use std::collections::BTreeMap;

use galaxy::{
    GalacticUnit, Galaxy, Planet, Player, Route, Term, battle_upgrades, credit_cap, fiscal_cycle_seconds,
    give_free_upgrades, planet_income, player_income, step_income, tech_factor,
};
use game::Random;
use xml::{CampaignData, Database};

const FILES: [(&str, &str); 5] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Fiscal_Cycle_Time_In_Secs>10.01</Fiscal_Cycle_Time_In_Secs><Political_Income_Curve>0 0 1 1 5 2</Political_Income_Curve><Corruption_Choice_Income_Percentage>0.1 0.1 0.1 0.1 0.1 0.1 0.1 0.1 0.9</Corruption_Choice_Income_Percentage><Credit_Cap_Per_Planet>1000</Credit_Cap_Per_Planet><Black_Market_Income_Mult_Min>0.5</Black_Market_Income_Mult_Min><Black_Market_Income_Mult_Max>1.5</Black_Market_Income_Mult_Max></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Force_Alignment>Light</Force_Alignment></Faction><Faction Name=\"Rebel\"/><Faction Name=\"Hutts\"><Benefits_From_Corruption>yes</Benefits_From_Corruption><Automatic_Planetary_Corruption_Upgrade_Type>Up0, Up1</Automatic_Planetary_Corruption_Upgrade_Type></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><Planet Name=\"P0\"><Planet_Credit_Value>100</Planet_Credit_Value><Force_Strength>1</Force_Strength><The_Force>light</The_Force><Abilities><Reduce_Technology_Price_Ability><Price_Reduction_Percentage>0.25</Price_Reduction_Percentage></Reduce_Technology_Price_Ability><Galaxy_Wide_Upgrade_Ability><Space_Upgrade_Type>Up0</Space_Upgrade_Type></Galaxy_Wide_Upgrade_Ability></Abilities></Planet><Planet Name=\"P1\"><Planet_Credit_Value>50</Planet_Credit_Value><Planet_Black_Market_Influences>yes</Planet_Black_Market_Influences></Planet><SpaceUnit Name=\"Mine\"><Abilities><Planet_Income_Bonus_Ability><Percentage_Income_Modifier>0.1</Percentage_Income_Modifier><Absolute_Income_Modifier>5</Absolute_Income_Modifier></Planet_Income_Bonus_Ability></Abilities></SpaceUnit><SpaceUnit Name=\"Arena\"><Abilities><Planet_Income_Gambling_Ability><Min_Income_Modifier>-0.5</Min_Income_Modifier><Max_Income_Modifier>1</Max_Income_Modifier><Chance_To_Win>0.5</Chance_To_Win><Evaluation_Interval_In_Secs>5</Evaluation_Interval_In_Secs></Planet_Income_Gambling_Ability></Abilities></SpaceUnit><UpgradeObject Name=\"Up0\"><Affiliation>Empire</Affiliation><Next_Upgrade_Level_Type>Up1</Next_Upgrade_Level_Type></UpgradeObject><UpgradeObject Name=\"Up1\"><Affiliation>Empire</Affiliation><Previous_Upgrade_Level_Type>Up0</Previous_Upgrade_Level_Type></UpgradeObject><UpgradeObject Name=\"Up2\"><Affiliation>Rebel</Affiliation></UpgradeObject></Units>",
    ),
    ("Data/XML/TradeRouteFiles.xml", "<Files><File>Routes.xml</File></Files>"),
];
const ROUTES: &str =
    "<Routes><TradeRoute Name=\"R0\"><Credit_Gain_Factor>0.5</Credit_Gain_Factor></TradeRoute></Routes>";

fn data() -> (Database, CampaignData) {
    let mut files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    files.insert("Data/XML/Routes.xml", ROUTES);
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    (Database::load(&read).unwrap(), CampaignData::load(&read))
}

fn galaxy(database: &Database) -> Galaxy {
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let owned =
        |name: &str| GalacticUnit { kind: kind(name), owner: Some("Empire".to_owned()), ..GalacticUnit::default() };
    let first = Planet {
        kind: kind("P0"),
        owner: Some("Empire".to_owned()),
        political_value: Some(3.0),
        ground_structures: vec![owned("Mine"), owned("Arena")],
        ..Planet::default()
    };
    let second = Planet {
        kind: kind("P1"),
        index: 1,
        owner: Some("Rebel".to_owned()),
        current_corruption: Some(8),
        credit_siphon_owner: Some("Hutts".to_owned()),
        credit_siphon_pct: Some(0.25),
        credit_siphon_end: 100.0,
        ..Planet::default()
    };
    let player = |faction: &str, credits: f64| Player { faction: faction.to_owned(), credits, ..Player::default() };
    Galaxy {
        planets: vec![first, second],
        routes: vec![Route { kind: 0, a: 0, b: 1 }],
        players: vec![player("Empire", 900.0), player("Rebel", 0.0), player("Hutts", 0.0)],
        random: Random::seeded(7),
        ..Galaxy::default()
    }
}

#[test]
fn planets_cut_prices_and_carry_upgrades_for_their_holders() {
    let (database, _) = data();
    let galaxy = galaxy(&database);
    assert_eq!(tech_factor(&galaxy, &database, Some("Empire")), 0.75);
    assert_eq!(tech_factor(&galaxy, &database, Some("Rebel")), 1.0);
    // The second planet's corruption is of a ninth kind, which brings the Hutts no upgrade.
    for planet in [Some(1), Some(0)] {
        let upgrades = battle_upgrades(&galaxy, &database, planet);
        assert_eq!(upgrades.keys().collect::<Vec<_>>(), ["Empire"]);
        assert_eq!(
            (upgrades["Empire"].space.as_slice(), upgrades["Empire"].land.len()),
            (["Up0".to_owned()].as_slice(), 0)
        );
    }
    let mut given = Vec::new();
    give_free_upgrades(&database, &["Up0", "Up1", "Up2"], "Empire", |_| false, |kind| given.push(kind));
    assert_eq!(given, [database.object_type("Up0").unwrap().place()]);
}

#[test]
fn a_planet_earns_its_value_with_alignment_politics_and_structures() {
    let (database, campaign) = data();
    let galaxy = galaxy(&database);
    let mut terms = Vec::new();
    let income =
        planet_income(&galaxy, (&database, &campaign), &galaxy.planets[0], Some("Empire"), None, Some(&mut terms));
    assert_eq!(income, 215.0);
    let expected = [
        ("TEXT_ECONOMY_BASE_INCOME", 100.0),
        ("TEXT_INCOME_FORCE_ALIGNMENT", 50.0),
        ("TEXT_INCOME_POLITICAL_CONTROL", 50.0),
        ("Mine", 15.0),
    ];
    assert_eq!(terms, expected.map(|(label, value)| Term { label: label.to_owned(), value }));
    assert_eq!(fiscal_cycle_seconds(&database), 10.0);
    assert_eq!(credit_cap(&galaxy, &database, "Hutts"), 1000.0);
}

#[test]
fn a_siphon_pays_but_a_ninth_kind_of_corruption_does_not() {
    let (database, campaign) = data();
    let mut galaxy = galaxy(&database);
    assert_eq!(player_income(&mut galaxy, (&database, &campaign), "Hutts", false), 12.5);
    assert_eq!(galaxy.planets[1].credit_siphon_amount, 12.5);
}

#[test]
fn a_cycle_pays_every_player_and_the_black_market_sets_its_multiplier() {
    let (database, campaign) = data();
    let mut galaxy = galaxy(&database);
    assert!(step_income(&mut galaxy, (&database, &campaign), 9.99).is_empty());
    let paid = step_income(&mut galaxy, (&database, &campaign), 0.02);
    let paid: Vec<(&str, f64)> = paid.iter().map(|payment| (payment.owner.as_str(), payment.amount)).collect();
    assert_eq!(paid, [("Empire", 299.847_869_873_046_9), ("Rebel", 37.5), ("Hutts", 12.5)]);
    let credits: Vec<f64> = galaxy.players.iter().map(|player| player.credits).collect();
    assert_eq!(credits, [1000.0, 37.5, 12.5]);
    let fiscal = galaxy.fiscal.unwrap();
    assert_eq!((fiscal.cycle, fiscal.previous, fiscal.next), (1, 10.0, 20.0));
    let gambling = galaxy.planets[0].gambling.unwrap();
    assert_eq!((gambling.next, gambling.modifier), (14.99, 0.848_478_716_099_634_8));
    assert_eq!(
        galaxy.planets.iter().map(|planet| planet.income_mult).collect::<Vec<_>>(),
        [Some(1.0), Some(0.809_139_275_224_879_4)]
    );
    assert_eq!(galaxy.random.draws(), 3);
}
