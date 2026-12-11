//! What a type gives a land unit (`land.js`'s helpers on types): its health, cost, population, build time and build
//! list; whether it is a hero company or an upgrade; the kinds of ground a wall closes; and what an income ability
//! shares with allies.

use game::RuleMode;
use tactical::{pad_cost, tactical_cost};
use xml::{Database, Node, Object, terrain};

/// A type's health in a land battle, the database's land multiplier on it (`landHealth`); `none` where it gives none.
#[must_use]
pub fn land_health(database: &Database, object: &Object<'_>, none: f64) -> f64 {
    object.num("Tactical_Health").unwrap_or(none)
        * database.constants().num("Object_Max_Health_Multiplier_Land").unwrap_or(1.0)
}

/// What a structure builds for a faction (`buildsFor`): the types its build list names after the faction's own name,
/// up to the next faction named; the campaign's list in a campaign's battle not played as a skirmish.
#[must_use]
pub fn builds_for<'database>(
    database: &'database Database,
    mode: RuleMode,
    object: &Object<'_>,
    faction: Option<&str>,
    campaign: bool,
) -> Vec<Object<'database>> {
    let tag = if campaign && !mode.skirmish {
        "Tactical_Buildable_Objects_Campaign"
    } else {
        "Tactical_Buildable_Objects_Multiplayer"
    };
    let mut built = Vec::new();
    let mut on = false;
    for word in object.list(tag) {
        if database.faction(word).is_some() {
            on = faction.is_some_and(|faction| !faction.is_empty() && word.to_uppercase() == faction.to_uppercase());
            continue;
        }
        if on && let Some(found) = database.object_type(word) {
            built.push(found);
        }
    }
    built
}

/// Whether a type is a hero company (`isHeroCompany`): its tag or one of its units' says hero, or a unit is a land
/// hero.
#[must_use]
pub fn is_hero_company(database: &Database, object: &Object<'_>) -> bool {
    let hero = |tag: &str| xml_has(tag, "hero");
    hero(object.tag())
        || object
            .list("Company_Units")
            .iter()
            .filter_map(|name| database.object_type(name))
            .any(|unit| hero(unit.tag()) || database.categories(&unit).iter().any(|category| category == "LANDHERO"))
}

/// Whether a type is an upgrade, by its tag (`isUpgrade`).
#[must_use]
pub fn is_upgrade(object: &Object<'_>) -> bool {
    xml_has(object.tag(), "upgrade")
}

/// Whether a text holds a word, whatever the case of its ASCII letters.
fn xml_has(text: &str, word: &str) -> bool {
    text.as_bytes().windows(word.len()).any(|window| window.eq_ignore_ascii_case(word.as_bytes()))
}

/// What a type costs to build (`costOf`): on a pad of a faction, the pad's price; else the battle's.
#[must_use]
pub fn cost_of(database: &Database, mode: RuleMode, object: &Object<'_>, faction: Option<&str>) -> f64 {
    match faction.filter(|faction| !faction.is_empty()) {
        Some(faction) => pad_cost(mode, database, object, faction),
        None => tactical_cost(mode, object),
    }
}

/// A type's population in a land battle (`landPop`): its land override where it has one, else its own.
#[must_use]
pub fn land_pop(object: &Object<'_>) -> f64 {
    if object.has("Land_Override_Population_Value") {
        object.num("Land_Override_Population_Value").unwrap_or(0.0)
    } else {
        object.num("Population_Value").unwrap_or(0.0)
    }
}

/// The share of a company's population a member carries (`memberPopShare`): an equal share, all of it for a member
/// of the company's own type, and the whole where the company lists no units.
#[must_use]
pub fn member_pop_share(company: &Object<'_>, member: &Object<'_>) -> f64 {
    let pop = land_pop(company);
    if pop == 0.0 || pop.is_nan() || member.place() == company.place() {
        return pop;
    }
    let size = company.list("Company_Units").len();
    if size == 0 { pop } else { pop / size as f64 }
}

/// A type's build time in seconds (`timeOf`).
#[must_use]
pub fn time_of(object: &Object<'_>) -> f64 {
    object.num("Tactical_Build_Time_Seconds").unwrap_or(10.0)
}

/// The kinds of ground a text names, split at spaces, bars and commas (`passBits`).
#[must_use]
pub fn pass_bits(text: &str) -> u32 {
    text.split(|character: char| js::is_space(character) || character == '|' || character == ',')
        .fold(0, |bits, word| bits | terrain::named(&word.to_uppercase()))
}

/// What an income ability shares with allies (`incomeSplit`); none where it does not say whether it splits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IncomeSplit {
    pub split: bool,
    pub full: bool,
    pub favors: bool,
    /// The owner's share, where the ability gives one.
    pub owner_share: Option<f64>,
}

#[must_use]
pub fn income_split(ability: &Node) -> Option<IncomeSplit> {
    let value = |tag: &str| js::trim(ability.val(tag).unwrap_or(""));
    let yes = |tag: &str| value(tag).eq_ignore_ascii_case("yes") || value(tag).eq_ignore_ascii_case("true");
    if value("Split_Income_With_Allies").is_empty() {
        return None;
    }
    let owner_share =
        (!value("Owner_Income_Percentage").is_empty()).then(|| ability.num("Owner_Income_Percentage").unwrap_or(0.0));
    Some(IncomeSplit {
        split: yes("Split_Income_With_Allies"),
        full: yes("Full_Amount_To_Everyone"),
        favors: yes("Split_Favors_Owner"),
        owner_share,
    })
}
