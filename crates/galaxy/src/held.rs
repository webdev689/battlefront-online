//! Units a battle waiting holds (`galacticbattles.js`'s `engage` keeps the records themselves in its options): each is
//! marked as it is held, and found by its mark wherever fleets merged, swept or moved it to while the battle waited.

use crate::record::{Galaxy, UnitPlace};

/// A unit held, by its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held(u64);

impl Galaxy {
    /// Holds the unit at a place: its mark, given one where it has none.
    ///
    /// # Panics
    /// Where nothing is at the place.
    pub fn hold(&mut self, place: UnitPlace) -> Held {
        let next = &mut self.next_held;
        let unit = match place {
            UnitPlace::Fleet { fleet, unit } => &mut self.fleets[fleet].units[unit],
            UnitPlace::Garrison { planet, unit } => &mut self.planets[planet].garrison[unit],
            UnitPlace::GroundStructure { planet, unit } => &mut self.planets[planet].ground_structures[unit],
            UnitPlace::OrbitalStructure { planet, unit } => &mut self.planets[planet].orbital_structures[unit],
        };
        Held(*unit.held.get_or_insert_with(|| {
            *next += 1;
            *next
        }))
    }

    /// Holds the units at the places given, in order.
    pub fn hold_all(&mut self, places: &[UnitPlace]) -> Vec<Held> {
        places.iter().map(|&place| self.hold(place)).collect()
    }

    /// Where a unit held is now: in a fleet, else on a planet; none where it has left the galaxy.
    #[must_use]
    pub fn held(&self, held: Held) -> Option<UnitPlace> {
        let marked = |unit: &crate::record::GalacticUnit| unit.held == Some(held.0);
        for (fleet, at) in self.fleets.iter().enumerate() {
            if let Some(unit) = at.units.iter().position(marked) {
                return Some(UnitPlace::Fleet { fleet, unit });
            }
        }
        for (planet, at) in self.planets.iter().enumerate() {
            if let Some(unit) = at.garrison.iter().position(marked) {
                return Some(UnitPlace::Garrison { planet, unit });
            }
            if let Some(unit) = at.ground_structures.iter().position(marked) {
                return Some(UnitPlace::GroundStructure { planet, unit });
            }
            if let Some(unit) = at.orbital_structures.iter().position(marked) {
                return Some(UnitPlace::OrbitalStructure { planet, unit });
            }
        }
        None
    }

    /// Where the units held are now, in order, those still in the galaxy.
    #[must_use]
    pub fn held_places(&self, held: &[Held]) -> Vec<UnitPlace> {
        held.iter().filter_map(|&unit| self.held(unit)).collect()
    }
}
