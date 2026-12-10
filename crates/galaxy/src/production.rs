//! What production reads (`galacticproduction.js`): what a faction holds and has queued, its population, the kind of
//! queue a type goes to, abilities that cut prices and times, and what a type costs and takes to build.

use indexmap::IndexMap;
use xml::{Database, Node, Object};

use crate::forces::{ForceKind, force_kind};
use crate::planet_abilities::tech_factor;
use crate::record::{Galaxy, Planet, ProductionItem, given};
use crate::tech::tech_advance;

/// The two production queues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueKind {
    Space,
    Ground,
}

pub(crate) fn object(database: &Database, kind: usize) -> Object<'_> {
    database.types.at(kind).expect("a type of the database")
}

pub(crate) fn number_or(object: &Object<'_>, key: &str, default: f64) -> f64 {
    object.num(key).unwrap_or(default)
}

pub(crate) fn upper_name(database: &Database, kind: usize) -> String {
    object(database, kind).name().to_uppercase()
}

pub(crate) fn has_behavior(object: &Object<'_>, behaviour: &str) -> bool {
    object.list("Behavior").iter().any(|named| named.to_uppercase() == behaviour)
}

/// The queues of a planet, space's first, as the reference's object keeps them.
pub(crate) fn queues(planet: &Planet) -> [&Vec<ProductionItem>; 2] {
    [&planet.production.space, &planet.production.ground]
}

fn station_holder(planet: &Planet) -> Option<&str> {
    given(planet.station_owner.as_deref()).or(planet.owner.as_deref())
}

/// Every type a faction holds, named as written (`ownedTypes`): its planets, stations, structures, garrisons, then its
/// fleets' units, the companies transports carry in their place.
#[must_use]
pub fn owned_types(galaxy: &Galaxy, owner: Option<&str>) -> Vec<usize> {
    let mut out = Vec::new();
    for planet in &galaxy.planets {
        if planet.owner.as_deref() == owner {
            out.push(planet.kind);
        }
        if let Some(station) = planet.station
            && station_holder(planet) == owner
        {
            out.push(station);
        }
        let units = planet.ground_structures.iter().chain(&planet.orbital_structures).chain(&planet.garrison);
        out.extend(units.filter(|unit| unit.owner.as_deref() == owner).map(|unit| unit.kind));
    }
    for fleet in galaxy.fleets.iter().filter(|fleet| fleet.owner.as_deref() == owner) {
        out.extend(fleet.units.iter().map(|unit| unit.carries.unwrap_or(unit.kind)));
    }
    out
}

/// What a faction holds and has queued, by type name in capitals, taken once for many questions (`productionSnapshot`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub owned: IndexMap<String, f64>,
    pub queued: IndexMap<String, f64>,
}

fn queued_items<'a>(galaxy: &'a Galaxy, owner: Option<&'a str>) -> impl Iterator<Item = &'a ProductionItem> {
    let items = galaxy.planets.iter().flat_map(|planet| queues(planet).into_iter().flatten());
    items.filter(move |item| item.owner.as_deref() == owner)
}

/// `productionSnapshot`.
#[must_use]
pub fn production_snapshot(galaxy: &Galaxy, database: &Database, owner: Option<&str>) -> Snapshot {
    let mut snapshot = Snapshot::default();
    for kind in owned_types(galaxy, owner) {
        *snapshot.owned.entry(upper_name(database, kind)).or_default() += 1.0;
    }
    for item in queued_items(galaxy, owner) {
        *snapshot.queued.entry(upper_name(database, item.kind)).or_default() += 1.0;
    }
    snapshot
}

/// How many of a type a faction holds, the most of its members, transport and squadron's held added
/// (`currentCount`), from a snapshot where given.
#[must_use]
pub fn current_count(
    galaxy: &Galaxy,
    database: &Database,
    owner: Option<&str>,
    kind: usize,
    snapshot: Option<&Snapshot>,
) -> f64 {
    count_with(galaxy, database, owner, kind, snapshot, &mut Vec::new())
}

fn count_with(
    galaxy: &Galaxy,
    database: &Database,
    owner: Option<&str>,
    kind: usize,
    snapshot: Option<&Snapshot>,
    seen: &mut Vec<usize>,
) -> f64 {
    if seen.contains(&kind) {
        return 0.0;
    }
    seen.push(kind);
    let name = upper_name(database, kind);
    #[expect(clippy::cast_precision_loss, reason = "a galaxy holds far fewer than 2^52 units")]
    let own = match snapshot {
        Some(snapshot) => snapshot.owned.get(&name).copied().unwrap_or(0.0),
        None => {
            owned_types(galaxy, owner).into_iter().filter(|&owned| upper_name(database, owned) == name).count() as f64
        }
    };
    let object = object(database, kind);
    let transport = object.list("Company_Transport_Unit").into_iter().take(1);
    let related = object.list("Company_Units").into_iter().chain(transport).chain(object.list("Squadron_Units"));
    let mut most = 0.0;
    for related in related.filter_map(|name| database.object_type(name)) {
        most = js::max(most, count_with(galaxy, database, owner, related.place(), snapshot, seen));
    }
    seen.retain(|&visited| visited != kind);
    own + most
}

/// How many of a type a faction holds and has queued (`limitCount`).
#[must_use]
pub fn limit_count(
    galaxy: &Galaxy,
    database: &Database,
    owner: Option<&str>,
    kind: usize,
    snapshot: Option<&Snapshot>,
) -> f64 {
    let name = upper_name(database, kind);
    #[expect(clippy::cast_precision_loss, reason = "a galaxy's queues are far shorter than 2^52")]
    let queued = match snapshot {
        Some(snapshot) => snapshot.queued.get(&name).copied().unwrap_or(0.0),
        None => queued_items(galaxy, owner).filter(|item| upper_name(database, item.kind) == name).count() as f64,
    };
    current_count(galaxy, database, owner, kind, snapshot) + queued
}

fn same(a: &str, b: &str) -> bool {
    a.to_uppercase() == b.to_uppercase()
}

/// The population a faction may hold (`populationCap`): the campaign's where set; else its faction's
/// Base_Population_Capacity and each held type's Additional_Population_Capacity, and in a game of humans its allies'.
#[must_use]
pub fn population_cap(galaxy: &Galaxy, database: &Database, owner: &str) -> f64 {
    if galaxy.pop_cap_override != 0.0 && !galaxy.pop_cap_override.is_nan() {
        return galaxy.pop_cap_override;
    }
    let capacity =
        |cap: f64, kind: usize| cap + number_or(&object(database, kind), "Additional_Population_Capacity", 0.0);
    let base = database.faction(owner).map_or(0.0, |faction| number_or(&faction, "Base_Population_Capacity", 0.0));
    let mut cap = owned_types(galaxy, Some(owner)).into_iter().fold(base, capacity);
    if galaxy.humans.as_ref().is_some_and(|humans| !humans.is_empty()) {
        for player in &galaxy.players {
            let allied = database
                .faction(&player.faction)
                .is_some_and(|faction| faction.list("Allies").iter().any(|name| same(name, owner)));
            if !same(&player.faction, owner) && allied {
                cap = owned_types(galaxy, Some(&player.faction)).into_iter().fold(cap, capacity);
            }
        }
    }
    cap
}

/// The population a faction holds and has queued, rounded half up (`populationUsed`).
#[must_use]
pub fn population_used(galaxy: &Galaxy, database: &Database, owner: &str) -> f64 {
    let value = |kind: usize| number_or(&object(database, kind), "Population_Value", 0.0);
    let mut used: f64 = owned_types(galaxy, Some(owner)).into_iter().map(value).sum();
    for item in queued_items(galaxy, Some(owner)) {
        used += value(item.kind);
    }
    (used + 0.5).floor()
}

/// The queue a type goes to by the base it needs (`productionKind`): ground, else space, else none.
#[must_use]
pub fn production_kind(object: &Object<'_>) -> Option<QueueKind> {
    if number_or(object, "Required_Ground_Base_Level", 0.0) > 0.0 {
        Some(QueueKind::Ground)
    } else if number_or(object, "Required_Star_Base_Level", 0.0) > 0.0 {
        Some(QueueKind::Space)
    } else {
        None
    }
}

/// The queue a strategic type goes to (`strategicProductionKind`): space for a station or orbital structure, ground for
/// a ground structure, else by the base it needs.
#[must_use]
pub fn strategic_production_kind(object: &Object<'_>) -> Option<QueueKind> {
    match force_kind(object) {
        Some(ForceKind::Station | ForceKind::OrbitalStructure) => Some(QueueKind::Space),
        Some(ForceKind::GroundStructure) => Some(QueueKind::Ground),
        _ => production_kind(object),
    }
}

/// Whether a type is built strategically: a station, a structure, or a technology advance (`strategicItem`).
#[must_use]
pub fn strategic_item(object: &Object<'_>) -> bool {
    matches!(force_kind(object), Some(ForceKind::Station | ForceKind::GroundStructure | ForceKind::OrbitalStructure))
        || number_or(object, "Build_Advances_Tech_Level", 0.0) > 0.0
}

/// The queue a type goes to (`kindOf`).
#[must_use]
pub fn kind_of(object: &Object<'_>) -> Option<QueueKind> {
    if strategic_item(object) { strategic_production_kind(object) } else { production_kind(object) }
}

/// A faction's ground level at a planet: its ground structures there, at most 5 (`groundLevel`).
#[must_use]
pub fn ground_level(planet: &Planet, owner: Option<&str>) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a planet's structures are few")]
    let count = planet.ground_structures.iter().filter(|unit| unit.owner.as_deref() == owner).count() as f64;
    js::min(5.0, count)
}

/// An ability that cuts production's prices or times (`Reduce_Production_Price_Ability`, `..._Time_Ability`).
#[derive(Debug, Clone, PartialEq)]
pub struct ProductionEffect {
    pub price: bool,
    pub wide: bool,
    pub category: f64,
    pub amount: f64,
    pub types: Vec<String>,
    pub categories: Vec<String>,
    pub excluded_types: Vec<String>,
    pub excluded_categories: Vec<String>,
}

/// A value in capitals split at white space, commas and bars, empty parts kept as JavaScript's `split` keeps them.
fn split_upper(text: &str) -> Vec<String> {
    let upper = text.to_uppercase();
    let mut parts = vec![String::new()];
    let mut in_separator = false;
    for character in upper.chars() {
        if js::is_space(character) || matches!(character, ',' | '|') {
            if !in_separator {
                parts.push(String::new());
                in_separator = true;
            }
        } else {
            parts.last_mut().expect("one part at least").push(character);
            in_separator = false;
        }
    }
    parts
}

fn production_effect(ability: &Node) -> Option<ProductionEffect> {
    let tag = ability.tag.to_ascii_lowercase();
    let price = match tag.as_str() {
        "reduce_production_price_ability" => true,
        "reduce_production_time_ability" => false,
        _ => return None,
    };
    let wide = ability.val("Galaxy_Wide").unwrap_or("").to_ascii_lowercase();
    let value = |key: &str| split_upper(ability.val(key).unwrap_or(""));
    let amount_key = if price { "Price_Reduction_Percentage" } else { "Time_Reduction_Percentage" };
    Some(ProductionEffect {
        price,
        wide: wide.starts_with("yes") || wide.ends_with("true"),
        category: ability.num("Stacking_Category").unwrap_or(0.0),
        amount: ability.num(amount_key).unwrap_or(0.0),
        types: value("Applicable_Unit_Types"),
        categories: value("Applicable_Unit_Categories"),
        excluded_types: value("Excluded_Unit_Types"),
        excluded_categories: value("Excluded_Unit_Categories"),
    })
}

/// A type's production abilities (`effects`).
#[must_use]
pub fn production_effects(database: &Database, kind: usize) -> Vec<ProductionEffect> {
    let object = object(database, kind);
    object.sub("Abilities").iter().flat_map(|block| &block.children).filter_map(production_effect).collect()
}

/// Each of a faction's production abilities, where it is (a planet's place, or none in a jump) and whether a
/// galaxy-wide one is on there (`productionContexts`'s items).
fn visit(database: &Database, kind: usize, depth: usize, out: &mut dyn FnMut(ProductionEffect, bool)) {
    for effect in production_effects(database, kind) {
        out(effect, depth == 0);
    }
    if depth < 2 {
        let object = object(database, kind);
        for name in object.list("Company_Units").into_iter().chain(object.list("Squadron_Units")) {
            if let Some(member) = database.object_type(name) {
                visit(database, member.place(), depth + 1, out);
            }
        }
    }
}

/// The production abilities that serve a faction at a planet (`productionContext`): galaxy-wide ones of its planets
/// not of the first kind of corruption, and of all else it holds; local ones of what it holds at the planet. Members of
/// companies and squadrons count, two deep.
#[must_use]
pub fn production_context(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
) -> Vec<ProductionEffect> {
    let mut out = Vec::new();
    let mut take = |kind: usize, local: bool, wide_on: bool| {
        visit(database, kind, 0, &mut |effect: ProductionEffect, top: bool| {
            let on = if top { wide_on } else { true };
            if if effect.wide { on } else { local } {
                out.push(effect);
            }
        });
    };
    for (at, place) in galaxy.planets.iter().zip(0..) {
        let here = place == planet;
        if at.owner.as_deref() == owner && !at.destroyed {
            take(at.kind, here, at.current_corruption != Some(0));
        }
        if let Some(station) = at.station
            && station_holder(at) == owner
        {
            take(station, here, true);
        }
        let units = at.ground_structures.iter().chain(&at.orbital_structures).chain(&at.garrison);
        for unit in units.filter(|unit| unit.owner.as_deref() == owner) {
            take(unit.kind, here, true);
        }
    }
    let index = i64::try_from(galaxy.planets[planet].index).expect("few planets");
    for fleet in galaxy.fleets.iter().filter(|fleet| fleet.owner.as_deref() == owner) {
        let here = fleet.planet == index && fleet.leg.is_none();
        for unit in &fleet.units {
            take(unit.carries.unwrap_or(unit.kind), here, true);
        }
    }
    out
}

/// What production abilities leave of a type's price or time (`discount`): 1 less the sum, over stacking categories,
/// of the largest cut that applies, by name or category and not excluded; at most 0.999999, or 0.99 where a
/// galaxy-wide one applies.
#[must_use]
pub fn discount(database: &Database, kind: usize, context: &[ProductionEffect], price: bool) -> f64 {
    if context.is_empty() {
        return 1.0;
    }
    let object = object(database, kind);
    let (name, categories) = (object.name().to_uppercase(), database.categories(&object));
    let mut cap: f64 = 0.999_999;
    let mut groups: Vec<(f64, f64)> = Vec::new();
    for effect in context.iter().filter(|effect| effect.price == price) {
        let explicit = effect.types.contains(&name);
        let named = |list: &[String]| list.iter().any(|category| category == "ALL" || categories.contains(category));
        let by_category =
            named(&effect.categories) && !effect.excluded_types.contains(&name) && !named(&effect.excluded_categories);
        if !explicit && !by_category {
            continue;
        }
        if effect.wide {
            cap = js::min(cap, 0.99);
        }
        match groups.iter_mut().find(|(category, _)| *category == effect.category) {
            Some((_, largest)) => *largest = js::max(*largest, effect.amount),
            None => groups.push((effect.category, js::max(0.0, effect.amount))),
        }
    }
    1.0 - js::min(cap, groups.iter().fold(0.0, |sum, (_, amount)| sum + amount))
}

/// What corruption makes of a price or time for a faction that does not benefit from it (`corruptionFactor`): its
/// value of the tag, the second where the planet is corrupted, else the first; 1 where none.
#[must_use]
pub fn corruption_factor(database: &Database, planet: &Planet, owner: Option<&str>, tag: &str) -> f64 {
    let Some(faction) = given(owner).and_then(|owner| database.faction(owner)) else { return 1.0 };
    if faction.bool("Benefits_From_Corruption") == Some(true) {
        return 1.0;
    }
    let values = faction.list(tag);
    let place = usize::from(planet.current_corruption.unwrap_or(-1) != -1);
    values.get(place).map(|value| js::parse_float(value)).filter(|value| value.is_finite()).unwrap_or(1.0)
}

/// What building a type costs a faction at a planet (`productionCost`): its Build_Cost_Credits, cut by abilities and
/// corruption, and by technology's price for an advance; rounded, at least 1 where above 0.
#[must_use]
pub fn production_cost(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
    kind: usize,
    context: &[ProductionEffect],
) -> f64 {
    let object = object(database, kind);
    let tech = if tech_advance(&object) > 0.0 { tech_factor(galaxy, database, owner) } else { 1.0 };
    let corruption =
        corruption_factor(database, &galaxy.planets[planet], owner, "Corruption_Galactic_Production_Price_Multipliers");
    let value =
        number_or(&object, "Build_Cost_Credits", 0.0) * discount(database, kind, context, true) * corruption * tech;
    js::round(if value > 0.0 { js::max(1.0, value) } else { value })
}

/// How long building a type takes a faction at a planet, in thirtieths of a second (`productionTime`): its
/// Build_Time_Seconds times Production_Speed_Factor, in whole seconds; for space, faster by the constants'
/// Production_Speed_Mod_Base_Vs_Tech_ for a station above its Tech_Level; shared among factories where it says so; cut
/// by abilities and corruption.
#[must_use]
pub fn production_time(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
    kind: usize,
    context: &[ProductionEffect],
) -> f64 {
    let object = object(database, kind);
    let constants = database.constants();
    let at = &galaxy.planets[planet];
    let mut time =
        (number_or(&object, "Build_Time_Seconds", 0.0) * number_or(&constants, "Production_Speed_Factor", 1.0)).trunc();
    if production_kind(&object) == Some(QueueKind::Space) {
        let difference = at.space_level - number_or(&object, "Tech_Level", 0.0);
        if difference > 0.0 {
            let key = format!("Production_Speed_Mod_Base_Vs_Tech_{}", js::number_text(js::min(4.0, difference - 1.0)));
            time *= number_or(&constants, &key, 1.0);
        }
    }
    if object.bool("Build_Time_Reduced_By_Multiple_Factories") == Some(true) {
        let names: Vec<String> =
            object.list("Required_Special_Structures").iter().map(|name| name.to_uppercase()).collect();
        let structures =
            at.ground_structures.iter().chain(&at.orbital_structures).filter(|unit| unit.owner.as_deref() == owner);
        #[expect(clippy::cast_precision_loss, reason = "a planet's structures are few")]
        let factories = structures.filter(|unit| names.contains(&upper_name(database, unit.kind))).count() as f64;
        time /= js::max(1.0, factories);
    }
    let corruption = corruption_factor(database, at, owner, "Corruption_Galactic_Production_Time_Multipliers");
    js::max(0.0, (time * discount(database, kind, context, false) * corruption * 30.0).trunc()) / 30.0
}
