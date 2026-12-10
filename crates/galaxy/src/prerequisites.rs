//! What a faction may build where (`galacticproduction.js`'s `prerequisite`, `aiTypeBlocked`, `availableUnits` and
//! `productionBlock`, with `invasion.js`'s `planetAllowsCompany`): each refusal by the text the reference gives it.

use xml::{Database, Object};

use crate::forces::{ForceKind, force_kind, is_human_faction};
use crate::production::{
    ProductionEffect, QueueKind, Snapshot, ground_level, has_behavior, kind_of, limit_count, number_or, object,
    population_cap, population_used, production_cost, production_kind, queues, strategic_item,
    strategic_production_kind, upper_name,
};
use crate::record::{Galaxy, Planet, Player, given};
use crate::stats::{planet_max_ground_slots, planet_max_starbase};
use crate::stealth::strategic_stealth;
use crate::tech::tech_advance;

pub const NO_PLANET: &str = "Requires an owned production planet";
pub const NOT_HERE: &str = "Cannot be produced here";
pub const NOT_PRODUCED: &str = "Cannot be produced";
pub const POP_CAP: &str = "TEXT_PRODUCTION_POP_CAP_REACHED";

/// Whether a planet lets a company of a type land: not among its Planet_Restricted_Unit_Types, nor of its
/// Planet_Restricted_Unit_Categories by its own CategoryMask (`planetAllowsCompany`).
#[must_use]
pub fn planet_allows_company(database: &Database, planet: &Planet, kind: usize) -> bool {
    let at = object(database, planet.kind);
    let upper = |names: Vec<&str>| names.into_iter().map(str::to_uppercase).collect::<Vec<_>>();
    let (names, categories) =
        (upper(at.list("Planet_Restricted_Unit_Types")), upper(at.list("Planet_Restricted_Unit_Categories")));
    if names.is_empty() && categories.is_empty() {
        return true;
    }
    let unit = object(database, kind);
    !names.contains(&unit.name().to_uppercase())
        && !upper(unit.list("CategoryMask")).iter().any(|category| categories.contains(category))
}

fn mobile(object: &Object<'_>) -> bool {
    matches!(force_kind(object), Some(ForceKind::Company | ForceKind::Starship | ForceKind::Squadron))
}

fn listed(list: &[String], name: &str) -> bool {
    list.iter().any(|listed| listed.to_uppercase() == name)
}

fn requirements(object: &Object<'_>, key: &str) -> Vec<String> {
    object.list(key).into_iter().map(str::to_uppercase).collect()
}

/// The special structures a type needs (`structureRequirements`): groups of names in capitals, a `|` joining a name to
/// the group before as another that will do.
#[must_use]
pub fn structure_requirements(object: &Object<'_>) -> Vec<Vec<String>> {
    let text = object.raw("Required_Special_Structures").unwrap_or_default().join(" ");
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut alternative = false;
    let mut word = String::new();
    let mut tokens = Vec::new();
    for character in text.chars() {
        if js::is_space(character) || matches!(character, ',' | '|') {
            if !word.is_empty() {
                tokens.push(core::mem::take(&mut word));
            }
            if character == '|' {
                tokens.push("|".to_owned());
            }
        } else {
            word.push(character);
        }
    }
    if !word.is_empty() {
        tokens.push(word);
    }
    for token in tokens {
        if token == "|" {
            alternative = true;
            continue;
        }
        match groups.last_mut() {
            Some(group) if alternative => group.push(token.to_uppercase()),
            _ => groups.push(vec![token.to_uppercase()]),
        }
        alternative = false;
    }
    groups
}

fn has_structures(database: &Database, planet: &Planet, owner: Option<&str>, object: &Object<'_>) -> bool {
    let groups = structure_requirements(object);
    let structures = planet.ground_structures.iter().chain(&planet.orbital_structures);
    let own: Vec<String> =
        structures.filter(|unit| unit.owner.as_deref() == owner).map(|unit| upper_name(database, unit.kind)).collect();
    groups.iter().all(|group| group.iter().any(|name| database.object_type(name).is_none() || own.contains(name)))
}

fn has_orbiting(galaxy: &Galaxy, database: &Database, planet: &Planet, object: &Object<'_>) -> bool {
    let index = i64::try_from(planet.index).expect("few planets");
    requirements(object, "Required_Orbiting_Units").iter().all(|name| {
        galaxy.fleets.iter().any(|fleet| {
            fleet.planet == index
                && fleet.leg.is_none()
                && fleet.units.iter().any(|unit| !unit.dead && upper_name(database, unit.kind) == *name)
        })
    })
}

fn player_of<'a>(galaxy: &'a Galaxy, owner: Option<&str>) -> Option<&'a Player> {
    galaxy.players.iter().find(|player| Some(player.faction.as_str()) == owner)
}

/// The level of station a planet may build next (`nextStarbaseLevel`): none while one is queued; 1 with no station
/// standing; else the next, up to the planet's most.
#[must_use]
pub fn next_starbase_level(database: &Database, planet: &Planet) -> f64 {
    let most = planet_max_starbase(database, planet, 5.0);
    let queued = queues(planet)
        .into_iter()
        .flatten()
        .any(|item| force_kind(&object(database, item.kind)) == Some(ForceKind::Station));
    if queued {
        return 0.0;
    }
    if planet.station.is_none() || planet.space_level.is_nan() || planet.space_level <= 0.0 {
        return if most > 0.0 { 1.0 } else { 0.0 };
    }
    if planet.space_level + 1.0 <= most { planet.space_level + 1.0 } else { 0.0 }
}

/// Whether another faction's fleet in orbit at a planet has a live unit and is not hidden (`enemyInOrbit`).
#[must_use]
pub fn enemy_in_orbit(galaxy: &Galaxy, database: &Database, planet: &Planet, owner: Option<&str>) -> bool {
    let index = i64::try_from(planet.index).expect("few planets");
    galaxy.fleets.iter().any(|fleet| {
        fleet.planet == index
            && fleet.leg.is_none()
            && fleet.owner.as_deref() != owner
            && fleet.units.iter().any(|unit| !unit.dead)
            && !fleet.units.iter().all(|unit| strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
    })
}

fn planet_limited(database: &Database, planet: &Planet, kind: usize) -> bool {
    let object = object(database, kind);
    let most = number_or(&object, "Build_Max_Instances_Per_Planet", -1.0);
    if most < 0.0
        || !(has_behavior(&object, "DUMMY_GROUND_STRUCTURE") || has_behavior(&object, "DUMMY_ORBITAL_STRUCTURE"))
    {
        return false;
    }
    let name = object.name().to_uppercase();
    let structures = planet.ground_structures.iter().chain(&planet.orbital_structures).map(|unit| unit.kind);
    let jobs = queues(planet).into_iter().flatten().map(|item| item.kind);
    #[expect(clippy::cast_precision_loss, reason = "a planet holds few")]
    let count = structures.chain(jobs).filter(|&kind| upper_name(database, kind) == name).count() as f64;
    count >= most
}

/// The checks a faction's player and a type share in `prerequisite` and `aiTypeBlocked`, up to its locks.
fn type_refused(galaxy: &Galaxy, object: &Object<'_>, owner: Option<&str>, player: &Player) -> Option<&'static str> {
    // An owner not named reads as JavaScript writes null.
    let owner_key = owner.map_or_else(|| "NULL".to_owned(), str::to_uppercase);
    let affiliated = object.list("Affiliation").iter().any(|name| name.to_uppercase() == owner_key);
    if !affiliated {
        return Some("Requires the matching faction");
    }
    if number_or(object, "Build_Cost_Credits", 0.0) <= 0.0 || number_or(object, "Build_Time_Seconds", -1.0) < 0.0 {
        return Some(NOT_PRODUCED);
    }
    let level = number_or(object, "Tech_Level", 0.0);
    if level > player.tech {
        return Some("Requires a higher tech level");
    }
    let advance = tech_advance(object);
    if advance > 0.0 && !(player.tech == level && player.max_tech >= advance) {
        return Some(NOT_PRODUCED);
    }
    let name = object.name().to_uppercase();
    if listed(&player.disabled_types, &name) && !is_human_faction(galaxy, owner.unwrap_or("")) {
        return Some(NOT_PRODUCED);
    }
    let locked = object.bool("Build_Initially_Locked") == Some(true) && !listed(&player.unlocked_types, &name);
    if listed(&player.locked_types, &name) || locked {
        return Some("Requires an unlock");
    }
    None
}

/// Why a faction may not build a type at a planet, or none (`prerequisite`), strategically where asked or where the
/// type is a strategic item.
#[must_use]
pub fn prerequisite(
    galaxy: &Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, Option<&str>, usize),
    strategic: bool,
    snapshot: Option<&Snapshot>,
) -> Option<&'static str> {
    let object = object(database, kind);
    let strategic = strategic || strategic_item(&object);
    let player = player_of(galaxy, owner);
    let queue = if strategic { strategic_production_kind(&object) } else { production_kind(&object) };
    let force = force_kind(&object);
    let structure =
        matches!(force, Some(ForceKind::Station | ForceKind::GroundStructure | ForceKind::OrbitalStructure));
    let at = galaxy.planets.get(planet);
    let (Some(at), Some(player), Some(queue)) = (at.filter(|at| at.owner.as_deref() == owner), player, queue) else {
        return Some(NO_PLANET);
    };
    if !(mobile(&object) || tech_advance(&object) > 0.0 || (strategic && structure)) {
        return Some(NO_PLANET);
    }
    if at.destroyed && queue == QueueKind::Ground {
        return Some(NOT_HERE);
    }
    if object.bool("Cinematic_Object_Only") == Some(true) || !planet_allows_company(database, at, kind) {
        return Some(NOT_HERE);
    }
    if let Some(why) = type_refused(galaxy, &object, owner, player) {
        return Some(why);
    }
    if ground_level(at, owner) < number_or(&object, "Required_Ground_Base_Level", 0.0) {
        return Some("Requires a ground base");
    }
    let holder = given(at.station_owner.as_deref()).or(at.owner.as_deref());
    let station_level = if at.station.is_some() && holder == owner { at.space_level } else { 0.0 };
    let least = js::max(
        if force == Some(ForceKind::OrbitalStructure) { 1.0 } else { 0.0 },
        number_or(&object, "Required_Star_Base_Level", 0.0),
    );
    if station_level < least {
        return Some("Requires a starbase");
    }
    let allowed = requirements(&object, "Required_Planets");
    if !allowed.is_empty() && !allowed.contains(&upper_name(database, at.kind)) {
        return Some("Requires another production planet");
    }
    if !has_structures(database, at, owner, &object) {
        return Some("Requires a special structure");
    }
    if !has_orbiting(galaxy, database, at, &object) {
        return Some("Requires an orbiting unit");
    }
    if let Some(why) = slots_refused(database, at, force) {
        return Some(why);
    }
    if strategic && force == Some(ForceKind::Station) {
        if number_or(&object, "Base_Level", 0.0) != next_starbase_level(database, at) {
            return Some("Invalid starbase level");
        }
        if enemy_in_orbit(galaxy, database, at, owner) {
            return Some(NOT_HERE);
        }
    }
    if object.bool("Build_Requires_Initial_Placement") == Some(true)
        && !at.special_production.contains(&object.name().to_uppercase())
    {
        return Some(NOT_HERE);
    }
    if planet_limited(database, at, kind) {
        return Some(NOT_HERE);
    }
    limits_refused(galaxy, database, (owner, kind), player, snapshot)
}

fn slots_refused(database: &Database, at: &Planet, force: Option<ForceKind>) -> Option<&'static str> {
    if !matches!(force, Some(ForceKind::GroundStructure | ForceKind::OrbitalStructure)) {
        return None;
    }
    let pending =
        queues(at).into_iter().flatten().filter(|item| force_kind(&object(database, item.kind)) == force).count();
    #[expect(clippy::cast_precision_loss, reason = "a planet holds few")]
    let (ground, orbital) =
        ((at.ground_structures.len() + pending) as f64, (at.orbital_structures.len() + pending) as f64);
    if force == Some(ForceKind::GroundStructure) && ground >= planet_max_ground_slots(database, at, 3.0) {
        return Some("No ground structure slots");
    }
    if force == Some(ForceKind::OrbitalStructure)
        && orbital >= number_or(&object(database, at.kind), "Special_Structures_Space", 5.0)
    {
        return Some("No orbital structure slots");
    }
    None
}

fn limits_refused(
    galaxy: &Galaxy,
    database: &Database,
    (owner, kind): (Option<&str>, usize),
    player: &Player,
    snapshot: Option<&Snapshot>,
) -> Option<&'static str> {
    let object = object(database, kind);
    let current = number_or(&object, "Build_Limit_Current_Per_Player", -1.0);
    let lifetime = number_or(&object, "Build_Limit_Lifetime_Per_Player", -1.0);
    let built =
        player.built_counts.get(object.name()).copied().filter(|count| !count.is_nan() && *count != 0.0).unwrap_or(0.0);
    if lifetime >= 0.0 && built >= lifetime {
        return Some(POP_CAP);
    }
    if current >= 0.0 && limit_count(galaxy, database, owner, kind, snapshot) >= current {
        return Some(POP_CAP);
    }
    None
}

fn population_room(galaxy: &Galaxy, database: &Database, owner: &str, room: Option<f64>) -> f64 {
    js::max(
        0.0,
        room.unwrap_or_else(|| population_cap(galaxy, database, owner) - population_used(galaxy, database, owner)),
    )
}

/// Whether the AI may not build a type anywhere (`aiTypeBlocked`): as `prerequisite` judges a faction and a type, its
/// limits, and its population where the AI keeps to the cap (AI_Uses_Galactic_Pop_Cap).
#[must_use]
pub fn ai_type_blocked(
    galaxy: &Galaxy,
    database: &Database,
    owner: &str,
    kind: usize,
    room: Option<f64>,
    snapshot: Option<&Snapshot>,
) -> bool {
    let object = object(database, kind);
    let Some(player) = player_of(galaxy, Some(owner)) else { return true };
    let structure = matches!(
        force_kind(&object),
        Some(ForceKind::Station | ForceKind::GroundStructure | ForceKind::OrbitalStructure)
    );
    if !(mobile(&object) || tech_advance(&object) > 0.0 || structure) || strategic_production_kind(&object).is_none() {
        return true;
    }
    if object.bool("Cinematic_Object_Only") == Some(true)
        || type_refused(galaxy, &object, Some(owner), player).is_some()
    {
        return true;
    }
    if limits_refused(galaxy, database, (Some(owner), kind), player, snapshot).is_some() {
        return true;
    }
    database.constants().bool("AI_Uses_Galactic_Pop_Cap") == Some(true)
        && number_or(&object, "Population_Value", 0.0) > population_room(galaxy, database, owner, room)
}

/// Why the AI may not build a type at a planet (`aiProductionBlock`): as strategically, or its population.
#[must_use]
pub fn ai_production_block(
    galaxy: &Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, &str, usize),
    room: Option<f64>,
    snapshot: Option<&Snapshot>,
) -> Option<&'static str> {
    if let Some(why) = prerequisite(galaxy, database, (planet, Some(owner), kind), true, snapshot) {
        return Some(why);
    }
    let over =
        number_or(&object(database, kind), "Population_Value", 0.0) > population_room(galaxy, database, owner, room);
    (database.constants().bool("AI_Uses_Galactic_Pop_Cap") == Some(true) && over).then_some(POP_CAP)
}

/// The types a faction may build at a planet in a queue (`availableUnits`): of its faction, with a cost, on a build
/// tab, no ground base, produced in that queue, and allowed there, in the database's order.
#[must_use]
pub fn available_units(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: &str,
    queue: QueueKind,
) -> Vec<usize> {
    const BUILD_TABS: [&str; 6] = [
        "Build_Tab_Land_Units",
        "Build_Tab_Space_Units",
        "Build_Tab_Heroes",
        "Build_Tab_Special_Structures",
        "Build_Tab_Outpost",
        "Build_Tab_Space_Station",
    ];
    let cost = |object: &Object<'_>| number_or(object, "Build_Cost_Credits", 0.0) > 0.0;
    let ground = |object: &Object<'_>| {
        cost(object)
            && (number_or(object, "Required_Ground_Base_Level", 0.0) != 0.0
                || has_behavior(object, "DUMMY_GROUND_STRUCTURE"))
    };
    let space = |object: &Object<'_>| {
        let station = has_behavior(object, "DUMMY_STAR_BASE") && number_or(object, "Base_Level", 0.0) == 1.0;
        cost(object) && (number_or(object, "Required_Star_Base_Level", 0.0) != 0.0 || station)
    };
    let candidate = |object: &Object<'_>| {
        cost(object)
            && object.list("Affiliation").iter().any(|name| name.to_uppercase() == owner.to_uppercase())
            && BUILD_TABS.iter().any(|tab| object.bool(tab) == Some(true))
            && !has_behavior(object, "DUMMY_GROUND_BASE")
            && (ground(object) || space(object))
            && (if ground(object) { QueueKind::Ground } else { QueueKind::Space }) == queue
    };
    let candidates = database.types.iter().filter(candidate).map(|object| object.place());
    candidates
        .filter(|&kind| prerequisite(galaxy, database, (planet, Some(owner), kind), false, None).is_none())
        .collect()
}

/// Why a faction may not queue a type at a planet, or none (`productionBlock`): as `prerequisite`, its population,
/// its credits where it pays up front, and a human's full queue (Max_Build_Queue, 5 where none).
#[must_use]
pub fn production_block(
    galaxy: &Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, &str, usize),
    context: &[ProductionEffect],
) -> Option<&'static str> {
    if let Some(why) = prerequisite(galaxy, database, (planet, Some(owner), kind), false, None) {
        return Some(why);
    }
    let object = object(database, kind);
    if number_or(&object, "Population_Value", 0.0) > population_room(galaxy, database, owner, None) {
        return Some(POP_CAP);
    }
    let credits = player_of(galaxy, Some(owner)).map_or(0.0, |player| player.credits.trunc());
    if !pay_as_you_go(galaxy, database, owner)
        && credits < production_cost(galaxy, database, planet, Some(owner), kind, context)
    {
        return Some("TEXT_PRODUCTION_INSUFFICIENT_FUNDS");
    }
    let at = &galaxy.planets[planet];
    let queue = match kind_of(&object) {
        Some(QueueKind::Space) => &at.production.space,
        _ => &at.production.ground,
    };
    #[expect(clippy::cast_precision_loss, reason = "a queue is short")]
    let full = queue.len() as f64 >= number_or(&database.constants(), "Max_Build_Queue", 5.0);
    (is_human_faction(galaxy, owner) && full).then_some("TEXT_PRODUCTION_QUEUE_FULL")
}

/// Whether a faction pays for what it builds as it goes: a human's, unless Pay_As_You_Go says not (`payAsYouGo`).
#[must_use]
pub fn pay_as_you_go(galaxy: &Galaxy, database: &Database, owner: &str) -> bool {
    is_human_faction(galaxy, owner) && database.constants().bool("Pay_As_You_Go") != Some(false)
}

/// Whether a faction may build a type there strategically (`strategicPrerequisite`).
#[must_use]
pub fn strategic_prerequisite(
    galaxy: &Galaxy,
    database: &Database,
    (planet, owner, kind): (usize, &str, usize),
) -> Option<&'static str> {
    prerequisite(galaxy, database, (planet, Some(owner), kind), true, None)
}

/// Whether a planet lacks the structures or orbiting units a faction's item needs.
pub(crate) fn prerequisite_structures_missing(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
    kind: usize,
) -> bool {
    let (at, object) = (&galaxy.planets[planet], object(database, kind));
    !has_structures(database, at, owner, &object) || !has_orbiting(galaxy, database, at, &object)
}
