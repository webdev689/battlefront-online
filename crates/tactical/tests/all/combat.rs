//! Combat modifiers and the sources that give them.

use crate::database;
use tactical::{CombatMods, LAND, Mod, SPACE, bonus_sources, combat_bonus};

#[test]
fn each_category_counts_its_highest() {
    let mut mods = CombatMods::new();
    assert!(mods.set(Mod::Damage, 1.0, 'a', 0.25));
    assert!(mods.set(Mod::Damage, 1.0, 'b', 0.5));
    assert!(mods.set(Mod::Damage, 2.0, 'c', 0.125));
    assert!(!mods.set(Mod::Damage, 1.0, 'b', 0.5), "the same value changes nothing");
    assert_eq!((mods.len(), mods.sum(Mod::Damage, None), mods.factor(Mod::Damage, None)), (3, 0.625, 1.625));
    assert_eq!(mods.sum(Mod::Health, None), 0.0);
    assert!(mods.remove(Mod::Damage, 1.0, 'b'));
    assert!(!mods.remove(Mod::Damage, 1.0, 'b'));
    assert_eq!(mods.sum(Mod::Damage, None), 0.375);
    assert!(mods.set(Mod::Shield, 1.0, 'c', 0.5));
    assert!(mods.drop('c'));
    assert!(!mods.drop('c'));
    assert_eq!((mods.len(), mods.sum(Mod::Damage, None), mods.sum(Mod::Shield, None)), (1, 0.25, 0.0));
    // Either zero is one category.
    assert!(mods.set(Mod::Energy, -0.0, 'a', 0.25));
    assert!(mods.set(Mod::Energy, 0.0, 'a', 0.5));
    assert_eq!((mods.len(), mods.sum(Mod::Energy, None)), (2, 0.5));
}

#[test]
fn categories_add_in_the_order_of_their_numbers() {
    // Only in that order does the 1 vanish into 2⁵³ before the two cancel.
    let mut mods = CombatMods::new();
    let big = 9_007_199_254_740_992.0;
    mods.set(Mod::Sight, 2.0, 0, big);
    mods.set(Mod::Sight, 3.0, 0, -big);
    mods.set(Mod::Sight, 1.0, 0, 1.0);
    assert_eq!(mods.sum(Mod::Sight, None), 0.0);
}

#[test]
fn sums_are_held_to_their_limits() {
    let mut mods = CombatMods::new();
    mods.set(Mod::Defense, 0.0, (), 0.9);
    mods.set(Mod::Damage, 0.0, (), -2.0);
    mods.set(Mod::Health, 0.0, (), -2.0);
    mods.set(Mod::Range, 0.0, (), -2.0);
    let sums = [Mod::Defense, Mod::Damage, Mod::Health, Mod::Range].map(|kind| mods.sum(kind, None));
    assert_eq!(sums, [0.75, -1.0, -0.99, -2.0]);
}

#[test]
fn a_side_adds_to_all_but_speed_recharge_and_building() {
    let (mut mine, mut side) = (CombatMods::new(), CombatMods::new());
    mine.set(Mod::Damage, 1.0, 0, 0.25);
    mine.set(Mod::Damage, 2.0, 0, 0.125);
    side.set(Mod::Damage, 1.0, 1, 0.5);
    side.set(Mod::Damage, 3.0, 1, 0.25);
    side.set(Mod::Speed, 1.0, 1, 0.5);
    assert_eq!(mine.sum(Mod::Damage, Some(&side)), 0.875);
    assert_eq!(mine.sum(Mod::Damage, None), 0.375);
    assert_eq!(mine.sum(Mod::Speed, Some(&side)), 0.0);
}

#[test]
fn a_bonus_is_each_kind_it_raises() {
    let node = xml::parse(
        "<Combat_Bonus_Ability><Stacking_Category>-2.7</Stacking_Category>\
         <Defense_Bonus_Percentage>1.5</Defense_Bonus_Percentage><Damage_Bonus_Percentage>-1</Damage_Bonus_Percentage>\
         <Health_Bonus_Percentage>0.25</Health_Bonus_Percentage><Shield_Bonus_Percentage>-0.5</Shield_Bonus_Percentage>\
         </Combat_Bonus_Ability>"
            .as_bytes(),
    );
    let bonus = combat_bonus(&node.children[0]);
    assert_eq!(bonus.key, -2.0);
    assert_eq!(bonus.mods, [(Mod::Health, 0.25), (Mod::Shield, -0.5)]);
}

const HOLDER: &str = "<SpaceUnit Name=\"Admiral\"><CategoryMask>Capital</CategoryMask>\
    <Unique_Space_Unit> Flagship </Unique_Space_Unit>\
    <Apply_Special_Ability_To_Self_On_Creation>Yes</Apply_Special_Ability_To_Self_On_Creation>\
    <Abilities SubObjectList=\"Yes\">\
      <Combat_Bonus_Ability Name=\" Fleet \"><Activation_Style>Space_Automatic</Activation_Style>\
        <Applicable_Unit_Categories>Fighter, Capital</Applicable_Unit_Categories>\
        <Applicable_Unit_Types>Shuttle</Applicable_Unit_Types><Excluded_Unit_Types>Bomber</Excluded_Unit_Types>\
        <Specific_Faction>Empire</Specific_Faction><Initially_Enabled>No</Initially_Enabled>\
        <Damage_Bonus_Percentage>0.25</Damage_Bonus_Percentage></Combat_Bonus_Ability>\
      <Combat_Bonus_Ability Name=\"Nothing\"><Damage_Bonus_Percentage>0</Damage_Bonus_Percentage></Combat_Bonus_Ability>\
      <Battlefield_Modifier_Ability><FOW_Reveal_Range_Multiplier>1.5</FOW_Reveal_Range_Multiplier>\
        <Stacking_Category>4</Stacking_Category></Battlefield_Modifier_Ability>\
    </Abilities></SpaceUnit>\
    <SpaceUnit Name=\"Fighter\"><CategoryMask>Fighter</CategoryMask></SpaceUnit>\
    <SpaceUnit Name=\"Bomber\"><CategoryMask>Fighter</CategoryMask></SpaceUnit>\
    <SpaceUnit Name=\"Shuttle\"><CategoryMask>Transport</CategoryMask></SpaceUnit>\
    <SpaceUnit Name=\"Flagship\"><CategoryMask>Capital</CategoryMask></SpaceUnit>\
    <SpaceUnit Name=\"Probe\"/>";

#[test]
fn a_type_holds_its_abilities_bonuses() {
    let database = database("", HOLDER);
    let holder = database.object_type("Admiral").unwrap();
    let space = bonus_sources(&holder, SPACE);
    let land = bonus_sources(&holder, LAND);
    fn shown<'a>(sources: &[tactical::BonusSource<'a>]) -> Vec<(usize, Option<&'a str>, bool, f64, bool)> {
        sources.iter().map(|source| (source.index, source.name, source.initially, source.key, source.on_self)).collect()
    }
    assert_eq!(shown(&space), [(0, Some("Fleet"), false, 0.0, true), (2, None, true, 4.0, true)]);
    assert_eq!(shown(&land), [(2, None, true, 4.0, true)]);
    assert_eq!(space[1].mods, [(Mod::Sight, 0.5)]);
    let fits = |name: &str, alias: &str| space[0].fits_type(&database, &database.object_type(name).unwrap(), alias);
    assert_eq!(
        [fits("Fighter", ""), fits("Bomber", ""), fits("Shuttle", ""), fits("Flagship", ""), fits("Probe", "")],
        [true, false, true, false, false]
    );
    assert!(fits("Bomber", "SHUTTLE"), "a variant of a type it names");
    assert_eq!([space[0].fits_owner("empire", false), space[0].fits_owner("Rebel", true)], [true, false]);
    assert_eq!([space[1].fits_owner("Rebel", true), space[1].fits_owner("Empire", false)], [true, false]);
}
