//! What `sim.js` reads of a type to make a space unit of it: its population, size class, hull health, whether it is a
//! build pad, what it builds, and whether it is a squadron or company rather than a unit.

use game::RuleMode;
use tactical::build_list_tag;
use xml::{Database, Object};

/// The size classes in the order a type's categories are looked through (`SIZE_CLASSES`).
pub const SIZE_CLASSES: [&str; 8] =
    ["FIGHTER", "BOMBER", "TRANSPORT", "CORVETTE", "FRIGATE", "CAPITAL", "SUPER", "STRUCTURE"];

/// A tag's last value, or a default where the tag has none (`str` with a default): a value given empty stays empty.
pub fn text_or<'a>(object: &Object<'a>, key: &str, default: &'a str) -> &'a str {
    object.raw(key).and_then(<[String]>::last).map_or(default, String::as_str)
}

/// A tag's number, or a default where it is none or not finite (`num` with a default).
pub fn number_or(object: &Object<'_>, key: &str, default: f64) -> f64 {
    object.num(key).unwrap_or(default)
}

/// How far shots stray by target category (`Fire_Inaccuracy_Distance`, `Targeting_Fire_Inaccuracy`): each row's
/// category in capitals and the number its distance starts with, NaN where it has none; a category given again keeps
/// its first place and takes the last distance, as a JavaScript `Map` does.
#[must_use]
pub fn inaccuracy(object: &Object<'_>, key: &str) -> Vec<(String, f64)> {
    let mut found: Vec<(String, f64)> = Vec::new();
    for row in object.tuples(key) {
        let category = row[0].to_uppercase();
        let distance = row.get(1).map_or(f64::NAN, |part| js::parse_float(part));
        match found.iter_mut().find(|(named, _)| *named == category) {
            Some(known) => known.1 = distance,
            None => found.push((category, distance)),
        }
    }
    found
}

/// The room a unit takes in its player's population (`spacePop`): its space override where it has one, else its
/// population value.
#[must_use]
pub fn space_pop(object: &Object<'_>) -> f64 {
    if object.has("Space_Override_Population_Value") {
        number_or(object, "Space_Override_Population_Value", 0.0)
    } else {
        number_or(object, "Population_Value", 0.0)
    }
}

/// What a hull's or hardpoint's health is multiplied by in space (`spaceHealthMultiplier`).
#[must_use]
pub fn space_health_multiplier(database: &Database) -> f64 {
    number_or(&database.constants(), "Object_Max_Health_Multiplier_Space", 1.0)
}

/// A hull's health in space (`spaceHullHealth`).
#[must_use]
pub fn space_hull_health(database: &Database, object: &Object<'_>) -> f64 {
    number_or(object, "Tactical_Health", 100.0) * space_health_multiplier(database)
}

/// A type's size class (`sizeClass`): the first class among its categories, else its Ship_Class where that names
/// one, else a frigate.
#[must_use]
pub fn size_class(database: &Database, object: &Object<'_>) -> &'static str {
    let categories = database.categories(object);
    if let Some(class) = SIZE_CLASSES.iter().find(|class| categories.iter().any(|category| category == *class)) {
        return class;
    }
    let ship_class = object.str("Ship_Class").to_uppercase();
    SIZE_CLASSES.iter().find(|class| **class == ship_class).copied().unwrap_or("FRIGATE")
}

/// Whether a type is a squadron (`isSquadronType`).
#[must_use]
pub fn is_squadron_type(object: &Object<'_>) -> bool {
    object.has("Squadron_Units")
}

/// Whether a type is a company of units (`isCompanyType`).
#[must_use]
pub fn is_company_type(object: &Object<'_>) -> bool {
    object.has("Company_Units")
}

/// The space units a company makes (`companySpaceUnits`): for each of its units the database has, the unit its
/// Unique_Space_Unit names, then itself; or, where that makes none, its transports; each once, of those with a space
/// model or squadron's units.
#[must_use]
pub fn company_space_units<'a>(database: &'a Database, company: &Object<'_>) -> Vec<Object<'a>> {
    fn add<'a>(database: &'a Database, made: &mut Vec<Object<'a>>, name: &str) {
        let Some(kind) = (!name.is_empty()).then(|| database.object_type(name)).flatten() else { return };
        if (kind.has("Space_Model_Name") || kind.has("Squadron_Units")) && !made.contains(&kind) {
            made.push(kind);
        }
    }
    let mut made = Vec::new();
    for name in company.list("Company_Units") {
        if let Some(hero) = database.object_type(name) {
            add(database, &mut made, hero.str("Unique_Space_Unit"));
            add(database, &mut made, name);
        }
    }
    if made.is_empty() {
        for name in company.list("Company_Transport_Unit") {
            add(database, &mut made, name);
        }
    }
    made
}

/// Whether a type is a build pad (`isBuildPadType`): one named as a pad, or one that builds and has no health of its
/// own, or whose build lists name a type built in place.
#[must_use]
pub fn is_build_pad_type(database: &Database, object: &Object<'_>, behaviors: &[String]) -> bool {
    if object.name().to_uppercase().ends_with("_PAD") {
        return true;
    }
    if !behaviors.iter().any(|behavior| behavior == "TACTICAL_BUILD_OBJECTS") {
        return false;
    }
    if !object.has("Tactical_Health") {
        return true;
    }
    // The reference splits each word again at white space and commas, which a word never holds.
    let tags = ["Tactical_Buildable_Objects_Campaign", "Tactical_Buildable_Objects_Multiplayer"];
    tags.iter().flat_map(|tag| object.list(tag)).any(|name| {
        database.faction(name).is_none()
            && database.object_type(name).is_some_and(|built| built.has("Tactical_Buildable_Constructed"))
    })
}

/// What a type builds for a faction (`buildListFor`): the types its build list names after that faction's name,
/// each faction named starting its own part of the list.
#[must_use]
pub fn build_list_for<'a>(
    database: &'a Database,
    object: &Object<'a>,
    faction: &str,
    mode: RuleMode,
) -> Vec<Object<'a>> {
    let faction = faction.to_uppercase();
    let mut current: Option<String> = None;
    let mut built = Vec::new();
    for word in object.list(build_list_tag(mode)) {
        if database.faction(word).is_some() {
            current = Some(word.to_uppercase());
        } else if current.as_deref() == Some(faction.as_str())
            && let Some(found) = database.object_type(word)
        {
            built.push(found);
        }
    }
    built
}

/// The squadron a type makes as its team's leader, where it is one (`createdTeam`).
#[must_use]
pub fn created_team<'a>(database: &'a Database, object: &Object<'a>) -> Option<Object<'a>> {
    if is_squadron_type(object) || object.bool("Create_Team") != Some(true) {
        return None;
    }
    let team = database.object_type(js::trim(object.str("Create_Team_Type")))?;
    (is_squadron_type(&team) && team_leader_type(database, &team).as_ref() == Some(object)).then_some(team)
}

/// The type that leads a squadron's team (`teamLeaderType`): the first of its units that creates a team of it.
#[must_use]
pub fn team_leader_type<'a>(database: &'a Database, squadron: &Object<'a>) -> Option<Object<'a>> {
    let name = squadron.name().to_uppercase();
    squadron.list("Squadron_Units").into_iter().filter_map(|unit| database.object_type(unit)).find(|unit| {
        unit.bool("Create_Team") == Some(true) && js::trim(unit.str("Create_Team_Type")).to_uppercase() == name
    })
}

/// Whether a type is a field ships fly through: an asteroid field, a nebula or an ion storm (`isFieldType`).
#[must_use]
pub fn is_field_type(kind: &Object<'_>) -> bool {
    ["Is_Asteroid_Field", "Is_Nebula", "Is_Ion_Storm"].iter().any(|key| kind.bool(key).unwrap_or(false))
}

/// How many times its size a type is made (`craftScaleFor`): the world's craft scale for a fighter or bomber that
/// flies as a fighter, where that scale is above 0 and not 1; else 1.
#[must_use]
pub fn craft_scale_for(database: &Database, kind: &Object<'_>, behaviors: &[String], craft_scale: f64) -> f64 {
    let fighter = behaviors.iter().any(|behavior| behavior == "FIGHTER_LOCOMOTOR");
    #[expect(clippy::float_cmp, reason = "the reference asks for exactly 1")]
    let plain = craft_scale == 1.0;
    if craft_scale.is_nan() || craft_scale <= 0.0 || plain || !fighter {
        return 1.0;
    }
    if matches!(size_class(database, kind), "FIGHTER" | "BOMBER") { craft_scale } else { 1.0 }
}
