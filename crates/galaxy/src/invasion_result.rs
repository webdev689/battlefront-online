//! A land battle's result applied to its planet (`invasion.js`'s `applyInvasionResult`).

use xml::{CampaignData, Database};

use crate::bribe::retreat_destination;
use crate::corruption::owner_changed;
use crate::forces::OrbitEntry;
use crate::invasion::{Invaded, InvasionResult, carried_company, company_transport, structures};
use crate::movement::{MoveHooks, MoveOrder, order_move};
use crate::politics::change_controller;
use crate::record::{Fleet, GalacticUnit, Galaxy};

/// Applies a land battle's result (`applyInvasionResult`), unless its planet, sides or forces are missing. No unit is
/// raiding after. The attacker's companies that fought and died are gone; where it won, those that lived come down.
/// The garrison and structures keep, where the attacker won, only its own, else all but the defender's dead. Where the
/// attacker won, the defender's companies that lived and have a transport take off and are ordered, free, to where it
/// would retreat; the planet changes hands, with corruption following; those that came down join the garrison while
/// it has room (Max_Ground_Forces_On_Planet, 10), the rest wait in orbit; another's station and orbital structures
/// go. The planet keeps the structures the battle left, those of its owner. What it did, in order.
pub fn apply_invasion_result(
    galaxy: &mut Galaxy,
    data: (&Database, &CampaignData),
    result: &InvasionResult,
    hooks: &MoveHooks<'_>,
) -> Vec<Invaded> {
    let database = data.0;
    let planet = result.planet;
    let (Some((attacker, defender)), Some(participants)) = (&result.sides, &result.participants) else {
        return Vec::new();
    };
    if planet >= galaxy.planets.len() {
        return Vec::new();
    }
    let here = i64::try_from(planet).unwrap_or(-1);
    let (attacker, defender) = (attacker.as_str(), defender.as_deref());
    let alive = |id: &str| result.alive.iter().any(|living| living == id);
    for unit in galaxy.fleets.iter_mut().flat_map(|fleet| fleet.units.iter_mut()) {
        unit.raiding = false;
    }
    let won = result.attacker_won;
    let mut done = Vec::new();
    let mut landed = Vec::new();
    for (fleet_place, fleet) in galaxy.fleets.iter_mut().enumerate() {
        if fleet.planet != here || fleet.leg.is_some() || fleet.owner.as_deref() != Some(attacker) {
            continue;
        }
        let units = core::mem::take(&mut fleet.units);
        for (unit_place, mut unit) in units.into_iter().enumerate() {
            let id = format!("{fleet_place}:{unit_place}");
            if !participants.contains(&id) {
                fleet.units.push(unit);
            } else if !alive(&id) {
                unit.dead = true;
            } else if won {
                unit.kind = carried_company(database, &unit).unwrap_or(unit.kind);
                unit.carries = None;
                unit.owner = Some(attacker.to_owned());
                landed.push(unit);
            } else {
                fleet.units.push(unit);
            }
        }
    }
    galaxy.fleets.retain(|fleet| !fleet.units.is_empty());
    let garrison = core::mem::take(&mut galaxy.planets[planet].garrison);
    let mut evacuees = Vec::new();
    let mut staying = Vec::new();
    for (place, unit) in garrison.into_iter().enumerate() {
        let leaves = won
            && unit.owner.as_deref() == defender
            && !unit.dead
            && alive(&format!("g:{place}"))
            && company_transport(database, Some(unit.kind)).is_some();
        if leaves { evacuees.push(unit) } else { staying.push((place, unit)) }
    }
    if !evacuees.is_empty() {
        for unit in &mut evacuees {
            unit.carries = Some(unit.kind);
            unit.kind = company_transport(database, Some(unit.kind)).unwrap_or(unit.kind);
        }
        done.push(Invaded::Orbit(OrbitEntry {
            planet,
            owner: defender.unwrap_or_default().to_owned(),
            units: evacuees.clone(),
        }));
        let fleet =
            Fleet { owner: defender.map(str::to_owned), planet: here, units: evacuees, dest: -1, ..Fleet::default() };
        galaxy.fleets.push(fleet);
        let fleet = galaxy.fleets.len() - 1;
        let to = retreat_destination(galaxy, database, planet, defender, true, false);
        if to != planet {
            let order = MoveOrder { free: true, ..MoveOrder::default() };
            done.push(Invaded::Evacuated(order_move(galaxy, data, (fleet, to), None, (Some(0), &order), hooks)));
        }
    }
    let keeps = |unit: &mut GalacticUnit, id: String| {
        let keep =
            if won { unit.owner.as_deref() == Some(attacker) } else { unit.owner.as_deref() != defender || alive(&id) };
        if !keep {
            unit.dead = true;
        }
        keep
    };
    let at = &mut galaxy.planets[planet];
    at.garrison = staying
        .into_iter()
        .filter_map(|(place, mut unit)| keeps(&mut unit, format!("g:{place}")).then_some(unit))
        .collect();
    let ground = core::mem::take(&mut at.ground_structures);
    at.ground_structures = ground
        .into_iter()
        .enumerate()
        .filter_map(|(place, mut unit)| keeps(&mut unit, format!("s:{place}")).then_some(unit))
        .collect();
    if won {
        captured(galaxy, database, (planet, attacker), landed, &mut done);
    }
    let at = &mut galaxy.planets[planet];
    if let Some(given) = &result.tactical_structures {
        at.tactical_structures = structures(database, given);
    }
    let owner = at.owner.clone();
    at.tactical_structures.retain(|structure| structure.owner == owner);
    done
}

/// The planet taken: it changes hands, with corruption following; the companies that came down join the garrison
/// while it has room, the rest wait in orbit; another's station and orbital structures go.
fn captured(
    galaxy: &mut Galaxy,
    database: &Database,
    (planet, attacker): (usize, &str),
    landed: Vec<GalacticUnit>,
    done: &mut Vec<Invaded>,
) {
    let here = i64::try_from(planet).unwrap_or(-1);
    let old = galaxy.planets[planet].owner.clone();
    done.push(Invaded::Captured(change_controller(galaxy, database, planet, attacker, true)));
    let time = galaxy.time;
    owner_changed(database, &mut galaxy.planets[planet], (old.as_deref(), Some(attacker)), time);
    let capacity = database.constants().num("Max_Ground_Forces_On_Planet").unwrap_or(10.0);
    for mut unit in landed {
        #[expect(clippy::cast_precision_loss, reason = "a garrison's count")]
        let count = galaxy.planets[planet].garrison.len() as f64;
        if count < capacity {
            done.push(Invaded::Landed(galaxy.planets[planet].garrison.len()));
            galaxy.planets[planet].garrison.push(unit);
            continue;
        }
        let found = galaxy
            .fleets
            .iter()
            .position(|fleet| fleet.planet == here && fleet.leg.is_none() && fleet.owner.as_deref() == Some(attacker));
        let fleet = found.unwrap_or_else(|| {
            galaxy.fleets.push(Fleet { owner: Some(attacker.to_owned()), planet: here, dest: -1, ..Fleet::default() });
            galaxy.fleets.len() - 1
        });
        unit.carries = Some(unit.kind);
        unit.kind = company_transport(database, Some(unit.kind)).unwrap_or(unit.kind);
        galaxy.fleets[fleet].units.push(unit.clone());
        done.push(Invaded::Orbit(OrbitEntry { planet, owner: attacker.to_owned(), units: vec![unit] }));
    }
    let at = &mut galaxy.planets[planet];
    let station_owner = at.station_owner.clone().filter(|name| !name.is_empty()).or(old);
    if at.station.is_some() && station_owner.as_deref() != Some(attacker) {
        at.station = None;
        at.space_level = 0.0;
        at.station_owner = None;
    }
    for unit in &mut at.orbital_structures {
        if unit.owner.as_deref() != Some(attacker) {
            unit.dead = true;
        }
    }
    at.orbital_structures.retain(|unit| unit.owner.as_deref() == Some(attacker));
}
