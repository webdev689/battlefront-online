//! Who a viewer sees in orbit (`orbitpanes.js`'s `fleetStealthed`, `orbitController` and `fleetsVisibleAt`): whether
//! a fleet is stealthed, who holds a planet's orbit, and whether a viewer may see the fleets there. Grouping fleets
//! into the orbit's panes is the client's.

use xml::Database;

use crate::fog::intelligence;
use crate::record::{Fleet, Galaxy, given};
use crate::relation::{ALLIED, relation};
use crate::stealth::strategic_stealth;

/// Whether a fleet with units is stealthed, every unit dead or stealthed for its owner (`fleetStealthed`).
#[must_use]
pub fn fleet_stealthed(galaxy: &Galaxy, database: &Database, fleet: &Fleet) -> bool {
    !fleet.units.is_empty()
        && fleet.units.iter().all(|unit| unit.dead || strategic_stealth(galaxy, database, unit, fleet.owner.as_deref()))
}

/// The owner of a planet's station standing at a level above 0: the station's, else the planet's.
fn station_holder(galaxy: &Galaxy, planet: usize) -> Option<Option<&str>> {
    let at = &galaxy.planets[planet];
    (at.station.is_some() && at.space_level > 0.0).then(|| given(at.station_owner.as_deref()).or(at.owner.as_deref()))
}

/// Who holds a planet's orbit among the fleets given (`orbitController`): its station's holder, where one stands at a
/// level above 0; else the owner of the first fleet with units not stealthed, else of the first with units.
#[must_use]
pub fn orbit_controller<'g>(
    galaxy: &'g Galaxy,
    database: &Database,
    planet: usize,
    fleets: &[usize],
) -> Option<&'g str> {
    if let Some(holder) = station_holder(galaxy, planet) {
        return holder;
    }
    let here: Vec<&Fleet> =
        fleets.iter().map(|&fleet| &galaxy.fleets[fleet]).filter(|fleet| !fleet.units.is_empty()).collect();
    let shown = here.iter().find(|fleet| !fleet_stealthed(galaxy, database, fleet)).or_else(|| here.first());
    shown.and_then(|fleet| fleet.owner.as_deref())
}

/// Whether a viewer may see the fleets given at a planet (`fleetsVisibleAt`): where it sees the fleets' overlay
/// there; else not where the planet's starbase hides them and its station's holder is not the viewer's ally; else
/// where one of them holds a unit alive of the Super category, or carrying one.
#[must_use]
pub fn fleets_visible_at(
    galaxy: &Galaxy,
    database: &Database,
    (planet, viewer): (usize, &str),
    fleets: &[usize],
) -> bool {
    let at = &galaxy.planets[planet];
    if intelligence(galaxy, at.index).is_some_and(|intel| intel.fleet_overlay) {
        return true;
    }
    let hides = database.types.at(at.kind).is_some_and(|kind| kind.bool("Planet_Starbase_Stealth") == Some(true));
    if hides
        && let Some(Some(holder)) = station_holder(galaxy, planet).filter(|holder| given(*holder).is_some())
        && relation(galaxy, database, Some(viewer), Some(holder)) != Some(ALLIED)
    {
        return false;
    }
    let category_super = |kind: usize| {
        database
            .types
            .at(kind)
            .is_some_and(|object| object.list("CategoryMask").iter().any(|mask| mask.eq_ignore_ascii_case("super")))
    };
    fleets
        .iter()
        .flat_map(|&fleet| &galaxy.fleets[fleet].units)
        .any(|unit| !unit.dead && category_super(unit.carries.unwrap_or(unit.kind)))
}
