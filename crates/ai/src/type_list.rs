//! What a weighted type list finds at a planet (`evaluatetypelist.js`'s `typesPresent`, the scripts'
//! `EvaluateTypeList`): for each of its entries, in order, whether something of that type or category stands there
//! for a player's opponents.

use galaxy::{Galaxy, faction_related, given, strategic_categories};
use xml::Database;

/// An entry of a weighted type list: a type, or a category named in capitals (`weightedEntries`). A list gives its
/// types first, then its categories, each in the order the script gave them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    Type(usize),
    Category(String),
}

/// What stands at a planet for a faction's opponents, by type (`opposingTypesAt`): the units of fleets in orbit, not
/// in a jump, of owners its own lists make enemies, with the companies they carry; then its garrison, ground and orbital
/// structures, by their own owner or else the planet's; then its station, by the planet's owner. Dead units are passed.
fn opposing_types_at(database: &Database, galaxy: &Galaxy, faction: Option<&str>, planet: usize) -> Vec<usize> {
    let cache = &galaxy.strategic;
    let opposed = |owner: Option<&str>| {
        given(owner).is_some_and(|owner| faction_related(database, cache, faction, Some(owner), false))
    };
    let mut kinds = Vec::new();
    let mut take = |unit: &galaxy::GalacticUnit| {
        if !unit.dead {
            kinds.push(unit.kind);
            kinds.extend(unit.carries);
        }
    };
    let at = &galaxy.planets[planet];
    let orbiting = galaxy.fleets.iter().filter(|fleet| fleet.planet == planet as i64 && fleet.leg.is_none());
    for fleet in orbiting.filter(|fleet| opposed(fleet.owner.as_deref())) {
        fleet.units.iter().for_each(&mut take);
    }
    for unit in at.garrison.iter().chain(&at.ground_structures).chain(&at.orbital_structures) {
        if opposed(given(unit.owner.as_deref()).or(at.owner.as_deref())) {
            take(unit);
        }
    }
    if let Some(station) = at.station.filter(|_| opposed(at.owner.as_deref())) {
        kinds.push(station);
    }
    kinds
}

/// For each entry, whether something of its type, or of a type in its category, stands at the planet for the
/// faction's opponents (`typesPresent`); all false where there is no planet.
#[must_use]
pub fn types_present(
    database: &Database,
    galaxy: &Galaxy,
    faction: Option<&str>,
    planet: Option<usize>,
    entries: &[Listed],
) -> Vec<bool> {
    let Some(planet) = planet.filter(|&planet| planet < galaxy.planets.len()) else {
        return vec![false; entries.len()];
    };
    let present = opposing_types_at(database, galaxy, faction, planet);
    let matches = |entry: &Listed, kind: usize| match entry {
        Listed::Type(listed) => *listed == kind,
        Listed::Category(category) => strategic_categories(database, &galaxy.strategic, kind).contains(category),
    };
    entries.iter().map(|entry| present.iter().any(|&kind| matches(entry, kind))).collect()
}
