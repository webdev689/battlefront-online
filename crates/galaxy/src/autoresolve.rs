//! Auto-resolving a galactic battle (`galacticautoresolve.js`): the contrast table's order as the engine keeps it, a
//! type's weight against a contrast list, the combatants each side brings, and the bombers a fleet can call; the
//! fighting itself is in [`crate::autoresolve_fight`]. Categories' bits are read with the database
//! (Enum/GameObjectCategoryType.xml), as the reference reads them when the AI's plans load.

use xml::Database;

use crate::forces::{ForceKind, force_kind};
use crate::record::{Galaxy, UnitPlace, key};
use crate::strategic::{Spawn, StrategicCache, starting_spawns, strategic_categories, strategic_power};

/// A contrast list (`FriendlyContrastTypes`' entry): weights by type, then by category names, each in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContrastList {
    pub types: Vec<(usize, f64)>,
    pub kinds: Vec<(String, f64)>,
}

/// The contrast table: each enemy category's list, by the category's name, in order.
pub type Contrast = Vec<(String, ContrastList)>;

/// A number at a single's precision (`Math.fround`).
pub(crate) fn single(number: f64) -> f64 {
    #[expect(clippy::cast_possible_truncation, reason = "Math.fround: to the nearest single")]
    let value = number as f32;
    f64::from(value)
}

/// The bits of category names (`mask`): each name's, together; a name no category has none.
pub(crate) fn mask(database: &Database, names: &[&str]) -> i128 {
    names.iter().fold(0, |bits, name| bits | database.category_mask(&key(Some(name))))
}

/// A text's words, split at white space, commas and bars (`split(/[\s,|]+/)`), an empty word kept at either end.
pub(crate) fn words(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> =
        text.split(|character: char| js::is_space(character) || character == ',' || character == '|').collect();
    out.dedup_by(|later, earlier| later.is_empty() && earlier.is_empty());
    let last = out.len().saturating_sub(1);
    let mut kept = Vec::new();
    for (place, word) in out.into_iter().enumerate() {
        if !word.is_empty() || place == 0 || place == last {
            kept.push(word);
        }
    }
    kept
}

/// The bits of a type's strategic categories (`typeMask`).
pub(crate) fn type_mask(database: &Database, cache: &StrategicCache, kind: usize) -> i128 {
    let categories = strategic_categories(database, cache, kind);
    let names: Vec<&str> = categories.iter().map(String::as_str).collect();
    mask(database, &names)
}

/// Whether a type is of any of the categories a name lists (`matches`): by their bits where the database has
/// categories, else by its strategic categories, the name split at bars.
pub(crate) fn matches(database: &Database, cache: &StrategicCache, kind: usize, name: &str) -> bool {
    if !database.has_categories() {
        let categories = strategic_categories(database, cache, kind);
        return name.split('|').any(|part| categories.contains(&key(Some(part))));
    }
    type_mask(database, cache, kind) & mask(database, &words(name)) != 0
}

/// The engine's bucket for a contrast entry's bits, of a table of `count` buckets (`bucket`).
fn bucket(value: u64, count: i64) -> i64 {
    #[expect(clippy::cast_possible_truncation, reason = "the bits' low 32, as BigInt.asUintN(32) takes them")]
    let low = value as u32;
    let x = i64::from((low ^ 0xdead_beef) & 0x7fff_ffff);
    let mut hashed = (x % 127_773) * 16_807 - (x / 127_773) * 2_836;
    if hashed < 0 {
        hashed += 2_147_483_647;
    }
    hashed & (count - 1)
}

/// Orders the contrast table as the engine's hash table keeps it (`nativeAutoContrast`): each entry by its
/// categories' bits, an entry whose bits an earlier one has dropped; buckets grow eightfold up to 512, then to the
/// next power of two, each kept sorted by bits.
#[must_use]
pub fn native_auto_contrast(database: &Database, contrast: Contrast) -> Contrast {
    let values: Vec<u64> = contrast
        .iter()
        .map(|(name, _)| {
            #[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation, reason = "BigInt.asUintN(64)")]
            let value = mask(database, &words(name)) as u64;
            value
        })
        .collect();
    let mut count: i64 = 8;
    let mut list: Vec<usize> = Vec::new();
    let place = |list: &mut Vec<usize>, entry: usize, same: &[usize]| {
        let after = same.iter().rev().find(|&&other| values[other] <= values[entry]);
        let at = match (same.first(), after) {
            (None, _) => list.len(),
            (Some(_), Some(after)) => list.iter().position(|other| other == after).map_or(0, |at| at + 1),
            (Some(first), None) => list.iter().position(|other| other == first).unwrap_or(0),
        };
        list.insert(at, entry);
    };
    for entry in 0..contrast.len() {
        if list.iter().any(|&other| values[other] == values[entry]) {
            continue;
        }
        if list.len() as i64 + 1 > count {
            count = if count < 512 { count * 8 } else { (list.len() as i64 + 1).max(1) };
            count = (count as u64).next_power_of_two() as i64;
            let mut seen: Vec<(i64, Vec<usize>)> = Vec::new();
            for old in list.clone() {
                let slot = bucket(values[old], count);
                let at = seen.iter().position(|(key, _)| *key == slot);
                let same = at.map(|at| seen[at].1.clone()).unwrap_or_default();
                if !same.is_empty() {
                    list.retain(|&other| other != old);
                    place(&mut list, old, &same);
                }
                let mut same = same;
                same.push(old);
                js::sort_by(&mut same, |&a, &b| match values[a].cmp(&values[b]) {
                    core::cmp::Ordering::Less => -1.0,
                    core::cmp::Ordering::Greater => 1.0,
                    core::cmp::Ordering::Equal => 0.0,
                });
                match at {
                    Some(at) => seen[at].1 = same,
                    None => seen.push((slot, same)),
                }
            }
        }
        let slot = bucket(values[entry], count);
        let same: Vec<usize> = list.iter().copied().filter(|&other| bucket(values[other], count) == slot).collect();
        place(&mut list, entry, &same);
    }
    let mut taken: Vec<Option<(String, ContrastList)>> = contrast.into_iter().map(Some).collect();
    list.into_iter().filter_map(|entry| taken[entry].take()).collect()
}

/// A type's weight against a contrast list (`contrastWeight`): as the list weighs the type itself; else the mean of
/// the weights other than 1 of the categories it is of, 1 where it is only of categories weighed 1, else 0.
#[must_use]
pub fn contrast_weight(database: &Database, cache: &StrategicCache, kind: usize, list: Option<&ContrastList>) -> f64 {
    let Some(list) = list else { return 0.0 };
    if let Some(&(_, value)) = list.types.iter().find(|(weighed, _)| *weighed == kind) {
        return value;
    }
    let (mut sum, mut count, mut matched) = (0.0, 0.0, false);
    for (category, value) in &list.kinds {
        if matches(database, cache, kind, category) {
            matched = true;
            if *value != 1.0 {
                sum += value;
                count += 1.0;
            }
        }
    }
    if count > 0.0 {
        sum / count
    } else if matched {
        1.0
    } else {
        0.0
    }
}

/// A type's members' names, its Company_Units then Squadron_Units.
pub(crate) fn member_names(database: &Database, kind: usize) -> Vec<&str> {
    database
        .types
        .at(kind)
        .map(|object| [object.list("Company_Units"), object.list("Squadron_Units")].concat())
        .unwrap_or_default()
}

/// Whether a type is a named hero, or leads one among its members (`namedHero`).
#[must_use]
pub fn named_hero(database: &Database, kind: usize) -> bool {
    named_hero_of(database, kind, &mut Vec::new())
}

fn named_hero_of(database: &Database, kind: usize, seen: &mut Vec<usize>) -> bool {
    if seen.contains(&kind) {
        return false;
    }
    seen.push(kind);
    let Some(object) = database.types.at(kind) else { return false };
    object.bool("Is_Named_Hero") == Some(true)
        || member_names(database, kind)
            .into_iter()
            .filter_map(|name| database.object_type(name))
            .any(|member| named_hero_of(database, member.place(), seen))
}

/// The type that fights for another (`effective`): where a member names a unique unit of the battle's kind, the
/// stronger of the type and that unit.
fn effective(database: &Database, cache: &StrategicCache, kind: usize, space: bool) -> usize {
    let tag = if space { "Unique_Space_Unit" } else { "Unique_Ground_Unit" };
    for name in member_names(database, kind) {
        let unique = database.object_type(name).and_then(|member| database.object_type(member.str(tag)));
        if let Some(unique) = unique {
            let stronger = strategic_power(database, cache, kind) > strategic_power(database, cache, unique.place());
            return if stronger { kind } else { unique.place() };
        }
    }
    kind
}

/// What a side brings to an auto-resolved battle (`autoCombatant`).
#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    pub spawns: Vec<Spawn>,
    pub spawn_power: f64,
    /// The type that fights, and the type it stands for.
    pub kind: usize,
    pub original: usize,
    pub owner: Option<String>,
    /// The unit of the galaxy it is, where it is one.
    pub record: Option<UnitPlace>,
    pub station: bool,
    pub transport: bool,
    pub hero: bool,
    /// The types it fights as.
    pub parts: Vec<usize>,
    pub power: f64,
    /// Whether it is the planet's ground base (`groundBase`).
    pub ground_base: bool,
}

/// How a combatant is brought: the unit it is, whether it is a station or a transport, the battle's kind, and its
/// owner's technology (below 0 for none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatantOptions {
    pub record: Option<UnitPlace>,
    pub station: bool,
    pub transport: bool,
    pub space: bool,
    pub tech: f64,
}

impl Default for CombatantOptions {
    fn default() -> Self {
        Self { record: None, station: false, transport: false, space: true, tech: -1.0 }
    }
}

/// A combatant of a type for an owner (`autoCombatant`): the type that fights for it; a transport only where it
/// carries a company that fights as itself, and then of no parts or spawns; else it fights as that type, with what
/// it spawns at its owner's technology, their power summed at a single's precision.
#[must_use]
pub fn auto_combatant(
    database: &Database,
    cache: &StrategicCache,
    (kind, owner): (usize, Option<&str>),
    options: CombatantOptions,
) -> Combatant {
    let resolved = effective(database, cache, kind, options.space);
    let company = database.types.at(resolved).and_then(|object| force_kind(&object)) == Some(ForceKind::Company);
    let transport = options.transport && !(resolved != kind && !company);
    let parts = if transport { Vec::new() } else { vec![resolved] };
    let spawns: Vec<Spawn> = if !transport && options.tech >= 0.0 {
        starting_spawns(database, resolved, options.tech, false).into_iter().filter(|spawn| spawn.count > 0.0).collect()
    } else {
        Vec::new()
    };
    let spawn_power = spawns
        .iter()
        .fold(0.0, |sum, spawn| single(sum + single(strategic_power(database, cache, spawn.kind) * spawn.count)));
    Combatant {
        spawns,
        spawn_power,
        kind: resolved,
        original: kind,
        owner: owner.map(str::to_owned),
        record: options.record,
        station: options.station,
        transport,
        hero: named_hero(database, kind),
        parts,
        power: strategic_power(database, cache, resolved),
        ground_base: false,
    }
}

/// Whether a combatant is a superweapon, by its first member's or its own categories, and whether one of its members
/// kills superweapons (`specialCombatant`).
#[must_use]
pub fn special_combatant(database: &Database, cache: &StrategicCache, combatant: &Combatant) -> (bool, bool) {
    let children: Vec<usize> = member_names(database, combatant.original)
        .into_iter()
        .filter_map(|name| database.object_type(name))
        .map(|member| member.place())
        .collect();
    let first = children.first().copied().unwrap_or(combatant.original);
    let killer = children.iter().any(|&child| {
        database.types.at(child).is_some_and(|object| object.bool("Is_Super_Weapon_Killer") == Some(true))
    });
    (matches(database, cache, first, "SUPER"), killer)
}

/// An owner's technology, by its player named in any case; 0 where none.
fn tech_of(galaxy: &Galaxy, owner: Option<&str>) -> f64 {
    let tech =
        galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(owner)).map_or(0.0, |player| player.tech);
    if tech == 0.0 || tech.is_nan() { 0.0 } else { tech }
}

/// The units alive in an owner's fleets in orbit at a planet, not in a jump, by type.
fn orbiting(galaxy: &Galaxy, planet: usize, owner: Option<&str>) -> Vec<usize> {
    galaxy
        .fleets
        .iter()
        .filter(|fleet| {
            fleet.planet == planet as i64 && fleet.leg.is_none() && key(fleet.owner.as_deref()) == key(owner)
        })
        .flat_map(|fleet| fleet.units.iter().filter(|unit| !unit.dead).map(|unit| unit.kind))
        .collect()
}

/// The bomber a land battle's attacker can call from orbit (`landBomber`): of the first unit alive in its fleets there
/// whose squadrons, spawned at each technology level up to its own (at most 5), or whose own members, name a
/// Land_Bomber_Type; its members' come last and win.
#[must_use]
pub fn land_bomber(galaxy: &Galaxy, database: &Database, planet: usize, owner: Option<&str>) -> Option<usize> {
    let tech = tech_of(galaxy, owner);
    let bomber = |kind: Option<usize>| {
        kind.and_then(|kind| database.types.at(kind))
            .and_then(|object| database.object_type(object.str("Land_Bomber_Type")))
    };
    let place = |name: &str| database.object_type(name).map(|object| object.place());
    for kind in orbiting(galaxy, planet, owner) {
        let mut found = None;
        let mut tier = 0.0;
        while tier <= js::min(5.0, tech) && found.is_none() {
            'spawns: for spawn in starting_spawns(database, kind, tier, true) {
                let squadrons =
                    database.types.at(spawn.kind).map(|object| object.list("Squadron_Units")).unwrap_or_default();
                for name in squadrons {
                    found = bomber(place(name));
                    if found.is_some() {
                        break 'spawns;
                    }
                }
            }
            tier += 1.0;
        }
        if let Some(actual) = member_names(database, kind).into_iter().find_map(|name| bomber(place(name))) {
            found = Some(actual);
        }
        if let Some(found) = found {
            return Some(found.place());
        }
    }
    None
}

/// The bombing run an owner's fleets in orbit can make (`orbitBombingRun`): the owner, the last bomber's
/// Land_Bomber_Type, trimmed, and how many bombers there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BombingRun {
    pub owner: Option<String>,
    pub kind: String,
    pub count: u32,
}

/// The bombers among an owner's units alive in orbit at a planet, not in a jump (`orbitBombingRun`): each unit and
/// each of its members of Ship_Class Bomber, else each bomber among the members of what it spawns at each technology
/// level up to its owner's (at most 5); a run where the last bomber names a Land_Bomber_Type the database has.
#[must_use]
pub fn orbit_bombing_run(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
) -> Option<BombingRun> {
    let tech = tech_of(galaxy, owner);
    let bomber =
        |kind: usize| database.types.at(kind).is_some_and(|object| key(Some(object.str("Ship_Class"))) == "BOMBER");
    let members = |kind: usize| -> Vec<usize> {
        let Some(object) = database.types.at(kind) else { return Vec::new() };
        let names = [object.list("Squadron_Units"), object.list("Company_Units")].concat();
        names.into_iter().filter_map(|name| database.object_type(name)).map(|member| member.place()).collect()
    };
    let (mut count, mut last) = (0, None);
    let mut visit = |kind: usize| {
        if bomber(kind) {
            count += 1;
            last = Some(kind);
            return;
        }
        let mut tier = 0.0;
        while tier <= js::min(5.0, tech) {
            for spawn in starting_spawns(database, kind, tier, true) {
                for member in members(spawn.kind).into_iter().filter(|&member| bomber(member)) {
                    count += 1;
                    last = Some(member);
                }
            }
            tier += 1.0;
        }
    };
    for kind in orbiting(galaxy, planet, owner) {
        visit(kind);
        for member in members(kind) {
            visit(member);
        }
    }
    let name = js::trim(database.types.at(last?)?.str("Land_Bomber_Type"));
    if name.is_empty() || database.object_type(name).is_none() {
        return None;
    }
    Some(BombingRun { owner: owner.map(str::to_owned), kind: name.to_owned(), count })
}
