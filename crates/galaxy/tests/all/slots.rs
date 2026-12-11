//! Ability slots: a carried company's spy offers its slot by a name the constants list in another case, and a story
//! switching the ability off by the company's type takes it away.

use std::collections::BTreeMap;

use galaxy::{GalacticUnit, Galaxy, PanelSide, Planet, Player, SlotContext, is_hero, set_ability_override, slot_for};
use xml::Database;

const FILES: [(&str, &str); 4] = [
    ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
    (
        "Data/XML/GameConstants.xml",
        "<GameConstants><Activated_System_Spy_Ability_Names>spy_eye, Other</Activated_System_Spy_Ability_Names><Activated_Neutralize_Hero_Ability_Names>Snipe</Activated_Neutralize_Hero_Ability_Names></GameConstants>",
    ),
    ("Data/XML/Factions.xml", "<Factions><Faction Name=\"Rebel\"/><Faction Name=\"Empire\"/></Factions>"),
    (
        "Data/XML/Units.xml",
        "<Units><SpaceUnit Name=\"Spy\"><Abilities><Neutralize_Hero_Ability Name=\"Snipe\"/><System_Spy_Ability Name=\"Spy_Eye\"/></Abilities></SpaceUnit><GroundCompany Name=\"Team\"><Company_Units>Spy</Company_Units></GroundCompany><SpaceUnit Name=\"Ship\"/><Planet Name=\"World\"/></Units>",
    ),
];

#[test]
fn a_carried_spy_offers_its_slot_until_a_story_switches_it_off() {
    let files: BTreeMap<&str, &str> = FILES.into_iter().collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let kind = |name: &str| database.object_type(name).unwrap().place();
    let planet = Planet { kind: kind("World"), owner: Some("Empire".to_owned()), ..Planet::default() };
    let player = Player { faction: "Rebel".to_owned(), ..Player::default() };
    let mut galaxy = Galaxy { planets: vec![planet], players: vec![player], ..Galaxy::default() };
    let unit = GalacticUnit { kind: kind("Ship"), carries: Some(kind("Team")), ..GalacticUnit::default() };
    let context = |can_neutralize| SlotContext { side: PanelSide::Ai, items: None, can_neutralize };
    let slot = |galaxy: &Galaxy, can_neutralize| {
        slot_for(galaxy, &database, (&unit, Some("Rebel"), 0), &context(can_neutralize))
            .map(|slot| (slot.code, slot.text))
    };
    assert_eq!(slot(&galaxy, None), Some((3, "TEXT_ABILITY_SLOT_SPY")));
    assert_eq!(slot(&galaxy, Some(false)), Some((3, "TEXT_ABILITY_SLOT_SPY")));
    set_ability_override(&mut galaxy, Some(0), "Team", "Spy_Eye", true);
    assert_eq!(slot(&galaxy, Some(false)), None);
    assert!(!is_hero(&database, &unit));
}
