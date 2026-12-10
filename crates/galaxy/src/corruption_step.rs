//! Corruption's step (`galacticcorruption.js`'s `stepCorruption`, `complete`, `changed`, `setCorruptionNow` and
//! `revolt`): work completing, what a change pays and unlocks, and a planet revolting when corrupt militia leave.

use xml::{CampaignData, Database};

use crate::battles::Battles;
use crate::corruption::{abort, beneficiary, choices_of, corruption_of, same};
use crate::economy::adjust_credits;
use crate::forces::OrbitEntry;
use crate::invasion::raise_ground;
use crate::politics::{Handover, change_controller};
use crate::record::{GalacticUnit, Galaxy};

/// A planet's corruption changed: from what to what, and, where corrupt militia left (4 to none), its revolt.
#[derive(Debug, Clone, PartialEq)]
pub struct CorruptionChanged {
    pub planet: usize,
    pub old: i32,
    pub next: i32,
    pub revolt: Option<Revolt>,
}

/// A planet that revolted to the neutral faction: its owner before, the fleets its other factions' companies rose
/// into, the factions whose fleets retreated, and the handover.
#[derive(Debug, Clone, PartialEq)]
pub struct Revolt {
    pub old: Option<String>,
    pub raised: Vec<(usize, OrbitEntry)>,
    pub retreated: Vec<Option<String>>,
    pub handover: Handover,
}

/// Completes the work due on each planet (`stepCorruption`), a moment early.
pub fn step_corruption(galaxy: &mut Galaxy, data: (&Database, &CampaignData)) -> Vec<CorruptionChanged> {
    let mut done = Vec::new();
    for planet in 0..galaxy.planets.len() {
        let at = &galaxy.planets[planet];
        if at.corruption_work.is_some() && galaxy.time + 1e-7 >= at.corruption_end {
            done.push(complete(galaxy, data, planet));
        }
    }
    done
}

/// Work complete (`complete`): the planet takes what it was to be, and the change follows.
fn complete(galaxy: &mut Galaxy, data: (&Database, &CampaignData), planet: usize) -> CorruptionChanged {
    let time = galaxy.time;
    let at = &mut galaxy.planets[planet];
    let old = corruption_of(at);
    let next = at.corruption_pending.unwrap_or(-1);
    at.current_corruption = Some(next);
    at.corruption_last = time;
    abort(at);
    changed(galaxy, data, (planet, next, old))
}

/// Sets a planet's corruption at once, stopping work (`setCorruptionNow`); a change follows where it differs.
pub fn set_corruption_now(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    planet: usize,
    kind: i32,
) -> Option<CorruptionChanged> {
    let at = &mut galaxy.planets[planet];
    let old = corruption_of(at);
    abort(at);
    at.current_corruption = Some(kind);
    (old != kind).then(|| changed(galaxy, data, (planet, kind, old)))
}

/// What a change does (`changed`): the side that gains from corruption loses the unit the old kind unlocked, and is
/// paid the new kind's bonus and unlocks its unit, one that costs; corrupt militia leaving starts a revolt.
fn changed(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    (planet, next, old): (usize, i32, i32),
) -> CorruptionChanged {
    let database = data.0;
    let offers =
        database.types.at(galaxy.planets[planet].kind).map(|kind| choices_of(database, &kind)).unwrap_or_default();
    if let Some(gainer) = beneficiary(galaxy, database) {
        let unlocked = |choice: Option<&crate::corruption::CorruptionChoice>| {
            choice.and_then(|choice| database.object_type(&choice.unlock))
        };
        if old != -1
            && let Some(unit) = unlocked(offers.iter().find(|choice| choice.kind == old))
        {
            galaxy.players[gainer].unlocked_types.retain(|name| !same(Some(name), Some(unit.name())));
        }
        if let Some(choice) = (next != -1).then(|| offers.iter().find(|choice| choice.kind == next)).flatten() {
            let faction = galaxy.players[gainer].faction.clone();
            if choice.bonus > 0.0 {
                adjust_credits(galaxy, database, &faction, choice.bonus);
            }
            if let Some(unit) = unlocked(Some(choice))
                && unit.num("Build_Cost_Credits").unwrap_or(0.0) > 0.0
            {
                let list = &mut galaxy.players[gainer].unlocked_types;
                if !list.iter().any(|name| same(Some(name), Some(unit.name()))) {
                    list.push(unit.name().to_owned());
                }
            }
        }
    }
    let revolt = (old == 4 && next == -1).then(|| revolt(galaxy, data, planet)).flatten();
    CorruptionChanged { planet, old, next, revolt }
}

/// A planet revolts to the neutral faction (`revolt`), where there is one: other factions' companies there rise into
/// orbit and their fleets retreat; their garrison, structures and station go; the neutral faction takes it.
fn revolt(galaxy: &mut Galaxy, data: (&Database, &CampaignData), planet: usize) -> Option<Revolt> {
    let database = data.0;
    let neutral = database.factions.iter().find(|faction| faction.bool("Is_Neutral") == Some(true))?.name().to_owned();
    let old = galaxy.planets[planet].owner.clone();
    let mut owners: Vec<Option<String>> = Vec::new();
    for unit in &galaxy.planets[planet].garrison {
        if !unit.dead && unit.owner.as_deref() != Some(neutral.as_str()) && !owners.contains(&unit.owner) {
            owners.push(unit.owner.clone());
        }
    }
    let raised = owners.iter().filter_map(|owner| raise_ground(galaxy, database, planet, owner.as_deref())).collect();
    let here = i64::try_from(planet).unwrap_or(-1);
    let mut retreated: Vec<Option<String>> = Vec::new();
    for fleet in &galaxy.fleets {
        if fleet.planet == here
            && fleet.leg.is_none()
            && fleet.owner.as_deref() != Some(neutral.as_str())
            && !retreated.contains(&fleet.owner)
        {
            retreated.push(fleet.owner.clone());
        }
    }
    for owner in &retreated {
        Battles::retreat(galaxy, data, planet, owner.as_deref());
    }
    let keep = |unit: &GalacticUnit| unit.owner.as_deref() == Some(neutral.as_str());
    let at = &mut galaxy.planets[planet];
    at.garrison.retain(keep);
    at.ground_structures.retain(keep);
    at.orbital_structures.retain(keep);
    if at.station.is_some() {
        at.station = None;
        at.station_owner = None;
        at.space_level = 0.0;
    }
    let handover = change_controller(galaxy, database, planet, &neutral, true);
    Some(Revolt { old, raised, retreated, handover })
}
