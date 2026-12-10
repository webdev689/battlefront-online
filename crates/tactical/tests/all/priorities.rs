//! Targeting priority sets read and ranked, as the reference reads and ranks them.

use std::collections::BTreeMap;

use xml::{Database, PrioritySets};

use tactical::{priority_of, priority_set};

const UNITS: &str = "<Units>\
    <SpaceUnit Name=\"X_Wing\"><CategoryMask>Fighter</CategoryMask><Property_Flags>SmallShip | Hero</Property_Flags>\
    <Targeting_Priority_Set>Antifighter</Targeting_Priority_Set></SpaceUnit>\
    <SpaceUnit Name=\"Y_Wing\"><CategoryMask>Bomber</CategoryMask></SpaceUnit>\
    <SpaceUnit Name=\"Probe\"><Property_Flags>SmallShip</Property_Flags></SpaceUnit>\
    <SpaceUnit Name=\"Shuttle\"><CategoryMask>Fighter</CategoryMask><Property_Flags>Cloaked</Property_Flags></SpaceUnit>\
    <SpaceUnit Name=\"Station\"/></Units>";
const SETS: &str = "<Sets><Priority_Set Name=\"Antifighter\">\
    <Attack_Priorities>Fighter, 2, Y_Wing, 0.5, Bomber 3, SmallShip, 1, Junk, x, Fighter, 4</Attack_Priorities>\
    <Unit_Exclusions>Station</Unit_Exclusions><Property_Exclusions>Cloaked</Property_Exclusions>\
    <Hard_Point_Priorities>HARD_POINT_ENGINE | Hard_Point_Shield_Gen, Bridge</Hard_Point_Priorities>\
    <Hard_Point_Exclusions>HARD_POINT_DOCK</Hard_Point_Exclusions></Priority_Set>\
    <Priority_Set Name=\"Bombers\"><Attack_Priorities>Bomber, 1</Attack_Priorities></Priority_Set>\
    <Priority_Set Name=\"BOMBERS\"><Attack_Priorities>Bomber, 9</Attack_Priorities><Priority_Set Name=\"Inner\"/>\
    </Priority_Set></Sets>";

#[test]
fn sets_are_read_and_rank_targets_by_type_category_and_property() {
    let files: BTreeMap<&str, &str> = [
        ("Data/XML/GameConstants.xml", "<GameConstants/>"),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        (
            "Data/XML/Enum/GameObjectCategoryType.xml",
            "<GameObjectCategoryType><Fighter>1</Fighter><Bomber>2</Bomber><Small>3</Small></GameObjectCategoryType>",
        ),
        ("Data/XML/Units.xml", UNITS),
        ("Data/XML/TargetingPrioritySetFiles.xml", "<Files><File> Sets.xml </File></Files>"),
        ("Data/XML/Sets.xml", SETS),
    ]
    .into_iter()
    .collect();
    let read = |path: &str| files.get(path).map(|text| text.as_bytes().to_vec());
    let database = Database::load(&read).unwrap();
    let sets = PrioritySets::load(&read);
    let object = |name: &str| database.object_type(name).unwrap();
    let set = priority_set(&sets, &object("X_Wing")).unwrap();
    assert_eq!(sets.named(" ANTIFIGHTER "), Some(set));
    let rank: Vec<_> = set.rank.iter().map(|(name, &rank)| (name.as_str(), rank)).collect();
    assert_eq!(rank, [("BOMBER", 3.0), ("FIGHTER", 4.0), ("SMALLSHIP", 1.0), ("Y_WING", 0.5)]);
    assert_eq!(set.hard_points, ["ENGINE", "SHIELD_GEN", "BRIDGE"]);
    assert_eq!(set.no_hard_points.iter().collect::<Vec<_>>(), ["DOCK"]);
    // A later set of a name takes its place; a set inside another is read too.
    assert_eq!(sets.named("bombers").unwrap().rank.get("BOMBER"), Some(&9.0));
    assert!(sets.named("inner").is_some() && sets.named("Y_Wing").is_none());
    // Its type, then its categories' lowest, then its properties'; -1 where excluded.
    let ranks =
        ["X_Wing", "Y_Wing", "Probe", "Shuttle", "Station"].map(|name| priority_of(&database, set, &object(name)));
    assert_eq!(ranks, [4.0, 0.5, 1.0, -1.0, -1.0]);
}
