//! Fleets managed in orbit (`fleetmanagement.js`'s rules): the AI's pathfinder, marking one, the planets a fleet could
//! reach, and moving units between fleets at a planet. Dragging units in the overview is the client's.

use xml::Database;

use crate::forces::is_human_faction;
use crate::record::{Fleet, GalacticUnit, Galaxy};

/// Whether the pathfinder is chosen for the player (`pathfinderAuto`): Pathfinder_Slot_Index of -1.
#[must_use]
pub fn pathfinder_auto(database: &Database) -> bool {
    database.constants().num("Pathfinder_Slot_Index").unwrap_or(999.0).trunc() == -1.0
}

/// The unit the AI makes its fleet's pathfinder (`aiPathfinder`), where the galaxy gives the AI pathfinders, the
/// faction is not a human's and none leads yet: the first of Preferred_Pathfinder_Types, among those not heroes and
/// then among heroes (a named hero, or a company with one), by itself or what it carries.
#[must_use]
pub fn ai_pathfinder(
    galaxy: &Galaxy,
    database: &Database,
    owner: Option<&str>,
    records: &[GalacticUnit],
) -> Option<usize> {
    if !galaxy.ai_pathfinders
        || is_human_faction(galaxy, owner.unwrap_or_default())
        || records.is_empty()
        || records.iter().any(|unit| unit.pathfinder)
    {
        return None;
    }
    let wanted: Vec<String> =
        database.constants().list("Preferred_Pathfinder_Types").into_iter().map(str::to_uppercase).collect();
    let types = |unit: &GalacticUnit| {
        [Some(unit.kind), unit.carries]
            .into_iter()
            .flatten()
            .filter_map(|kind| database.types.at(kind))
            .collect::<Vec<_>>()
    };
    let hero = |unit: &GalacticUnit| {
        types(unit).iter().any(|object| {
            object.bool("Is_Named_Hero") == Some(true)
                || object.list("Company_Units").into_iter().any(|name| {
                    database.object_type(name).is_some_and(|member| member.bool("Is_Named_Hero") == Some(true))
                })
        })
    };
    for heroes in [false, true] {
        for name in &wanted {
            let found = records.iter().position(|unit| {
                hero(unit) == heroes && types(unit).iter().any(|object| object.name().to_uppercase() == *name)
            });
            if found.is_some() {
                return found;
            }
        }
    }
    None
}

/// Makes a unit its fleet's pathfinder, the only one (`markPathfinder`); with none, or one not in it, none leads.
pub fn mark_pathfinder(fleet: &mut Fleet, record: Option<usize>) {
    for (place, unit) in fleet.units.iter_mut().enumerate() {
        if unit.pathfinder && Some(place) != record {
            unit.pathfinder = false;
        }
    }
    if let Some(unit) = record.and_then(|place| fleet.units.get_mut(place)) {
        unit.pathfinder = true;
    }
}

/// The planets reachable from one along its links, in the order found, it first (`reachableFleetPlanets`).
#[must_use]
pub fn reachable_fleet_planets(galaxy: &Galaxy, from: usize) -> Vec<usize> {
    if from >= galaxy.planets.len() {
        return Vec::new();
    }
    let mut seen = vec![from];
    let mut next = 0;
    while next < seen.len() {
        for link in galaxy.links.get(seen[next]).map_or(&[][..], Vec::as_slice) {
            if !seen.contains(&link.to) {
                seen.push(link.to);
            }
        }
        next += 1;
    }
    seen
}

/// A faction's fleet in orbit at a planet in a slot (`orbitalFleet`); a fleet without a slot is in 0.
#[must_use]
pub fn orbital_fleet(galaxy: &Galaxy, planet: usize, owner: Option<&str>, slot: u32) -> Option<usize> {
    let here = i64::try_from(planet).ok()?;
    galaxy.fleets.iter().position(|fleet| {
        fleet.leg.is_none()
            && fleet.planet == here
            && fleet.owner.as_deref() == owner
            && fleet.slot.unwrap_or(0) == slot
    })
}

/// Moves units from a fleet in orbit to another of its owner at the planet (`transferFleetUnits`): those chosen (all
/// where none) alive, into the fleet given, else the one in the slot, else a new one there; fleets left empty go. The
/// fleet they are in after, or none where the fleets are not the owner's in orbit together, the slot is not 0 to 2,
/// or there is nothing to move.
pub fn transfer_fleet_units(
    galaxy: &mut Galaxy,
    (source, owner): (usize, Option<&str>),
    slot: f64,
    records: Option<&[usize]>,
    target: Option<usize>,
) -> Option<usize> {
    let from = galaxy.fleets.get(source)?;
    if from.leg.is_some() || from.owner.as_deref() != owner || slot.fract() != 0.0 || !(0.0..=2.0).contains(&slot) {
        return None;
    }
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a slot checked whole, 0 to 2")]
    let slot = slot as u32;
    if let Some(target) = target {
        let to = galaxy.fleets.get(target)?;
        if to.leg.is_some() || to.planet != from.planet || to.owner.as_deref() != owner {
            return None;
        }
    }
    let moving: Vec<usize> = (0..from.units.len())
        .filter(|&place| !from.units[place].dead && records.is_none_or(|records| records.contains(&place)))
        .collect();
    if moving.is_empty() {
        return None;
    }
    let planet = from.planet;
    let target = target.or_else(|| usize::try_from(planet).ok().and_then(|at| orbital_fleet(galaxy, at, owner, slot)));
    if target == Some(source) {
        return Some(source);
    }
    let target = target.unwrap_or_else(|| {
        galaxy.fleets.push(Fleet {
            owner: owner.map(str::to_owned),
            planet,
            dest: -1,
            slot: Some(slot),
            ..Fleet::default()
        });
        galaxy.fleets.len() - 1
    });
    let units = core::mem::take(&mut galaxy.fleets[source].units);
    for (place, unit) in units.into_iter().enumerate() {
        if moving.contains(&place) {
            galaxy.fleets[target].units.push(unit)
        } else {
            galaxy.fleets[source].units.push(unit)
        }
    }
    let kept: Vec<bool> = galaxy.fleets.iter().map(|fleet| !fleet.units.is_empty()).collect();
    let before = kept[..target].iter().filter(|&&kept| !kept).count();
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
    Some(target - before)
}
