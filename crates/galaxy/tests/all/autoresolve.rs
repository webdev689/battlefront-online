//! Auto-resolve: the contrast table drops an entry whose categories an earlier one has; a strong side overruns a weak
//! one, whose units all fall, and the winner keeps what its budget pays for.

use std::collections::BTreeMap;

use galaxy::{
    AutoOptions, CombatantOptions, ContrastList, StrategicCache, auto_combatant, native_auto_contrast,
    resolve_auto_battle,
};
use xml::Database;

const FILES: [(&str, &str); 5] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Overrun_Auto_Resolve_Multiple>3</Overrun_Auto_Resolve_Multiple></GameConstants>",
    ),
    (
        "Data/XML/Factions.xml",
        "<Factions><Faction Name=\"Empire\"><Is_Playable>yes</Is_Playable></Faction><Faction Name=\"Rebel\"/></Factions>",
    ),
    (
        "Data/XML/Enum/GameObjectCategoryType.xml",
        "<GameObjectCategoryType><Fighter>1</Fighter><Capital>2</Capital></GameObjectCategoryType>",
    ),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Destroyer\"><AI_Combat_Power>400</AI_Combat_Power><CategoryMask>Capital</CategoryMask></SpaceUnit>\
         <SpaceUnit Name=\"Wing\"><AI_Combat_Power>20</AI_Combat_Power><CategoryMask>Fighter</CategoryMask></SpaceUnit></Units>",
    ),
];

#[test]
fn a_strong_side_overruns_a_weak_one() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let list = |weight: f64| ContrastList { types: Vec::new(), kinds: vec![("Capital".to_owned(), weight)] };
    let contrast = native_auto_contrast(
        &database,
        vec![("FIGHTER".to_owned(), list(2.0)), ("Fighter".to_owned(), list(3.0)), ("CAPITAL".to_owned(), list(1.0))],
    );
    assert_eq!(contrast.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["FIGHTER", "CAPITAL"]);
    let cache = StrategicCache::default();
    let unit = |name: &str, owner: &str| {
        auto_combatant(&database, &cache, (kind(name), Some(owner)), CombatantOptions::default())
    };
    let attacker = [unit("Destroyer", "Empire"), unit("Destroyer", "Empire")];
    let defender = [unit("Wing", "Rebel")];
    let result = resolve_auto_battle(
        (&database, &cache),
        (&attacker, &defender),
        &contrast,
        AutoOptions::default(),
        &mut || 0.0,
    );
    assert_eq!((result.winner, result.retreat), (0, Some(true)));
    assert!(result.sides[1].alive.is_empty());
    assert_eq!(result.initial[0][0].power, 800.0);
    assert!(!result.sides[0].alive.is_empty());
}
