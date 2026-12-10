//! Corruption's start and end as a planet changes hands (`galacticcorruption.js`'s `startCorruption`, `startRemoval`,
//! `ownerChanged` and `clearSiphon`); the rest of corruption comes with the galactic abilities.

use xml::Database;

use crate::economy::benefits;
use crate::record::{CorruptionWork, Planet};

/// The corruption a planet holds: -1 where none (`corruptionOf`).
fn corruption_of(planet: &Planet) -> i32 {
    planet.current_corruption.unwrap_or(-1)
}

fn work(planet: &mut Planet, kind: CorruptionWork, pending: i32, (time, seconds): (f64, f64)) {
    planet.corruption_work = Some(kind);
    planet.corruption_pending = Some(pending);
    planet.corruption_start = time;
    planet.corruption_end = time + if seconds > 0.0 { seconds } else { 0.1 };
}

/// Starts corrupting a planet with a kind of corruption, 0 to 7, over some seconds (at least a tenth), unless work is
/// under way or it is corrupted (`startCorruption`). Whether it started.
pub fn start_corruption(planet: &mut Planet, kind: i32, time: f64, seconds: f64) -> bool {
    if planet.corruption_work.is_some() || corruption_of(planet) != -1 || !(0..=7).contains(&kind) {
        return false;
    }
    work(planet, CorruptionWork::Corrupt, kind, (time, seconds));
    true
}

/// Starts removing a planet's corruption over some seconds (at least a tenth), unless work is under way or it is not
/// corrupted (`startRemoval`). Whether it started.
pub fn start_removal(planet: &mut Planet, time: f64, seconds: f64) -> bool {
    if planet.corruption_work.is_some() || corruption_of(planet) == -1 {
        return false;
    }
    work(planet, CorruptionWork::Remove, -1, (time, seconds));
    true
}

/// Stops the work under way (`abort`).
fn abort(planet: &mut Planet) {
    planet.corruption_work = None;
    planet.corruption_pending = Some(-1);
    planet.corruption_end = 0.0;
}

/// Clears what is siphoned from a planet (`clearSiphon`); the reference's owner of -1 is none.
pub fn clear_siphon(planet: &mut Planet) {
    planet.credit_siphon_owner = None;
    planet.credit_siphon_pct = Some(0.0);
    planet.credit_siphon_end = 0.0;
    planet.credit_siphon_amount = 0.0;
    planet.credit_siphon_type = None;
}

/// A planet changed hands (`ownerChanged`): one that gains from corruption starts corrupting it with racketeering
/// (3) over 10 seconds unless that is under way, ending other work; one that loses by taking it from such a side ends
/// the work and starts removing its corruption over 10 seconds. A siphon the new owner held ends.
pub fn owner_changed(database: &Database, planet: &mut Planet, (old, new): (Option<&str>, Option<&str>), time: f64) {
    let (gain, loss) = (benefits(database, new), benefits(database, old));
    if gain && !loss {
        if planet.corruption_work == Some(CorruptionWork::Corrupt) {
            return;
        }
        abort(planet);
        if corruption_of(planet) == -1 {
            start_corruption(planet, 3, time, 10.0);
        }
    } else if !gain && loss {
        abort(planet);
        if corruption_of(planet) != -1 {
            start_removal(planet, time, 10.0);
        }
    }
    let key = |name: Option<&str>| name.unwrap_or_default().trim().to_uppercase();
    if planet.credit_siphon_owner.as_deref().is_some_and(|owner| !owner.is_empty() && key(Some(owner)) == key(new)) {
        clear_siphon(planet);
    }
}
