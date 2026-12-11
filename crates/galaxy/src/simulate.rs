//! The galaxy's step (`galactic.js`'s `simulate`, with the arrival it hands `stepFleets`: `checkConflict`,
//! `fireArrival`, a fleet landing as it arrives and `raidLanding`). Each row runs in the reference's order; the AI, the
//! story and the client are asked through `TurnHooks` and told as `Told`. The room's step around it is `netStep`'s.

use xml::{CampaignData, Database};

use crate::bribe::allied;
use crate::corruption_step::step_corruption;
use crate::detect::step_detection;
use crate::economy::step_income;
use crate::fleets::{LOGIC_FPS, blocks, pull_in};
use crate::fog::{step_other_visibility, step_visibility};
use crate::forces::{name_galactic_units, stamp_ids};
use crate::game::Game;
use crate::movement::{MoveHooks, step_fleet};
use crate::politics::step_politics_with;
use crate::queue::step_production;
use crate::raid::is_raid_force;
use crate::record::{Fleet, UnitPlace};
use crate::relation::{conflict_at, hidden};
use crate::turn::{Told, TurnHooks};
use crate::turn_fleets::{merge_fleets, sweep_empty_fleets};

type Data<'a> = (&'a Database, &'a CampaignData);

/// An orbit slot a fleet holds: its planet, owner as written, and slot, where it is in orbit.
fn slot_of(fleet: &Fleet) -> Option<(i64, Option<String>, u32)> {
    (fleet.planet >= 0 && fleet.leg.is_none()).then(|| (fleet.planet, fleet.owner.clone(), fleet.slot.unwrap_or(0)))
}

impl Game {
    /// The room's step (`galactic.js`'s `netStep`), not once the campaign is over, nor while paused in a game of
    /// several humans (whose pump steps nothing then): the story steps, given no game time where the galaxy was
    /// paused, busy or held, and a frame of its own time unless held and not paused (`updateStoryNet`, with
    /// `storyMoviesDone`); the galaxy steps unless paused, busy, held or over, as it was and is; the battle waiting
    /// steps; every fleet and unit is given an id; and an auto-resolved outcome is presented ([`Game::presented`]).
    pub fn step(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, seconds: f64) {
        if self.over || (self.setup.net && self.pause.paused) {
            return;
        }
        let stopped = |game: &Self| game.pause.paused || game.busy() || game.held() || game.over;
        let held = stopped(self);
        let real = if self.pause.paused || !held { 1.0 / LOGIC_FPS } else { 0.0 };
        hooks.story_step(self, if held { 0.0 } else { seconds }, real);
        if !held && !stopped(self) {
            self.simulate(data, hooks, seconds);
        }
        self.tick(data, hooks);
        stamp_ids(&mut self.galaxy);
        self.presented();
    }

    /// Steps the galaxy `seconds` (`simulate`): every fleet and unit given an id first and last (a network game gives
    /// them at its step's end), units named; income, its payments told; corruption; politics, each capture told to the
    /// story (or victory, where none runs), the AI, and the fleets merged; detection; the AI; production (not at a
    /// planet whose battle is under way or waiting), merging the fleets and marking the planets to look at where
    /// anything was built; empty fleets swept; fleets flown, each arrival handled as it happens ([`Game::arrival`]);
    /// the battles stepped; the turn's faction's fog, and every human's in a game of several; victory.
    pub fn simulate(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, seconds: f64) {
        let database = data.0;
        stamp_ids(&mut self.galaxy);
        name_galactic_units(&mut self.galaxy, database, &mut self.names);
        let payments = step_income(&mut self.galaxy, data, seconds);
        hooks.told(Told::Income(payments));
        let changed = step_corruption(&mut self.galaxy, data);
        if !changed.is_empty() {
            hooks.told(Told::Corrupted(changed));
        }
        let story = hooks.story();
        let victory = &mut self.victory;
        step_politics_with(&mut self.galaxy, data, seconds, &mut |galaxy, capture| {
            if story {
                hooks.told(Told::Captured(capture.clone()));
            } else {
                victory.ownership_changed(galaxy, database);
            }
            hooks.told(Told::Invalidated);
            merge_fleets(galaxy);
        });
        let found = step_detection(&mut self.galaxy, database);
        if !found.is_empty() {
            hooks.told(Told::Detected(found));
        }
        hooks.ai_update(&mut self.galaxy, seconds);
        let fighting: Vec<usize> =
            [self.battle.as_ref(), self.waiting.as_ref()].into_iter().flatten().map(|b| b.planet).collect();
        let built = step_production(&mut self.galaxy, database, seconds, None, &|planet| fighting.contains(&planet));
        if !built.completed.is_empty() {
            merge_fleets(&mut self.galaxy);
            for done in &built.completed {
                self.battles.dirty.insert(done.planet);
            }
        }
        if !built.completed.is_empty() || !built.interrupted.is_empty() || !built.entered.is_empty() {
            hooks.told(Told::Produced(Box::new(built)));
        }
        sweep_empty_fleets(&mut self.galaxy);
        self.step_fleets(data, hooks, seconds * LOGIC_FPS);
        let state = self.turn_state();
        let (galaxy, mut turn) = self.turn(data, hooks);
        crate::battles::Battles::update(galaxy, database, (&mut turn, state));
        let viewer = self.me.clone().unwrap_or_default();
        step_visibility(&mut self.galaxy, database, &viewer, seconds * LOGIC_FPS);
        if self.setup.net {
            step_other_visibility(&mut self.galaxy, database, seconds * LOGIC_FPS);
        }
        let (respawned, winner) = self.victory.update(&mut self.galaxy, database);
        if !respawned.is_empty() {
            hooks.told(Told::Respawned(respawned));
        }
        if let Some(winner) = winner {
            self.over = true;
            hooks.told(Told::Won(winner));
        }
        stamp_ids(&mut self.galaxy);
    }

    /// Flies the fleets in a jump as the step began, by their ids, each arrival handled before the next fleet flies.
    /// A fleet gone from the galaxy is not flown.
    fn step_fleets(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, frames: f64) {
        let ids: Vec<Option<u32>> = self.galaxy.fleets.iter().map(|fleet| fleet.id).collect();
        let entry = |fleet: usize, planet: usize| hooks.entry_allowed(fleet, planet);
        for id in ids.into_iter().flatten() {
            let Some(fleet) = self.galaxy.fleets.iter().position(|fleet| fleet.id == Some(id)) else { continue };
            if self.galaxy.fleets[fleet].leg.is_none() {
                continue;
            }
            let moves = MoveHooks { story_entry: &entry, ai: hooks.routes() };
            let mut bounced = Vec::new();
            let arrived = step_fleet(&mut self.galaxy, data, (fleet, frames), &moves, &mut bounced);
            for (_, planet) in bounced {
                let owner = self.galaxy.fleets[fleet].owner.clone();
                hooks.told(Told::Bounced { fleet: Some(id), owner, planet });
            }
            if let Some(planet) = arrived {
                self.arrival(data, hooks, fleet, planet);
            }
        }
    }

    /// A fleet arriving in orbit (the arrival `simulate` hands `stepFleets`): a raiding force sent to raid here
    /// raids, its units raiding; the story told it entered; where it does not raid and is blocked, fleets bound
    /// here of its owner or the planet's are pulled in, and the story told. Fleets merge; the fleet it is now part of
    /// is looked at for battles (`checkConflict`) and fires its units' abilities waiting for it (`fireArrival`).
    /// Sent to land here, it lands as its owner where the turn is not busy, the planet is its owner's ally's, it is
    /// not blocked and has units. A raid then lands ([`Game::raid_landing`]).
    pub fn arrival(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, fleet: usize, planet: usize) {
        let database = data.0;
        let arriving = &self.galaxy.fleets[fleet];
        let raid = (arriving.raid == Some(planet) && is_raid_force(database, arriving))
            .then(|| arriving.units.iter().filter_map(|unit| unit.id).collect::<Vec<u32>>());
        let entered = Told::Entered {
            fleet: arriving.id,
            owner: arriving.owner.clone(),
            planet,
            raid: raid.as_ref().map(|_| planet),
        };
        hooks.told(entered);
        let arriving = &mut self.galaxy.fleets[fleet];
        arriving.raid = None;
        if raid.is_some() {
            for unit in &mut arriving.units {
                unit.raiding = true;
            }
        }
        let owner = arriving.owner.clone();
        if raid.is_none() && blocks(&self.galaxy, database, planet, owner.as_deref(), Some(fleet)) {
            for pulled in pull_in(&mut self.galaxy, planet, fleet) {
                let pulled = &self.galaxy.fleets[pulled];
                hooks.told(Told::Entered { fleet: pulled.id, owner: pulled.owner.clone(), planet, raid: pulled.raid });
            }
        }
        let arriving = &mut self.galaxy.fleets[fleet];
        let land_on = arriving.land_on == Some(planet);
        if land_on {
            arriving.land_on = None;
        }
        let slot = slot_of(arriving);
        let merged_away = self.galaxy.fleets[..fleet].iter().any(|other| slot.is_some() && slot_of(other) == slot);
        let itself = merged_away.then(|| self.galaxy.fleets[fleet].clone());
        merge_fleets(&mut self.galaxy);
        let here = i64::try_from(planet).unwrap_or(-1);
        let there = |game: &Self| {
            game.galaxy.fleets.iter().position(|other| {
                other.planet == here
                    && other.owner == owner
                    && other.leg.is_none()
                    && Some(other.slot.unwrap_or(0)) == slot.as_ref().map(|slot| slot.2)
            })
        };
        let Some(found) = there(self) else { return };
        self.battles.arrive(&self.galaxy.fleets[found], planet);
        self.fire_arrival(data, hooks, found, planet);
        if land_on && let Some(found) = there(self) {
            let at = &self.galaxy.planets[planet];
            let blocked = match &itself {
                Some(itself) => {
                    !hidden(&self.galaxy, database, itself)
                        && conflict_at(&self.galaxy, database, planet, owner.as_deref(), None)
                }
                None => blocks(&self.galaxy, database, planet, owner.as_deref(), Some(found)),
            };
            if !self.busy()
                && allied(database, at.owner.as_deref(), owner.as_deref())
                && !blocked
                && !self.galaxy.fleets[found].units.is_empty()
            {
                self.as_faction(owner.as_deref(), |game| game.land(data, hooks, (found, planet), None, false));
            }
        }
        if let Some(units) = raid {
            self.raid_landing(data, hooks, &units, planet);
        }
    }

    /// Fires the abilities a fleet's units wait to use on arriving at a planet (`fireArrival`): each such unit waits
    /// no longer, and, unless the turn is busy, the campaign over, the fleet not a human's or blocked there, the story
    /// activates its slot as the fleet's owner, the fleets merging where it did.
    fn fire_arrival(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, fleet: usize, planet: usize) {
        let owner = self.galaxy.fleets[fleet].owner.clone();
        let waiting: Vec<Option<u32>> = self.galaxy.fleets[fleet].units.iter().map(|unit| unit.id).collect();
        for (index, id) in waiting.into_iter().enumerate() {
            let place = match id {
                Some(id) => self.galaxy.fleets.iter().enumerate().find_map(|(fleet, at)| {
                    at.units.iter().position(|unit| unit.id == Some(id)).map(|unit| UnitPlace::Fleet { fleet, unit })
                }),
                None => Some(UnitPlace::Fleet { fleet, unit: index }),
            };
            let Some(place) = place else { continue };
            let unit = self.galaxy.unit_mut(place);
            if unit.pending_ability != Some(planet) {
                continue;
            }
            unit.pending_ability = None;
            if self.busy()
                || self.over
                || !self.is_human(owner.as_deref())
                || blocks(&self.galaxy, data.0, planet, owner.as_deref(), None)
            {
                continue;
            }
            if hooks.activate_slot(&mut self.galaxy, place, planet, owner.as_deref()) {
                merge_fleets(&mut self.galaxy);
            }
        }
    }
}
