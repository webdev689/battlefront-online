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

/// The cases of the reference's `tools/test-combat-mods.mjs`, each of its `add`s a `set` by a source of its own.
#[test]
fn a_source_leaves_only_its_own_category_for_the_next_highest() {
    let mut mods = CombatMods::new();
    assert_eq!(mods.factor(Mod::Damage, None), 1.0);
    mods.set(Mod::Damage, 0.0, 'a', 0.25);
    mods.set(Mod::Damage, 0.0, 'b', 0.5);
    mods.set(Mod::Damage, 0.0, 'c', 0.1);
    assert_eq!(mods.sum(Mod::Damage, None), 0.5);
    mods.set(Mod::Damage, 3.0, 'd', 0.25);
    mods.set(Mod::Damage, -1.0, 'e', 0.25);
    assert_eq!(mods.sum(Mod::Damage, None), 1.0);
    assert!(mods.remove(Mod::Damage, 0.0, 'b'));
    assert_eq!(mods.sum(Mod::Damage, None), 0.75);
    assert!(!mods.remove(Mod::Damage, 3.0, 'b'));
    assert!(mods.drop('d'));
    assert!(!mods.drop('d'));
    assert_eq!(mods.sum(Mod::Damage, None), 0.5);
    for source in ['a', 'c', 'e'] {
        mods.drop(source);
    }
    assert_eq!((mods.len(), mods.factor(Mod::Damage, None)), (0, 1.0));
}

#[test]
fn limits_hold_on_categories_summed_and_the_highest_is_the_least_below_zero() {
    let mut mods = CombatMods::new();
    let kinds = [(Mod::Speed, -0.6), (Mod::Defense, 0.5), (Mod::Damage, -0.8), (Mod::Health, -0.8), (Mod::Sight, -0.8)];
    for (kind, value) in kinds {
        mods.set(kind, 0.0, 'a', value);
        mods.set(kind, 1.0, 'b', value);
    }
    let sums = [Mod::Speed, Mod::Defense, Mod::Damage, Mod::Health, Mod::Sight].map(|kind| mods.sum(kind, None));
    assert_eq!(sums, [-0.99, 0.75, -1.0, -0.99, -1.6]);
    mods.set(Mod::Damage, 0.0, 'x', -0.1);
    assert_eq!(mods.sum(Mod::Damage, None), -0.9);
    assert!(mods.set(Mod::Range, 0.0, 'a', 0.25));
    assert!(!mods.set(Mod::Range, 0.0, 'a', 0.25));
    assert!(mods.set(Mod::Range, 0.0, 'a', 0.5));
    assert_eq!(mods.sum(Mod::Range, None), 0.5);
}

#[test]
fn a_sides_modifiers_meet_a_units_category_by_category() {
    let (mut mine, mut sides) = (CombatMods::new(), [CombatMods::new(), CombatMods::new()]);
    mine.set(Mod::Defense, 0.0, "own", 0.25);
    sides[0].set(Mod::Defense, 0.0, "player", 0.5);
    assert_eq!(mine.sum(Mod::Defense, Some(&sides[0])), 0.5);
    sides[0].set(Mod::Defense, 1.0, "player", 0.1);
    assert_eq!(mine.sum(Mod::Defense, Some(&sides[0])), 0.6);
    sides[0].remove(Mod::Defense, 0.0, "player");
    assert_eq!(mine.sum(Mod::Defense, Some(&sides[0])), 0.35);
    assert_eq!(mine.sum(Mod::Defense, Some(&sides[1])), 0.25, "on the other side");
    for kind in [Mod::Speed, Mod::Build, Mod::FireRate] {
        sides[1].set(kind, 0.0, "player", 0.5);
    }
    let sums = [Mod::Speed, Mod::Build, Mod::FireRate].map(|kind| mine.sum(kind, Some(&sides[1])));
    assert_eq!(sums, [0.0, 0.0, 0.5]);
}

#[test]
fn a_bonus_skips_what_the_engine_refuses() {
    let node = xml::parse(
        "<Bonus><Stacking_Category>3</Stacking_Category><Health_Bonus_Percentage>0.25</Health_Bonus_Percentage>\
         <Damage_Bonus_Percentage>-1</Damage_Bonus_Percentage><Defense_Bonus_Percentage>1.5</Defense_Bonus_Percentage>\
         <Movement_Speed_Bonus_Percentage>0.15</Movement_Speed_Bonus_Percentage>\
         <Fire_Range_Bonus_Percentage>0.1</Fire_Range_Bonus_Percentage></Bonus><Bonus/>"
            .as_bytes(),
    );
    let bonus = combat_bonus(&node.children[0]);
    assert_eq!(bonus.key, 3.0);
    assert_eq!(bonus.mods, [(Mod::Health, 0.25), (Mod::Speed, 0.15), (Mod::Range, 0.1)]);
    assert_eq!(combat_bonus(&node.children[1]).key, 0.0);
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

#[test]
fn an_arrival_s_defense_takes_one_more_modifier_in_its_category_with_the_side_s_held_to_the_ceiling() {
    // Every value is the reference's `arrivalDefense` on the same modifiers.
    let (mut mine, mut side) = (CombatMods::new(), CombatMods::new());
    assert_eq!(mine.defense_with(0.0, -3.0, None), 4.0);
    mine.set(Mod::Defense, 0.0, 'a', -1.0);
    assert_eq!(mine.defense_with(0.0, -3.0, None), 2.0, "its category's highest");
    mine.set(Mod::Defense, 0.0, 'a', -5.0);
    assert_eq!(mine.defense_with(0.0, -3.0, None), 4.0);
    mine.set(Mod::Defense, 1.0, 'b', 0.5);
    assert_eq!(mine.defense_with(0.0, -3.0, None), 3.5);
    mine.set(Mod::Defense, 1.0, 'c', 0.75);
    assert_eq!(mine.defense_with(0.0, -3.0, None), 3.25);
    assert_eq!(mine.defense_with(2.0, -0.5, None), 5.75, "a category of its own");
    assert_eq!(mine.defense_with(0.0, -3.0, Some(&side)), 3.25, "an empty side");
    side.set(Mod::Defense, 2.0, 'p', 0.25);
    assert_eq!(mine.defense_with(0.0, -3.0, Some(&side)), 3.0);
    side.set(Mod::Defense, 0.0, 'p', -2.0);
    assert_eq!(mine.defense_with(0.0, -3.0, Some(&side)), 2.0);
    assert_eq!(mine.defense_with(0.0, 0.5, Some(&side)), 0.25, "held to 0.75");
    mine.set(Mod::Defense, 3.0, 'd', f64::NAN);
    assert_eq!(mine.defense_with(0.0, -3.0, Some(&side)), f64::INFINITY, "a NaN is never the highest");
    assert!(mine.defense_with(0.0, f64::NAN, Some(&side)).is_nan());
    let mut mods = CombatMods::new();
    mods.set(Mod::Defense, 0.0, 'a', 9_007_199_254_740_992.0);
    mods.set(Mod::Defense, 1.0, 'b', 1.0);
    mods.set(Mod::Defense, 2.0, 'c', -(9_007_199_254_740_992.0));
    assert_eq!(mods.defense_with(1.0, 0.5, None), 1.0, "added in the categories' order");
}
