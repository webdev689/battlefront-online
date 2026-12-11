//! The battles' step (`GalacticBattles`'s `engage` and `update`): battles begun, and each planet looked at for pairs
//! of factions to fight.

use std::collections::VecDeque;

use xml::Database;

use crate::battles::{BattleTurn, Battles, Engagement, TurnState, key, land_forces, land_records, raiding};
use crate::record::Galaxy;
use crate::relation::{conflict_at, hidden};

impl Battles {
    /// Begins a battle that waits for a player (`engage`), unless the turn is busy or none may wait: the companies the
    /// ids name are found, and a landing sends those that lead and then the rest. Whether it began.
    pub fn engage(
        galaxy: &mut Galaxy,
        database: &Database,
        (turn, state): (&mut dyn BattleTurn, TurnState),
        mut engagement: Engagement,
    ) -> bool {
        if state.busy || !state.pending {
            return false;
        }
        if engagement.records.is_none()
            && let Some(ids) = &engagement.invasion_ids
        {
            let found = land_records(galaxy, ids);
            engagement.records = Some(galaxy.hold_all(&found));
        }
        if engagement.land
            && engagement.leads.is_none()
            && let Some(leads) = engagement.records.take()
        {
            let attacker = engagement.attacker.as_deref();
            let sent = land_forces(galaxy, database, (engagement.planet, attacker), &galaxy.held_places(&leads));
            engagement.records = Some(galaxy.hold_all(&sent));
            engagement.leads = Some(leads);
            engagement.invasion_ids = None;
        }
        turn.begin(galaxy, engagement)
    }

    /// Steps the turn's battles (`update`), unless paused or a battle is under way: a battle a load waits on begins again
    /// where it may; raids end unless the turn is busy; then each planet to look at is, its arrivals first: the first
    /// fleet in orbit, not raiding or hidden, that meets an enemy fights the faction it would, each pair once. A pair
    /// with a human waits for the player, and the rest wait for the next step; any other is fought at once.
    pub fn update(galaxy: &mut Galaxy, database: &Database, (turn, state): (&mut dyn BattleTurn, TurnState)) {
        if state.paused || state.battle {
            return;
        }
        if !state.busy
            && let Some(request) = turn.battles().resume.take()
        {
            let ids = (!request.ids.is_empty()).then(|| request.ids.clone());
            if !request.land || ids.is_some() {
                turn.battles().dirty.shift_remove(&request.planet);
                let engagement = Engagement {
                    planet: request.planet,
                    attacker: request.attacker.clone(),
                    defender: request.defender.clone(),
                    land: request.land,
                    raid: request.raid,
                    invasion_ids: ids,
                    ..Engagement::default()
                };
                if Self::engage(galaxy, database, (&mut *turn, state), engagement) {
                    turn.battles().attackers.shift_remove(&request.planet);
                    return;
                }
                turn.battles().dirty.insert(request.planet);
            }
        }
        if !state.busy {
            for unit in galaxy.fleets.iter_mut().flat_map(|fleet| fleet.units.iter_mut()) {
                unit.raiding = false;
            }
        }
        let planets: Vec<usize> = turn.battles().dirty.iter().copied().collect();
        for planet in planets {
            turn.battles().dirty.shift_remove(&planet);
            if planet >= galaxy.planets.len() {
                continue;
            }
            let mut owners: VecDeque<Option<String>> =
                turn.battles().attackers.shift_remove(&planet).unwrap_or_default().into();
            let mut fought: Vec<String> = Vec::new();
            loop {
                let preferred = owners.pop_front();
                let Some(pair) = next_pair(galaxy, database, planet, preferred.as_ref(), &mut fought) else { break };
                let (attacker, defender) = (pair.0.as_deref(), Some(pair.1.as_str()));
                if turn.is_human(attacker) || turn.is_human(defender) {
                    let engagement = Engagement {
                        planet,
                        attacker: pair.0.clone(),
                        defender: Some(pair.1.clone()),
                        ..Engagement::default()
                    };
                    if !Self::engage(galaxy, database, (&mut *turn, state), engagement) {
                        turn.battles().dirty.insert(planet);
                        if let Some(preferred) =
                            preferred.filter(|owner| owner.as_deref().is_some_and(|name| !name.is_empty()))
                        {
                            let mut again = vec![preferred];
                            again.extend(owners);
                            turn.battles().attackers.insert(planet, again);
                        }
                    }
                    return;
                }
                turn.space(galaxy, planet, attacker, defender);
            }
        }
    }
}

/// The next pair to fight at a planet, the preferred faction's fleets first: the first fleet not raiding or hidden
/// that meets an enemy, and the faction it fights, a pair not fought yet.
fn next_pair(
    galaxy: &Galaxy,
    database: &Database,
    planet: usize,
    preferred: Option<&Option<String>>,
    fought: &mut Vec<String>,
) -> Option<(Option<String>, String)> {
    let here = i64::try_from(planet).ok()?;
    let orbit: Vec<usize> = (0..galaxy.fleets.len())
        .filter(|&place| {
            let fleet = &galaxy.fleets[place];
            fleet.planet == here && fleet.leg.is_none() && !fleet.units.is_empty()
        })
        .collect();
    let preferred = preferred.filter(|owner| owner.as_deref().is_some_and(|name| !name.is_empty()));
    let fleets: Vec<usize> = match preferred {
        Some(owner) => {
            let (first, rest): (Vec<usize>, Vec<usize>) =
                orbit.into_iter().partition(|&place| galaxy.fleets[place].owner == *owner);
            first.into_iter().chain(rest).collect()
        }
        None => orbit,
    };
    for place in fleets {
        let fleet = &galaxy.fleets[place];
        if raiding(fleet) || hidden(galaxy, database, fleet) {
            continue;
        }
        let owner = fleet.owner.as_deref();
        if !conflict_at(galaxy, database, planet, owner, Some(place)) {
            continue;
        }
        let skip = |other: &crate::record::Fleet| raiding(other);
        let Some(defender) = crate::battles::defender_of(galaxy, database, (planet, owner), &skip) else { continue };
        let mut paired = [key(owner), key(Some(&defender))];
        paired.sort();
        let paired = paired.join("|");
        if !fought.contains(&paired) {
            fought.push(paired);
            return Some((fleet.owner.clone(), defender));
        }
    }
    None
}
