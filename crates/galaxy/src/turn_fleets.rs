//! The turn's tidying of fleets (`galactic.js`'s `mergeFleets` and `sweepEmptyFleets`): fleets of one owner in one
//! orbit slot become one, and empty fleets in orbit go. Their views are the client's.

use crate::record::{Fleet, Galaxy};

/// An orbit slot a fleet holds: its planet, owner as written, and slot.
type Slot = (i64, Option<String>, u32);

/// Merges the fleets in orbit, not in a jump, of one owner as written in one slot (0 where none) at a planet
/// (`mergeFleets`): each into the first such, its units after the first's, in order.
pub fn merge_fleets(galaxy: &mut Galaxy) {
    let mut first: Vec<(Slot, usize)> = Vec::new();
    let fleets = core::mem::take(&mut galaxy.fleets);
    let mut out: Vec<Fleet> = Vec::with_capacity(fleets.len());
    for fleet in fleets {
        let id = (fleet.planet >= 0 && fleet.leg.is_none())
            .then(|| (fleet.planet, fleet.owner.clone(), fleet.slot.unwrap_or(0)));
        match id.as_ref().and_then(|id| first.iter().find(|(held, _)| held == id)) {
            Some(&(_, into)) => out[into].units.extend(fleet.units),
            None => {
                if let Some(id) = id {
                    first.push((id, out.len()));
                }
                out.push(fleet);
            }
        }
    }
    galaxy.fleets = out;
}

/// Drops the empty fleets in orbit, not in a jump (`sweepEmptyFleets`).
pub fn sweep_empty_fleets(galaxy: &mut Galaxy) {
    galaxy.fleets.retain(|fleet| fleet.leg.is_some() || fleet.planet < 0 || !fleet.units.is_empty());
}
