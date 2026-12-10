//! Companies in the galaxy (`invasion.js`): carried in transports, embarked from a garrison and raised into orbit,
//! landed on a friendly planet, sent to invade, and a land battle's result applied to the planet.

use xml::Database;

use crate::forces::{ForceKind, OrbitEntry, force_kind};
use crate::movement::Moved;
use crate::politics::{Handover, surface_reachable};
use crate::prerequisites::planet_allows_company;
use crate::record::{Fleet, GalacticUnit, Galaxy, TacticalStructure};
use crate::relation::hidden;

/// The company a unit is or carries (`carriedCompany`).
#[must_use]
pub fn carried_company(database: &Database, unit: &GalacticUnit) -> Option<usize> {
    unit.carries.or_else(|| {
        let kind = database.types.at(unit.kind)?;
        (force_kind(&kind) == Some(ForceKind::Company)).then_some(unit.kind)
    })
}

/// The transport that carries a company in space: its first Company_Transport_Unit (`companyTransport`).
#[must_use]
pub fn company_transport(database: &Database, company: Option<usize>) -> Option<usize> {
    let kind = database.types.at(company?)?;
    let name = kind.list("Company_Transport_Unit").first().copied()?;
    database.object_type(name).map(|object| object.place())
}

/// The type a unit takes in a land battle's space: a company's transport, else its own (`tacticalTransportType`).
#[must_use]
pub fn tactical_transport_type(database: &Database, unit: &GalacticUnit) -> usize {
    let company = database.types.at(unit.kind).is_some_and(|kind| force_kind(&kind) == Some(ForceKind::Company));
    if company { company_transport(database, carried_company(database, unit)).unwrap_or(unit.kind) } else { unit.kind }
}

/// The ship a company is in space: the first Unique_Space_Unit of its members (`companySpaceForm`).
#[must_use]
pub fn company_space_form(database: &Database, company: Option<usize>) -> Option<usize> {
    let kind = database.types.at(company?)?;
    kind.list("Company_Units").into_iter().find_map(|name| {
        let member = database.object_type(name)?;
        database.object_type(member.str("Unique_Space_Unit")).map(|unique| unique.place())
    })
}

/// The type a unit fights a space battle as: its company's ship, else its transport type (`spaceBattleType`).
#[must_use]
pub fn space_battle_type(database: &Database, unit: &GalacticUnit) -> usize {
    company_space_form(database, carried_company(database, unit))
        .unwrap_or_else(|| tactical_transport_type(database, unit))
}

/// Whether a faction lists another, named, among its Enemies, in capitals.
fn hostile(database: &Database, owner: Option<&str>, other: Option<&str>) -> bool {
    let Some(other) = other.filter(|other| !other.is_empty()) else { return false };
    owner
        .filter(|owner| !owner.is_empty())
        .and_then(|owner| database.faction(owner))
        .is_some_and(|faction| faction.list("Enemies").iter().any(|name| name.to_uppercase() == other.to_uppercase()))
}

fn orbit_fleet(galaxy: &mut Galaxy, planet: usize, owner: Option<&str>, slot: Option<u32>) -> usize {
    let index = i64::try_from(planet).unwrap_or(-1);
    galaxy.fleets.push(Fleet { owner: owner.map(str::to_owned), planet: index, dest: -1, slot, ..Fleet::default() });
    galaxy.fleets.len() - 1
}

/// What to embark: the garrison's places (all where none), into a fleet or slot given, or a fresh fleet.
#[derive(Debug, Clone, Default)]
pub struct Embark<'a> {
    pub records: Option<&'a [usize]>,
    pub fleet: Option<usize>,
    pub slot: Option<f64>,
    pub fresh: bool,
}

/// Puts a faction's companies at its planet aboard their transports (`embarkGround`): those chosen, alive, of the
/// owner and with a transport, into the fleet given, else its first in orbit there (in the slot given), else a new one
/// entering orbit. The fleet and, for a new one, its entry; none where the planet is not the owner's, the slot is not
/// 0 to 2, the fleet is not the owner's in orbit there, or there is nothing to embark.
pub fn embark_ground(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, owner): (usize, Option<&str>),
    embark: &Embark<'_>,
) -> Option<(usize, Option<OrbitEntry>)> {
    let at = galaxy.planets.get(planet)?;
    let here = i64::try_from(planet).ok()?;
    if at.owner.as_deref() != owner {
        return None;
    }
    if embark.slot.is_some_and(|slot| slot.fract() != 0.0 || !(0.0..=2.0).contains(&slot)) {
        return None;
    }
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a slot checked whole, 0 to 2")]
    let slot = embark.slot.map(|slot| slot as u32);
    if let Some(fleet) = embark.fleet {
        let fleet = galaxy.fleets.get(fleet)?;
        if fleet.planet != here || fleet.owner.as_deref() != owner || fleet.leg.is_some() {
            return None;
        }
    }
    let troops: Vec<usize> = (0..at.garrison.len())
        .filter(|&place| {
            let unit = &at.garrison[place];
            !unit.dead
                && unit.owner.as_deref() == owner
                && embark.records.is_none_or(|records| records.contains(&place))
                && company_transport(database, carried_company(database, unit)).is_some()
        })
        .collect();
    if troops.is_empty() {
        return None;
    }
    let found = embark.fleet.or_else(|| {
        (!embark.fresh).then(|| {
            galaxy.fleets.iter().position(|fleet| {
                fleet.planet == here
                    && fleet.owner.as_deref() == owner
                    && fleet.leg.is_none()
                    && slot.is_none_or(|slot| fleet.slot.unwrap_or(0) == slot)
            })
        })?
    });
    let (fleet, entry) = match found {
        Some(fleet) => (fleet, None),
        None => {
            let entry = OrbitEntry { planet, owner: owner.unwrap_or_default().to_owned(), units: Vec::new() };
            (orbit_fleet(galaxy, planet, owner, slot), Some(entry))
        }
    };
    let garrison = core::mem::take(&mut galaxy.planets[planet].garrison);
    for (place, mut unit) in garrison.into_iter().enumerate() {
        if troops.contains(&place) {
            unit.carries = carried_company(database, &unit);
            unit.kind = company_transport(database, unit.carries).unwrap_or(unit.kind);
            galaxy.fleets[fleet].units.push(unit);
        } else {
            galaxy.planets[planet].garrison.push(unit);
        }
    }
    Some((fleet, entry))
}

/// Raises a faction's companies at a planet into a new fleet in orbit (`raiseGround`): those alive, of the owner and
/// with a transport. The fleet and its entry; none where there is nothing to raise.
pub fn raise_ground(
    galaxy: &mut Galaxy,
    database: &Database,
    planet: usize,
    owner: Option<&str>,
) -> Option<(usize, OrbitEntry)> {
    let raised = |unit: &GalacticUnit| {
        !unit.dead
            && unit.owner.as_deref() == owner
            && company_transport(database, carried_company(database, unit)).is_some()
    };
    if !galaxy.planets[planet].garrison.iter().any(raised) {
        return None;
    }
    let (mut units, kept): (Vec<GalacticUnit>, Vec<GalacticUnit>) =
        core::mem::take(&mut galaxy.planets[planet].garrison).into_iter().partition(raised);
    galaxy.planets[planet].garrison = kept;
    for unit in &mut units {
        unit.carries = carried_company(database, unit);
        unit.kind = company_transport(database, unit.carries).unwrap_or(unit.kind);
    }
    let owner_name = owner.map(str::to_owned);
    let entry = OrbitEntry { planet, owner: owner_name.clone().unwrap_or_default(), units: units.clone() };
    let index = i64::try_from(planet).unwrap_or(-1);
    galaxy.fleets.push(Fleet { owner: owner_name, units, planet: index, dest: -1, ..Fleet::default() });
    Some((galaxy.fleets.len() - 1, entry))
}

/// Whether a fleet may land at a planet (`canLand`): one in orbit there, not in the background, its own or open to
/// invasion, its surface reachable, carrying a company the planet allows; and, but for a raid, no enemy station there
/// nor an enemy fleet in orbit that is not hidden.
#[must_use]
pub fn can_land(galaxy: &Galaxy, database: &Database, fleet: usize, planet: usize, raid: bool) -> bool {
    let (Some(at), Some(lander)) = (galaxy.planets.get(planet), galaxy.fleets.get(fleet)) else { return false };
    let here = i64::try_from(planet).unwrap_or(-1);
    let owner = lander.owner.as_deref();
    let allowed = |unit: &GalacticUnit| {
        carried_company(database, unit).is_some_and(|company| planet_allows_company(database, at, company))
    };
    let open = !at.background
        && (at.owner.as_deref() == owner || at.invasion_enabled != Some(false))
        && surface_reachable(database, at)
        && lander.planet == here
        && lander.leg.is_none()
        && lander.units.iter().any(allowed);
    if !open || raid {
        return open;
    }
    let station_owner = at.station_owner.as_deref().filter(|name| !name.is_empty()).or(at.owner.as_deref());
    let enemy_station = at.station.is_some() && hostile(database, owner, station_owner);
    let enemy_fleet = galaxy.fleets.iter().enumerate().any(|(place, other)| {
        place != fleet
            && other.planet == here
            && other.leg.is_none()
            && !other.units.is_empty()
            && !hidden(galaxy, database, other)
            && hostile(database, owner, other.owner.as_deref())
    });
    !enemy_station && !enemy_fleet
}

/// Lands a fleet's companies on its owner's planet (`landFriendly`): those chosen (all where none), alive and allowed
/// there, while the garrison has room (Max_Ground_Forces_On_Planet, 10); fleets left empty go. The garrison's places
/// of those landed, for the landing's listener; none where it may not land or the planet is another's.
pub fn land_friendly(
    galaxy: &mut Galaxy,
    database: &Database,
    (fleet, planet): (usize, usize),
    records: Option<&[usize]>,
    raid: bool,
) -> Option<Vec<usize>> {
    if !can_land(galaxy, database, fleet, planet, raid) || galaxy.planets[planet].owner != galaxy.fleets[fleet].owner {
        return None;
    }
    let max = database.constants().num("Max_Ground_Forces_On_Planet").unwrap_or(10.0);
    #[expect(clippy::cast_precision_loss, reason = "a garrison's count")]
    let mut room = js::max(0.0, max - galaxy.planets[planet].garrison.len() as f64);
    let owner = galaxy.fleets[fleet].owner.clone();
    let mut landed = Vec::new();
    let units = core::mem::take(&mut galaxy.fleets[fleet].units);
    for (place, mut unit) in units.into_iter().enumerate() {
        let company = carried_company(database, &unit);
        let at = &galaxy.planets[planet];
        let stays = unit.dead
            || records.is_some_and(|records| !records.contains(&place))
            || company.is_none_or(|company| !planet_allows_company(database, at, company))
            || room <= 0.0;
        if stays {
            galaxy.fleets[fleet].units.push(unit);
            continue;
        }
        unit.kind = company.unwrap_or(unit.kind);
        unit.carries = None;
        unit.owner.clone_from(&owner);
        landed.push(galaxy.planets[planet].garrison.len());
        galaxy.planets[planet].garrison.push(unit);
        room -= 1.0;
    }
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
    (!landed.is_empty()).then_some(landed)
}

/// A company sent to invade, named by its fleet's and its own place (`gid`), its type's name, whether it leads the
/// fleet, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvadingForce {
    pub gid: String,
    pub kind: String,
    pub pathfinder: bool,
    pub unit_name: Option<String>,
}

/// The companies a faction's fleets in orbit at a planet would invade with (`invasionForces`): each one the planet
/// allows.
#[must_use]
pub fn invasion_forces(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    attacker: Option<&str>,
) -> Vec<InvadingForce> {
    let here = i64::try_from(planet).unwrap_or(-1);
    let mut forces = Vec::new();
    for (fleet_place, fleet) in galaxy.fleets.iter().enumerate() {
        if fleet.planet != here || fleet.leg.is_some() || fleet.owner.as_deref() != attacker {
            continue;
        }
        for (unit_place, unit) in fleet.units.iter().enumerate() {
            let Some(company) = carried_company(database, unit) else { continue };
            if !planet_allows_company(database, &galaxy.planets[planet], company) {
                continue;
            }
            forces.push(InvadingForce {
                gid: format!("{fleet_place}:{unit_place}"),
                kind: database.types.at(company).map(|kind| kind.name().to_owned()).unwrap_or_default(),
                pathfinder: unit.pathfinder,
                unit_name: unit.unit_name.clone().flatten().filter(|name| !name.is_empty()),
            });
        }
    }
    forces
}

/// A structure a land battle left: its type's name, owner and place on the map.
pub type StructureLeft = (String, Option<String>, Vec<f64>);

/// A land battle's result: its planet, the attacker and defender, whether the attacker won, the forces that fought
/// and lived (by `gid`, or `g:` and `s:` and a place for the garrison and structures), and the structures it left.
#[derive(Debug, Clone, Default)]
pub struct InvasionResult {
    pub planet: usize,
    pub sides: Option<(String, Option<String>)>,
    pub attacker_won: bool,
    pub participants: Option<Vec<String>>,
    pub alive: Vec<String>,
    pub tactical_structures: Option<Vec<StructureLeft>>,
}

/// What applying a land battle did, in order, for the listeners: fleets entering orbit, companies landed (the
/// garrison's place), the handover, and the defender's evacuation ordered away.
#[derive(Debug, Clone, PartialEq)]
pub enum Invaded {
    Orbit(OrbitEntry),
    Landed(usize),
    Captured(Handover),
    Evacuated(Moved),
}

/// Builds the structures a result left, those of known types.
pub(crate) fn structures(database: &Database, given: &[StructureLeft]) -> Vec<TacticalStructure> {
    given
        .iter()
        .filter_map(|(name, owner, position)| {
            let kind = database.object_type(name)?.place();
            Some(TacticalStructure { kind, owner: owner.clone(), position: position.clone() })
        })
        .collect()
}
