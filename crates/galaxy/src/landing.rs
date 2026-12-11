//! Landing companies on a planet as the game does it (`galactic.js`'s `land`, `computerRaid`, `raidLanding`, and
//! `applyResult` for a planet nobody defends): on the lander's own planet they join the garrison; on another's they
//! take it at once where nobody defends it, else a land battle begins or, for the computer, is fought out.

use xml::{CampaignData, Database};

use crate::battles::Engagement;
use crate::battles_fight::Fought;
use crate::game::Game;
use crate::invasion::{Invaded, InvasionResult, can_land, invasion_forces, land_friendly};
use crate::invasion_result::apply_invasion_result;
use crate::movement::MoveHooks;
use crate::record::{Galaxy, UnitPlace};
use crate::turn::{Sides, Told, TurnHooks};
use crate::turn_fleets::merge_fleets;

type Data<'a> = (&'a Database, &'a CampaignData);

/// A company's fleet and place in it, from its id (`gid`, `fleet:unit`).
fn gid_place(gid: &str) -> Option<(usize, usize)> {
    let (fleet, unit) = gid.split_once(':')?;
    Some((fleet.parse().ok()?, unit.parse().ok()?))
}

/// The places in a fleet of the units with the ids given.
fn chosen_in(galaxy: &Galaxy, fleet: usize, units: &[u32]) -> Vec<usize> {
    let listed = |id: Option<u32>| id.is_some_and(|id| units.contains(&id));
    galaxy.fleets[fleet].units.iter().enumerate().filter(|(_, unit)| listed(unit.id)).map(|(place, _)| place).collect()
}

/// The places among the fleets of the units with the ids given, in the order given.
fn places_of(galaxy: &Galaxy, units: &[u32]) -> Vec<UnitPlace> {
    units
        .iter()
        .filter_map(|&id| {
            galaxy.fleets.iter().enumerate().find_map(|(fleet, at)| {
                let unit = at.units.iter().position(|unit| unit.id == Some(id))?;
                Some(UnitPlace::Fleet { fleet, unit })
            })
        })
        .collect()
}

impl Game {
    /// Tells what fighting or landing at a planet told, as the turn does.
    pub(crate) fn tell_at(
        &mut self,
        data: Data<'_>,
        hooks: &dyn TurnHooks,
        (planet, sides): (usize, Sides),
        events: Vec<Fought>,
    ) {
        let (galaxy, mut turn) = self.turn(data, hooks);
        turn.tell(galaxy, (planet, sides, false), events);
    }

    /// Lands a fleet's companies, those at the places given (all where none), as the turn's faction (`land`): not
    /// while busy, nor a fleet not the turn's faction's, nor one that may not land. Only companies the planet allows
    /// land. On another's planet the story may bounce them; nobody defending it, it is taken at once; else, where it
    /// has a land map, a land battle begins. On the fleet's own planet they join the garrison. Whether they landed.
    pub fn land(
        &mut self,
        data: Data<'_>,
        hooks: &dyn TurnHooks,
        (fleet, planet): (usize, usize),
        records: Option<&[usize]>,
        raid: bool,
    ) -> bool {
        let database = data.0;
        let Some(lander) = self.galaxy.fleets.get(fleet) else { return false };
        if self.busy() || lander.owner != self.me || !can_land(&self.galaxy, database, fleet, planet, raid) {
            return false;
        }
        let Some(owner) = lander.owner.clone() else { return false };
        let chosen = |unit: usize| records.is_none_or(|records| records.contains(&unit));
        let troops: Vec<String> = invasion_forces(&self.galaxy, database, planet, Some(&owner))
            .into_iter()
            .filter(|force| gid_place(&force.gid).is_some_and(|(at, unit)| at == fleet && chosen(unit)))
            .map(|force| force.gid)
            .collect();
        if troops.is_empty() {
            return false;
        }
        let at = &self.galaxy.planets[planet];
        let former = at.owner.clone();
        if former.as_deref() != Some(owner.as_str()) {
            if hooks.invasion_bounced(planet) {
                return false;
            }
            if at.garrison.is_empty() && at.ground_structures.is_empty() {
                self.apply_landing(data, hooks, planet, (owner, former), troops);
                return true;
            }
            let map = database.types.at(at.kind).map(|kind| kind.str("Land_Tactical_Map").trim().to_owned());
            if map.is_none_or(|map| map.is_empty()) {
                return false;
            }
            let engagement = Engagement {
                planet,
                attacker: Some(owner),
                defender: former,
                land: true,
                raid,
                invasion_ids: Some(troops),
                ..Engagement::default()
            };
            self.engage(data, hooks, engagement);
            return true;
        }
        let Some(landed) = land_friendly(&mut self.galaxy, database, (fleet, planet), records, raid) else {
            return false;
        };
        let events = landed.into_iter().map(|place| Fought::Invaded(Invaded::Landed(place))).collect();
        self.tell_at(data, hooks, (planet, (Some(owner), former)), events);
        true
    }

    /// Takes a planet nobody defends with the companies given (`applyResult` for such a landing, as a network game
    /// applies it, the room's way): the base cleaned up, the result applied with every company landing, victory told
    /// where the planet changed hands, the AI's conflict ended and the battle finished, fleets merged and the AI told.
    fn apply_landing(
        &mut self,
        data: Data<'_>,
        hooks: &dyn TurnHooks,
        planet: usize,
        (attacker, former): (String, Option<String>),
        ids: Vec<String>,
    ) {
        let sides = (Some(attacker.clone()), former.clone());
        let mut events = vec![Fought::CaptureBaseCleanup];
        let result = InvasionResult {
            planet,
            sides: Some((attacker, former.clone())),
            attacker_won: true,
            participants: Some(ids.clone()),
            alive: ids,
            tactical_structures: None,
        };
        let entry = |fleet: usize, planet: usize| hooks.entry_allowed(fleet, planet);
        let moves = MoveHooks { story_entry: &entry, ai: hooks.routes() };
        let applied = apply_invasion_result(&mut self.galaxy, data, &result, &moves);
        events.extend(applied.into_iter().map(Fought::Invaded));
        if self.galaxy.planets[planet].owner != former {
            self.victory.ownership_changed(&self.galaxy, data.0);
            events.push(Fought::PlanetCaptured { old: former });
        }
        events.extend([Fought::Conflict { begin: false }, Fought::Finished { winner: 0 }]);
        self.tell_at(data, hooks, (planet, sides), events);
        merge_fleets(&mut self.galaxy);
        hooks.told(Told::Invalidated);
    }

    /// The computer's raid with the units given (`computerRaid`), not once the campaign is over nor where the fleet
    /// may not land: on its own planet they join the garrison; on one nobody defends, it is taken at once; a human's
    /// planet waits for its player; any other's is fought out. Whether it landed or began.
    pub fn computer_raid(
        &mut self,
        data: Data<'_>,
        hooks: &dyn TurnHooks,
        (fleet, planet): (usize, usize),
        units: &[u32],
    ) -> bool {
        let database = data.0;
        if self.over || !can_land(&self.galaxy, database, fleet, planet, true) {
            return false;
        }
        let Some(owner) = self.galaxy.fleets[fleet].owner.clone() else { return false };
        let at = &self.galaxy.planets[planet];
        let former = at.owner.clone();
        if former.as_deref() == Some(owner.as_str()) {
            let records = chosen_in(&self.galaxy, fleet, units);
            let Some(landed) = land_friendly(&mut self.galaxy, database, (fleet, planet), Some(&records), true) else {
                return false;
            };
            let events = landed.into_iter().map(|place| Fought::Invaded(Invaded::Landed(place))).collect();
            self.tell_at(data, hooks, (planet, (Some(owner), former)), events);
            return true;
        }
        let sides = (Some(owner.clone()), former.clone());
        if at.garrison.is_empty() && at.ground_structures.is_empty() {
            let galaxy = &self.galaxy;
            let ids: Vec<String> = invasion_forces(galaxy, database, planet, Some(&owner))
                .into_iter()
                .filter(|force| {
                    gid_place(&force.gid).is_some_and(|(fleet, unit)| {
                        galaxy.fleets[fleet].units[unit].id.is_some_and(|id| units.contains(&id))
                    })
                })
                .map(|force| force.gid)
                .collect();
            let result = InvasionResult {
                planet,
                sides: Some((owner, former.clone())),
                attacker_won: true,
                participants: Some(ids.clone()),
                alive: ids,
                tactical_structures: None,
            };
            let entry = |fleet: usize, planet: usize| hooks.entry_allowed(fleet, planet);
            let moves = MoveHooks { story_entry: &entry, ai: hooks.routes() };
            let applied = apply_invasion_result(&mut self.galaxy, data, &result, &moves);
            let mut events = vec![Fought::CaptureBaseCleanup];
            events.extend(applied.into_iter().map(Fought::Invaded));
            self.tell_at(data, hooks, (planet, sides.clone()), events);
            hooks.told(Told::Invalidated);
            self.tell_at(data, hooks, (planet, sides), vec![Fought::PlanetCaptured { old: former }]);
            merge_fleets(&mut self.galaxy);
            return true;
        }
        let records = places_of(&self.galaxy, units);
        if self.is_human(former.as_deref()) {
            let engagement = Engagement {
                planet,
                attacker: Some(owner),
                defender: former,
                land: true,
                raid: true,
                records: Some(self.galaxy.hold_all(&records)),
                ..Engagement::default()
            };
            return !self.busy() && self.engage(data, hooks, engagement);
        }
        let (galaxy, mut turn) = self.turn(data, hooks);
        let fought = turn.fighting(galaxy, |battles, galaxy, context| {
            battles.invade(galaxy, context, (planet, Some(owner.as_str()), former.as_deref()), (&records, false))
        });
        let Some((_, events)) = fought else { return false };
        turn.tell(galaxy, (planet, sides, false), events);
        true
    }

    /// Lands a raid that has arrived (`raidLanding`): the fleet in orbit holding any of its units, by their ids,
    /// lands them, a human's as that faction, the computer's as its raid. Where none landed, they raid no longer.
    pub fn raid_landing(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, units: &[u32], planet: usize) {
        let here = i64::try_from(planet).unwrap_or(-1);
        let listed = |id: Option<u32>| id.is_some_and(|id| units.contains(&id));
        let fleet = self.galaxy.fleets.iter().position(|fleet| {
            fleet.planet == here && fleet.leg.is_none() && fleet.units.iter().any(|unit| listed(unit.id))
        });
        let landed = fleet.is_some_and(|fleet| {
            let owner = self.galaxy.fleets[fleet].owner.clone();
            if self.is_human(owner.as_deref()) {
                let records = chosen_in(&self.galaxy, fleet, units);
                self.as_faction(owner.as_deref(), |game| game.land(data, hooks, (fleet, planet), Some(&records), true))
            } else {
                self.computer_raid(data, hooks, (fleet, planet), units)
            }
        });
        if landed {
            return;
        }
        let galaxy = &mut self.galaxy;
        let in_fleets = galaxy.fleets.iter_mut().flat_map(|fleet| fleet.units.iter_mut());
        let on_planets = galaxy.planets.iter_mut().flat_map(|planet| {
            let lists = [&mut planet.garrison, &mut planet.ground_structures, &mut planet.orbital_structures];
            lists.into_iter().flatten()
        });
        for unit in in_fleets.chain(on_planets) {
            if listed(unit.id) {
                unit.raiding = false;
            }
        }
    }
}
