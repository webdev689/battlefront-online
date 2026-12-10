//! Bounties for kills, on a database built here; the expected values are the reference's own `bounty.js` on the
//! same files.

use std::collections::BTreeMap;

use xml::{Database, Node};

use tactical::{BountyBook, bounty_value, round_away};

const CONSTANTS: &str = r#"<GameConstants>
<Default_Bounty_By_Category_SP>Fighter, 10</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_SP>Corvette, 25, 99</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_SP>capital, 200</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_SP>Fighter, 12</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_SP>Unknown, x</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_SP>Unknown, -Infinity</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_SP>Unknown, Infinity</Default_Bounty_By_Category_SP>
<Default_Bounty_By_Category_MP>Fighter, -3</Default_Bounty_By_Category_MP>
<Default_Bounty_By_Category_MP>Capital, 150.5</Default_Bounty_By_Category_MP>
</GameConstants>"#;

const CATEGORIES: &str = r#"<GameObjectCategoryType>
  <Fighter>1</Fighter><Bomber>3</Bomber><Corvette>4</Corvette><Capital>8</Capital>
</GameObjectCategoryType>"#;

const UNITS: &str = r#"<Units>
<SpaceUnit Name="Tie"><CategoryMask>Fighter</CategoryMask></SpaceUnit>
<SpaceUnit Name="Gunboat">
  <CategoryMask>Corvette | Fighter</CategoryMask><Override_Bounty_MP>-0</Override_Bounty_MP>
</SpaceUnit>
<SpaceUnit Name="Destroyer">
  <CategoryMask>Capital</CategoryMask><Override_Bounty_SP>-5</Override_Bounty_SP>
</SpaceUnit>
<SpaceUnit Name="Hero_Ship">
  <Variant_Of_Existing_Type>Destroyer</Variant_Of_Existing_Type><Override_Bounty_SP>40</Override_Bounty_SP>
</SpaceUnit>
<SpaceUnit Name="Probe"><CategoryMask>Unknown</CategoryMask></SpaceUnit>
<Upgrade Name="Contract">
  <Abilities SubObjectList="Yes">
    <Bounty_On_Faction_Ability Mark="own">
      <Bounty_Percentage_Amount>0.25</Bounty_Percentage_Amount><Stacking_Category>2.9</Stacking_Category>
      <Target_Faction_Names>Rebel,underworld Pirates</Target_Faction_Names>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="same">
      <Bounty_Percentage_Amount>0.1</Bounty_Percentage_Amount><Stacking_Category>2</Stacking_Category>
      <Target_Faction_Names>REBEL</Target_Faction_Names><Apply_To_All_Allies>YES</Apply_To_All_Allies>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="allies">
      <Bounty_Percentage_Amount>0.3</Bounty_Percentage_Amount><Stacking_Category>-0</Stacking_Category>
      <Target_Faction_Names>Rebel</Target_Faction_Names><Apply_To_All_Allies>1</Apply_To_All_Allies>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="negative">
      <Bounty_Percentage_Amount>-2</Bounty_Percentage_Amount><Target_Faction_Names>Rebel</Target_Faction_Names>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="none">
      <Stacking_Category>7</Stacking_Category><Target_Faction_Names>Rebel</Target_Faction_Names>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="one">
      <Bounty_Percentage_Amount>0.1</Bounty_Percentage_Amount><Stacking_Category>1</Stacking_Category>
      <Target_Faction_Names>Empire</Target_Faction_Names>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="two">
      <Bounty_Percentage_Amount>0.2</Bounty_Percentage_Amount><Stacking_Category>2</Stacking_Category>
      <Target_Faction_Names>Empire</Target_Faction_Names>
    </Bounty_On_Faction_Ability>
    <Bounty_On_Faction_Ability Mark="three">
      <Bounty_Percentage_Amount>0.3</Bounty_Percentage_Amount><Stacking_Category>3</Stacking_Category>
      <Target_Faction_Names>Empire</Target_Faction_Names>
    </Bounty_On_Faction_Ability>
  </Abilities>
</Upgrade>
</Units>"#;

fn database() -> Database {
    let files: BTreeMap<&str, &str> = [
        ("Data/XML/GameConstants.xml", CONSTANTS),
        ("Data/XML/GameObjectFiles.xml", "<Files><File>Units.xml</File></Files>"),
        ("Data/XML/Enum/GameObjectCategoryType.xml", CATEGORIES),
        ("Data/XML/Units.xml", UNITS),
    ]
    .into_iter()
    .collect();
    Database::load(&|path| files.get(path).map(|text| text.as_bytes().to_vec())).unwrap()
}

#[test]
fn a_kill_is_worth_its_override_or_its_categories_best() {
    let database = database();
    let worth =
        |name: &str, multiplayer: bool| bounty_value(&database, &database.object_type(name).unwrap(), multiplayer);
    // Tie's categories are Fighter and Bomber, which shares Fighter's bit; Fighter is given twice, the later counting.
    assert_eq!(worth("Tie", false), 12.0);
    assert_eq!(worth("Tie", true), 0.0);
    assert_eq!(worth("Gunboat", false), 25.0);
    assert_eq!(worth("Gunboat", true).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(worth("Destroyer", false), 200.0);
    assert_eq!(worth("Destroyer", true), 150.5);
    assert_eq!(worth("Hero_Ship", false), 40.0);
    assert_eq!(worth("Probe", false), 0.0);
}

#[test]
fn halves_round_away_from_zero() {
    let rounded = [2.5, -2.5, 0.499_999_999_999_999_94, -0.0, -0.4].map(round_away);
    assert_eq!(rounded.map(f64::to_bits), [3.0, -3.0, 1.0, 0.0, -0.0].map(f64::to_bits));
    assert!(round_away(f64::NAN).is_nan());
}

fn ability<'a>(database: &'a Database, mark: &str) -> &'a Node {
    let contract = database.object_type("Contract").unwrap();
    let mut nodes = contract.sub("Abilities").iter().flat_map(|block| &block.children);
    nodes.find(|node| node.attr("Mark") == Some(mark)).unwrap()
}

#[test]
fn shares_stack_by_category_and_a_source_given_again_replaces_its_own() {
    let database = database();
    let mut book = BountyBook::new();
    let allies = [0, 1];
    let shares = |book: &BountyBook<usize>, faction: &str| [0, 1, 2].map(|player| book.percent(&player, faction));
    book.add(0, ability(&database, "own"), "CONTRACT", &allies);
    assert_eq!(shares(&book, " rebel "), [0.25, 0.0, 0.0]);
    assert_eq!(shares(&book, "Underworld"), [0.25, 0.0, 0.0]);
    assert_eq!(shares(&book, "Empire"), [0.0, 0.0, 0.0]);
    // Categories 2.9 and 2 are one: the larger share counts. This ability applies to every ally.
    book.add(0, ability(&database, "same"), "OTHER", &allies);
    assert_eq!(shares(&book, "Rebel"), [0.25, 0.1, 0.0]);
    // Category -0 is 0, and this one applies to every ally too.
    book.add(0, ability(&database, "allies"), "CONTRACT", &allies);
    assert_eq!(shares(&book, "Rebel"), [0.55, 0.4, 0.0]);
    // Sources are told apart by case: this one is new beside CONTRACT's 0.3, which stays the larger.
    book.add(0, ability(&database, "negative"), "contract", &allies);
    assert_eq!(shares(&book, "Rebel"), [0.55, 0.4, 0.0]);
    // No category is 0 too: the same source there, for the owner alone, now gives nothing below 0.
    book.add(0, ability(&database, "negative"), "CONTRACT", &allies);
    assert_eq!(shares(&book, "Rebel"), [0.25, 0.4, 0.0]);
    // A share not given is none.
    book.add(0, ability(&database, "none"), "CONTRACT", &allies);
    assert_eq!(shares(&book, "Rebel"), [0.25, 0.4, 0.0]);
}

#[test]
fn a_kill_pays_the_killer_s_allies_their_share_at_least_one() {
    let database = database();
    let mut book = BountyBook::new();
    book.add(0, ability(&database, "own"), "CONTRACT", &[0, 1]);
    book.add(0, ability(&database, "allies"), "CONTRACT", &[0, 1]);
    let teams = [1, 1, 2];
    let allied = |one: &usize, other: &usize| teams[*one] == teams[*other];
    let players = [0, 1, 2];
    assert_eq!(book.payouts(&players, Some(&1), "REBEL", 200.0, allied), [(0, 110.0), (1, 60.0)]);
    assert_eq!(book.payouts(&players, Some(&0), "Rebel", 1.0, allied), [(0, 1.0), (1, 1.0)]);
    // 0.55 and 0.3 of 5 round up from 2.75 and 1.5.
    assert_eq!(book.payouts(&players, Some(&0), "Rebel", 5.0, allied), [(0, 3.0), (1, 2.0)]);
    assert!(book.payouts(&players, Some(&2), "Rebel", 200.0, allied).is_empty());
    assert!(book.payouts(&players, None, "Rebel", 200.0, allied).is_empty());
    assert!(book.payouts(&players, Some(&0), "Rebel", 0.0, allied).is_empty());
    assert!(book.payouts(&players, Some(&0), "Rebel", f64::NAN, allied).is_empty());
    book.enabled = false;
    assert!(book.payouts(&players, Some(&0), "Rebel", 200.0, allied).is_empty());
}

#[test]
fn an_ability_for_allies_is_theirs_alone() {
    let database = database();
    let mut book = BountyBook::new();
    book.add(0, ability(&database, "allies"), "CONTRACT", &[1]);
    assert_eq!([0, 1].map(|player| book.percent(&player, "Rebel")), [0.0, 0.3]);
}

#[test]
fn categories_sum_in_the_order_they_came() {
    let database = database();
    let mut book = BountyBook::new();
    for mark in ["one", "two", "three"] {
        book.add(0, ability(&database, mark), "CONTRACT", &[0]);
    }
    // 0.1 + 0.2 + 0.3, where 0.3 + 0.2 + 0.1 is 0.6.
    assert_eq!(book.percent(&0, "Empire"), 0.600_000_000_000_000_1);
    assert_eq!(book.payouts(&[0], Some(&0), "Empire", 10.0, |_, _| true), [(0, 6.0)]);
}
