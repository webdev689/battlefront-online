//! What planets' abilities give their holders (`planetabilities.js`): cheaper technology, upgrades carried into every
//! battle, upgrades corruption brings, free upgrades, and the gambling arenas' income rolls.

use indexmap::IndexMap;
use js::{is_array_index, trim};
use xml::{Database, Node};

use crate::overrides::yes_unless_no;
use crate::record::{Galaxy, Gambling, Planet};

/// A name as this file keys it: trimmed, in capitals.
fn trimmed_key(name: Option<&str>) -> String {
    trim(name.unwrap_or("")).to_uppercase()
}

fn same(a: Option<&str>, b: Option<&str>) -> bool {
    trimmed_key(a) == trimmed_key(b)
}

/// Who holds a planet's bonuses: its political holder where one is set, even empty, else its owner.
fn holder(planet: &Planet) -> Option<&str> {
    planet.political_owner.as_deref().or(planet.owner.as_deref())
}

/// The abilities of a type of a tag, in capitals, that are on at the start (`abilitiesOf`).
fn abilities_of<'a>(database: &'a Database, kind: usize, tag: &str) -> Vec<&'a Node> {
    let Some(object) = database.types.at(kind) else { return Vec::new() };
    let blocks = object.sub("Abilities").iter().flat_map(|block| &block.children);
    let enabled = |ability: &&Node| yes_unless_no(ability.val("Initially_Enabled"));
    blocks.filter(|ability| ability.tag.to_uppercase() == tag).filter(enabled).collect()
}

/// Whether a planet's abilities serve its holder (`planetBonusesOn`): held, not destroyed, not of the first kind of
/// corruption, and its holder not a neutral faction.
#[must_use]
pub fn planet_bonuses_on(database: &Database, planet: &Planet) -> bool {
    let Some(holder) = holder(planet).filter(|holder| !holder.is_empty()) else { return false };
    let neutral = database.faction(holder).is_some_and(|faction| faction.bool("Is_Neutral") == Some(true));
    !planet.destroyed && planet.current_corruption.unwrap_or(-1) != 0 && !neutral
}

/// What a faction's technology costs (`techFactor`): 1 less each price cut its planets give, each at most 1, never
/// below 0.0001.
#[must_use]
pub fn tech_factor(galaxy: &Galaxy, database: &Database, owner: Option<&str>) -> f64 {
    let mut sum = 0.0;
    for planet in &galaxy.planets {
        if same(holder(planet), owner) && planet_bonuses_on(database, planet) {
            for ability in abilities_of(database, planet.kind, "REDUCE_TECHNOLOGY_PRICE_ABILITY") {
                sum += js::min(1.0, ability.num("Price_Reduction_Percentage").unwrap_or(0.0));
            }
        }
    }
    js::max(0.0001, 1.0 - sum)
}

/// The upgrades a faction carries into battles, space's and land's, by the type's names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Upgrades {
    pub space: Vec<String>,
    pub land: Vec<String>,
}

/// Upgrades by faction, in the order a JavaScript object keeps its keys: array indices first, ascending, then the
/// rest in the order first set.
fn faction_entry<'a>(by: &'a mut IndexMap<String, Upgrades>, faction: &str) -> &'a mut Upgrades {
    if !by.contains_key(faction) {
        let place = if is_array_index(faction.as_bytes()) {
            let value: u64 = faction.parse().unwrap_or(0);
            by.keys().take_while(|key| is_array_index(key.as_bytes()) && key.parse().unwrap_or(0) < value).count()
        } else {
            by.len()
        };
        by.shift_insert(place, faction.to_owned(), Upgrades::default());
    }
    by.get_mut(faction).expect("inserted above")
}

/// The upgrades planets' abilities give their holders in every battle (`galaxyWideUpgrades`): the space and land
/// upgrades each Galaxy Wide Upgrade ability names, where the database has the type.
#[must_use]
pub fn galaxy_wide_upgrades(galaxy: &Galaxy, database: &Database) -> IndexMap<String, Upgrades> {
    let mut by = IndexMap::new();
    for planet in &galaxy.planets {
        if !planet_bonuses_on(database, planet) {
            continue;
        }
        let holder = holder(planet).unwrap_or_default();
        for ability in abilities_of(database, planet.kind, "GALAXY_WIDE_UPGRADE_ABILITY") {
            let own = faction_entry(&mut by, holder);
            for (list, tag) in [(&mut own.space, "Space_Upgrade_Type"), (&mut own.land, "Land_Upgrade_Type")] {
                let name = ability.val(tag).unwrap_or("");
                if !name.is_empty() && database.object_type(name).is_some() {
                    list.push(name.to_owned());
                }
            }
        }
    }
    by
}

/// The upgrade a kind of corruption brings a faction's battles (`corruptionUpgrade`): its
/// Automatic_Planetary_Corruption_Upgrade_Type at that place, where the database has the type.
#[must_use]
pub fn corruption_upgrade(database: &Database, faction: &str, corruption: i32) -> Option<usize> {
    let place = usize::try_from(corruption).ok()?;
    let faction = database.faction(faction)?;
    let names = faction.list("Automatic_Planetary_Corruption_Upgrade_Type");
    let name = names.get(place)?;
    database.object_type(trim(name)).map(|kind| kind.place())
}

/// The upgrades each faction carries into a battle at a planet (`battleUpgrades`): those planets give, then each
/// player's for the planet's corruption.
#[must_use]
pub fn battle_upgrades(galaxy: &Galaxy, database: &Database, planet: Option<usize>) -> IndexMap<String, Upgrades> {
    let mut by = galaxy_wide_upgrades(galaxy, database);
    let corruption = planet.and_then(|planet| galaxy.planets[planet].current_corruption).unwrap_or(-1);
    for player in &galaxy.players {
        let Some(kind) = corruption_upgrade(database, &player.faction, corruption) else { continue };
        let name = database.types.at(kind).expect("a type").name().to_owned();
        let own = faction_entry(&mut by, &player.faction);
        own.space.push(name.clone());
        own.land.push(name);
    }
    by
}

/// Gives a faction the upgrades it is owed for free (`giveFreeUpgrades`): each named type that is the first of its
/// line and the faction's own, unless it holds that type or any later in the line.
pub fn give_free_upgrades(
    database: &Database,
    names: &[&str],
    faction: &str,
    mut has: impl FnMut(usize) -> bool,
    mut give: impl FnMut(usize),
) {
    for name in names {
        let Some(head) = database.object_type(name) else { continue };
        let ours = head.list("Affiliation").iter().any(|named| same(Some(named), Some(faction)));
        if !ours || !trim(head.str("Previous_Upgrade_Level_Type")).is_empty() {
            continue;
        }
        let mut seen = Vec::new();
        let mut held = false;
        let mut level = Some(head);
        while let Some(at) = level.filter(|at| !seen.contains(&at.place())) {
            seen.push(at.place());
            if has(at.place()) {
                held = true;
                break;
            }
            level = database.object_type(trim(at.str("Next_Upgrade_Level_Type")));
        }
        if !held {
            give(head.place());
        }
    }
}

/// The gambling arenas' turn (`stepGambling`): on each planet whose owner keeps live structures with Planet Income
/// Gambling abilities, each ability, once its interval is up, sets a share of the planet's income: a draw at or above
/// its chance takes up to its least, else up to its most, by a second draw. A planet with none forgets its arenas.
pub fn step_gambling(galaxy: &mut Galaxy, database: &Database, now: f64) {
    for at in 0..galaxy.planets.len() {
        let planet = &galaxy.planets[at];
        let held = planet.owner.as_deref().is_some_and(|owner| !owner.is_empty()) && !planet.destroyed;
        let mut arenas = Vec::new();
        if held {
            for structure in &planet.ground_structures {
                if !structure.dead && same(structure.owner.as_deref(), planet.owner.as_deref()) {
                    arenas.extend(abilities_of(database, structure.kind, "PLANET_INCOME_GAMBLING_ABILITY"));
                }
            }
        }
        if arenas.is_empty() {
            galaxy.planets[at].gambling = None;
            continue;
        }
        let state = *galaxy.planets[at].gambling.get_or_insert_with(Gambling::default);
        if now + 1e-7 < state.next {
            continue;
        }
        let mut modifier = 0.0;
        let mut next = state.next;
        for ability in arenas {
            let number = |tag: &str| ability.num(tag).unwrap_or(0.0);
            let (least, most, chance) =
                (number("Min_Income_Modifier"), number("Max_Income_Modifier"), number("Chance_To_Win"));
            modifier +=
                if chance <= galaxy.random.draw() { least * galaxy.random.draw() } else { most * galaxy.random.draw() };
            next = now + js::max(number("Evaluation_Interval_In_Secs"), 1.0);
        }
        galaxy.planets[at].gambling = Some(Gambling { next, modifier });
    }
}
