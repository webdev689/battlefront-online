//! What a type gives the units around it (`combatmods.js`'s `combatBonus` and `bonusSourceDefs`): its abilities'
//! combat bonuses, and the sight its battlefield modifiers lend, in space, on land or both.

use js::is_space;
use xml::{Database, Node, Object};

use crate::Mod;

/// The space battle's bit of an ability's modes.
pub const SPACE: u32 = 1;
/// The land battle's.
pub const LAND: u32 = 2;

/// An ability's bonuses (`combatBonus`): its stacking category and each kind it raises, by how much.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatBonus {
    pub key: f64,
    pub mods: Vec<(Mod, f64)>,
}

const BONUS_FIELDS: [(&str, Mod); 9] = [
    ("Health_Bonus_Percentage", Mod::Health),
    ("Damage_Bonus_Percentage", Mod::Damage),
    ("Energy_Pool_Bonus_Percentage", Mod::Energy),
    ("Shield_Bonus_Percentage", Mod::Shield),
    ("Movement_Speed_Bonus_Percentage", Mod::Speed),
    ("Defense_Bonus_Percentage", Mod::Defense),
    ("Ability_Recharge_Bonus_Percentage", Mod::Recharge),
    ("Fire_Range_Bonus_Percentage", Mod::Range),
    ("Tactical_Build_Time_Bonus_Percentage", Mod::Build),
];

/// A stacking category's number: its whole part, 0 for none.
fn stacking_category(node: &Node) -> f64 {
    let key = node.num("Stacking_Category").unwrap_or(0.0).trunc();
    if key == 0.0 { 0.0 } else { key }
}

/// An ability's bonuses, each not 0: a defense above 1, or any other at -1 or below, is none.
#[must_use]
pub fn combat_bonus(node: &Node) -> CombatBonus {
    let mods = BONUS_FIELDS
        .iter()
        .filter_map(|&(field, kind)| {
            let value = node.num(field).unwrap_or(0.0);
            let none = if kind == Mod::Defense { value > 1.0 } else { value <= -1.0 };
            (!none && value != 0.0).then_some((kind, value))
        })
        .collect();
    CombatBonus { key: stacking_category(node), mods }
}

/// A source of bonuses a type holds: an ability of its, which units it fits, and what it gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct BonusSource<'a> {
    pub node: &'a Node,
    /// Its place among the type's combat bonus abilities, then its battlefield modifiers.
    pub index: usize,
    /// Its name, which story powers switch it by; a battlefield modifier has none.
    pub name: Option<&'a str>,
    /// Whether it starts switched on; one that starts off stays a source, as a story power can switch it on.
    pub initially: bool,
    pub key: f64,
    pub mods: Vec<(Mod, f64)>,
    types: Vec<String>,
    categories: Vec<String>,
    excluded_types: Vec<String>,
    excluded_categories: Vec<String>,
    /// The faction it gives to alone, in capitals, or none for allies.
    pub faction: String,
    /// Whether its holder takes it too.
    pub on_self: bool,
    unique: Vec<String>,
}

/// Words split at white space, commas and bars, in capitals.
fn words(text: &str) -> Vec<String> {
    let split = |character: char| is_space(character) || matches!(character, ',' | '|');
    text.split(split).filter(|word| !word.is_empty()).map(str::to_uppercase).collect()
}

fn value<'a>(node: &'a Node, tag: &str) -> &'a str {
    node.val(tag).unwrap_or("")
}

fn says(node: &Node, tag: &str, words: [&str; 2]) -> bool {
    let text = value(node, tag);
    words.iter().any(|word| text.eq_ignore_ascii_case(word))
}

/// The battles an ability works in, by its Activation_Style; an unknown style, none.
fn modes(node: &Node) -> u32 {
    match value(node, "Activation_Style").to_uppercase().as_str() {
        "" | "GLOBAL_AUTOMATIC" | "COMBAT_AUTOMATIC" | "GALACTIC_AUTOMATIC" => SPACE | LAND,
        "SPACE_AUTOMATIC" => SPACE,
        "GROUND_AUTOMATIC" => LAND,
        _ => 0,
    }
}

/// The sources of bonuses a type holds in a kind of battle (`bonusSourceDefs`), its combat bonus abilities first.
#[must_use]
pub fn bonus_sources<'a>(object: &Object<'a>, mode: u32) -> Vec<BonusSource<'a>> {
    let blocks = object.sub("Abilities");
    let abilities: Vec<&Node> = blocks.iter().flat_map(|block| block.all("Combat_Bonus_Ability")).collect();
    let on_self = object.bool("Apply_Special_Ability_To_Self_On_Creation").unwrap_or(false);
    let mut unique: Vec<String> = [object.str("Unique_Space_Unit"), object.str("Unique_Ground_Unit")]
        .iter()
        .map(|name| name.to_uppercase())
        .filter(|name| !name.is_empty())
        .collect();
    unique.dedup();
    let mut sources = Vec::new();
    for (index, &node) in abilities.iter().enumerate() {
        let bonus = combat_bonus(node);
        if bonus.mods.is_empty() || modes(node) & mode == 0 {
            continue;
        }
        sources.push(BonusSource {
            node,
            index,
            name: Some(node.attr("Name").map_or("", js::trim)),
            initially: !says(node, "Initially_Enabled", ["no", "false"]),
            key: bonus.key,
            mods: bonus.mods,
            types: words(value(node, "Applicable_Unit_Types")),
            categories: words(value(node, "Applicable_Unit_Categories")),
            excluded_types: words(value(node, "Excluded_Unit_Types")),
            excluded_categories: words(value(node, "Excluded_Unit_Categories")),
            faction: value(node, "Specific_Faction").to_uppercase(),
            on_self,
            unique: unique.clone(),
        });
    }
    let fields = blocks.iter().flat_map(|block| block.all("Battlefield_Modifier_Ability"));
    for (index, node) in fields.enumerate() {
        let sight = node.num("FOW_Reveal_Range_Multiplier").unwrap_or(1.0);
        let off = says(node, "Initially_Enabled", ["no", "false"]);
        if sight == 1.0 || sight <= 0.0 || off || says(node, "Reverse_Application_Logic", ["yes", "true"]) {
            continue;
        }
        if modes(node) & mode == 0 {
            continue;
        }
        sources.push(BonusSource {
            node,
            index: abilities.len() + index,
            name: None,
            initially: true,
            key: stacking_category(node),
            mods: vec![(Mod::Sight, sight - 1.0)],
            types: Vec::new(),
            categories: vec!["ALL".to_owned()],
            excluded_types: Vec::new(),
            excluded_categories: Vec::new(),
            faction: String::new(),
            on_self: true,
            unique: unique.clone(),
        });
    }
    sources
}

impl BonusSource<'_> {
    /// Whether it gives to a unit of a type (`bonusTypeFits`), or of a variant of the type named `alias`, in
    /// capitals: never a type without categories, nor one of its holder's unique units; any type it names; else
    /// one of a category it names, not excluded by type or category.
    #[must_use]
    pub fn fits_type(&self, database: &Database, object: &Object<'_>, alias: &str) -> bool {
        let categories = database.categories(object);
        if categories.is_empty() {
            return false;
        }
        let name = object.name().to_uppercase();
        if self.unique.contains(&name) {
            return false;
        }
        if self.types.iter().any(|kind| *kind == name || kind == alias) {
            return true;
        }
        if self.categories.is_empty() || self.excluded_types.contains(&name) {
            return false;
        }
        self.categories.iter().any(|category| categories.contains(category))
            && !self.excluded_categories.iter().any(|category| categories.contains(category))
    }

    /// Whether it gives to a unit of a faction (`bonusOwnerFits`): its own faction alone where it names one, else
    /// allies.
    #[must_use]
    pub fn fits_owner(&self, faction: &str, allied: bool) -> bool {
        if self.faction.is_empty() { allied } else { faction.to_uppercase() == self.faction }
    }
}
