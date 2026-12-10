//! Changing a galactic unit's owner where it is (`galacticowner.js`), as a story reward or script does: a ship keeps
//! its place in its fleet, which keeps its owner, so a fleet can hold ships of another owner.

use crate::record::{Fleet, GalacticUnit, Galaxy, UnitPlace, given, key};

/// The fleet a unit is in, by its place among the fleets (`fleetOf`).
#[must_use]
pub fn fleet_of(place: UnitPlace) -> Option<usize> {
    match place {
        UnitPlace::Fleet { fleet, .. } => Some(fleet),
        _ => None,
    }
}

/// Gives a unit to a faction (`changeGalacticOwner`): in a fleet of that faction it takes the fleet's owner again,
/// else it keeps the faction as its own. The fleet it is in, if any. The AI's plans, which the reference also
/// refreshes here, come with the AI.
pub fn change_galactic_owner(galaxy: &mut Galaxy, place: UnitPlace, faction: Option<&str>) -> Option<usize> {
    let fleet = fleet_of(place);
    let same = fleet.is_some_and(|fleet| key(galaxy.fleets[fleet].owner.as_deref()) == key(faction));
    galaxy.unit_mut(place).owner = if same { None } else { faction.map(str::to_owned) };
    fleet
}

/// A ship's owner: its own, where a script gave it one, else its fleet's (`shipOwner`).
#[must_use]
pub fn ship_owner<'a>(ship: &'a GalacticUnit, fleet: &'a Fleet) -> Option<&'a str> {
    given(ship.owner.as_deref()).or(fleet.owner.as_deref())
}
