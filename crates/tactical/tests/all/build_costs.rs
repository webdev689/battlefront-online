//! What building costs by a battle's rules, as the reference prices it.

use std::collections::BTreeMap;

use game::RuleMode;
use xml::Database;

use tactical::{build_list_tag, pad_cost, tactical_cost};

const UNITS: &str = "<Units><SpaceUnit Name=\"Pad_Turret\">\
    <Tactical_Build_Cost_Multiplayer>300</Tactical_Build_Cost_Multiplayer>\
    <Tactical_Build_Cost_Campaign>450.6</Tactical_Build_Cost_Campaign></SpaceUnit>\
    <SpaceUnit Name=\"Pad_Shield\"><Tactical_Build_Cost_Multiplayer>-120.5</Tactical_Build_Cost_Multiplayer>\
    <Tactical_Build_Cost_Campaign>0</Tactical_Build_Cost_Campaign></SpaceUnit></Units>";
const FACTIONS: &str = "<Factions><Faction Name=\"Empire\"><Corruption_Tactical_Build_Pad_Price_Multipliers>1, 1.5\
    </Corruption_Tactical_Build_Pad_Price_Multipliers></Faction></Factions>";

#[test]
fn prices_follow_the_rules_and_corruption() {
    let files: BTreeMap<&str, &str> = [
        ("Data/XML/GameConstants.xml", "<GameConstants/>"),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("Data/XML/Units.xml", UNITS),
        ("Data/XML/Factions.xml", FACTIONS),
    ]
    .into_iter()
    .collect();
    let database = Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap();
    let campaign = RuleMode { campaign: true, ..RuleMode::default() };
    let corrupted = RuleMode { corrupted: true, ..campaign };
    let played_as_skirmish = RuleMode { skirmish: true, ..corrupted };
    // Each mode's list, then each type's price, its pad price for the Empire and for a faction not there.
    let expected = [
        (
            RuleMode::default(),
            "Tactical_Buildable_Objects_Multiplayer",
            [[300.0, 300.0, 300.0], [-120.5, -120.0, -120.0]],
        ),
        (campaign, "Tactical_Buildable_Objects_Campaign", [[450.6, 450.0, 450.0], [-120.5, -120.0, -120.0]]),
        (corrupted, "Tactical_Buildable_Objects_Campaign", [[450.6, 675.0, 450.0], [-120.5, -180.0, -120.0]]),
        (
            played_as_skirmish,
            "Tactical_Buildable_Objects_Multiplayer",
            [[300.0, 300.0, 300.0], [-120.5, -120.0, -120.0]],
        ),
    ];
    for (mode, tag, prices) in expected {
        assert_eq!(build_list_tag(mode), tag);
        for (name, [price, empire, rebel]) in ["Pad_Turret", "Pad_Shield"].into_iter().zip(prices) {
            let object = database.object_type(name).unwrap();
            assert_eq!(tactical_cost(mode, &object), price);
            assert_eq!(pad_cost(mode, &database, &object, "Empire"), empire);
            assert_eq!(pad_cost(mode, &database, &object, "Rebel"), rebel);
        }
    }
}
