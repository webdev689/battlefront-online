//! The story's effects that wipe a faction's forces at a planet or hand the planet to another faction
//! (`galacticobliterate.js`).

use xml::Database;

use crate::politics::{Handover, change_controller};
use crate::record::{GalacticUnit, Galaxy, given, key};

/// What the story is told as forces are wiped, in order: a unit despawned, or a planet's station of a type lost
/// (`stationChanged` to none).
#[derive(Debug, Clone, PartialEq)]
pub enum Wiped {
    Despawned(Box<GalacticUnit>),
    StationLost(usize),
}

/// Drops the dead from a list, and the living whose own owner is the faction, despawning them (`kill`).
fn kill(units: &mut Vec<GalacticUnit>, owner: Option<&str>, wiped: &mut Vec<Wiped>) {
    units.retain_mut(|unit| {
        if key(unit.owner.as_deref()) != key(owner) || unit.dead {
            return !unit.dead;
        }
        unit.dead = true;
        wiped.push(Wiped::Despawned(Box::new(unit.clone())));
        false
    });
}

/// Takes a planet's station away, telling the story where it stood at a level above 0.
fn drop_station(galaxy: &mut Galaxy, planet: usize, wiped: &mut Vec<Wiped>) {
    let at = &mut galaxy.planets[planet];
    if let Some(station) = at.station
        && at.space_level > 0.0
    {
        wiped.push(Wiped::StationLost(station));
    }
    at.station = None;
    at.space_level = 0.0;
    at.station_owner = None;
}

/// Wipes a faction's forces at a planet (`obliterate`), by the units' own owners, in capitals: its station and orbital
/// structures where the station is the faction's (its owner's, else the planet's), its ground structures where its
/// ground base is the faction's (else the planet is), its units in its fleets in orbit there, not in a jump, and its
/// garrison; the dead go from each list touched, and fleets left empty from the galaxy.
pub fn obliterate(galaxy: &mut Galaxy, planet: usize, owner: Option<&str>) -> Vec<Wiped> {
    let mut wiped = Vec::new();
    let same = |name: Option<&str>| key(name) == key(owner);
    let at = &mut galaxy.planets[planet];
    if at.station.is_some() && same(given(at.station_owner.as_deref()).or(at.owner.as_deref())) {
        kill(&mut at.orbital_structures, owner, &mut wiped);
        drop_station(galaxy, planet, &mut wiped);
    }
    let at = &mut galaxy.planets[planet];
    if same(at.ground_base_owner.as_deref().or(at.owner.as_deref())) {
        kill(&mut at.ground_structures, owner, &mut wiped);
    }
    let index = at.index as i64;
    for fleet in &mut galaxy.fleets {
        if fleet.planet == index && fleet.leg.is_none() && same(fleet.owner.as_deref()) {
            kill(&mut fleet.units, owner, &mut wiped);
        }
    }
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
    kill(&mut galaxy.planets[planet].garrison, owner, &mut wiped);
    wiped
}

/// Hands a planet to a faction (`planetFactionChange`), unless it holds it, named in any case: its ground structures
/// are despawned and its station taken away, then it changes hands as [`change_controller`] says, paying the capture
/// bonus. What the story is told, and the handover; none where nothing changed.
pub fn planet_faction_change(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    faction: &str,
) -> Option<(Vec<Wiped>, Handover)> {
    let at = &mut galaxy.planets[planet];
    if key(at.owner.as_deref()) == key(Some(faction)) {
        return None;
    }
    let mut wiped: Vec<Wiped> = at
        .ground_structures
        .drain(..)
        .map(|mut unit| {
            unit.dead = true;
            Wiped::Despawned(Box::new(unit))
        })
        .collect();
    drop_station(galaxy, planet, &mut wiped);
    let handover = change_controller(galaxy, database, planet, faction, true);
    Some((wiped, handover))
}
