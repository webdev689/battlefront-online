//! Campaign settings: limits, defaults read as numbers are, the credits slider, a shifted tech range, and custom
//! settings and a shared setup applied.

use std::collections::BTreeMap;

use galaxy::{
    CampaignSettings, Galaxy, Player, SetupOptions, apply_campaign_settings, apply_ground_auto_resolve,
    campaign_defaults, campaign_limits, credit_steps, credits_at, tech_range,
};
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    ("Data/XML/GameConstants.xml", "<GameConstants/>"),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Rebel\"/><Faction Name=\"Empire\"><Displayed_Tech_Level_Adjustment>1</Displayed_Tech_Level_Adjustment></Faction></Factions>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Main\"><Max_Custom_Starting_Credits>7777</Max_Custom_Starting_Credits><Starting_Credits>rebel, 0x10</Starting_Credits></SpaceUnit><SpaceUnit Name=\"Locked\"><Build_Initially_Locked>yes</Build_Initially_Locked><Build_Can_Be_Unlocked_By_Slicer>yes</Build_Can_Be_Unlocked_By_Slicer><Tech_Level>2</Tech_Level><Affiliation>Rebel, Empire</Affiliation></SpaceUnit></Units>",
    ),
];

#[test]
fn custom_settings_are_read_and_applied_as_the_reference_does() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let campaign = database.object_type("Main").unwrap();
    let limits = campaign_limits(&campaign);
    assert_eq!((limits.min_tech, limits.max_tech, limits.max_credits), (1.0, 5.0, 7777.0));
    assert_eq!((credit_steps(&limits), credits_at(&limits, 0.33)), (8.0, 3000.0));
    let defaults = campaign_defaults(&campaign, "Rebel");
    assert_eq!((defaults.credits, defaults.tech, defaults.max_tech), (16.0, 0.0, 5.0));
    assert_eq!(tech_range(&database, &limits, "Empire"), (0.0, 4.0, 1.0));
    let player = |faction: &str| Player { faction: faction.to_owned(), tech: 1.0, max_tech: 5.0, ..Player::default() };
    let mut galaxy = Galaxy { players: vec![player("Rebel"), player("Empire")], ..Galaxy::default() };
    let chosen =
        CampaignSettings { custom: true, credits: 5000.0, tech: 3.0, max_tech: 4.0, auto_resolve: 1.0, ..defaults };
    apply_campaign_settings(&mut galaxy, &database, &chosen, "Rebel");
    let options = SetupOptions {
        ground_auto_resolve: Some(true),
        land_pop_cap: Some(12.5),
        space_pop_cap: Some(20_000.0),
        ..SetupOptions::default()
    };
    apply_ground_auto_resolve(&mut galaxy, Some(&options));
    let players: Vec<_> = galaxy
        .players
        .iter()
        .map(|player| (player.credits, player.tech, player.max_tech, player.unlocked_types.clone()))
        .collect();
    assert_eq!(players, [(5000.0, 3.0, 4.0, vec!["Locked".to_owned()]), (5000.0, 2.0, 3.0, Vec::new())]);
    assert_eq!((galaxy.campaign_auto_resolve, galaxy.ground_auto_resolve), (Some(1.0), Some(true)));
    assert_eq!((galaxy.land_pop_cap, galaxy.space_pop_cap, galaxy.random_events), (15.0, 10_000.0, None));
}
