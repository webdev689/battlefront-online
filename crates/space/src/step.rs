//! A space battle's step (`sim.js`'s `update`, `updateBegin` and `updateEnd`), its parts in the reference's order,
//! with the losing sides' bonus (`losingTeamBonus`), a campaign battle's overrun (`checkOverrun`) and the dead
//! dropped, group orders' wings joined (`mergeWings`) and the forces sent at a target looked at again
//! (`recheckForces`), and the special weapons' and tactical superweapons' turns. Beams are the page's, and the path
//! finder answers at once.

use std::collections::{HashMap, HashSet};

use xml::Database;

use crate::income::yes;
use crate::numbers::or_zero;
use crate::scan::ScanAhead;
use crate::unit_type::number_or;
use crate::world::World;

/// The frames in a second of the original game.
const FRAMES: f64 = 30.0;

impl World {
    /// The world takes a step of a time (`update`): its start, its units' turns and its end.
    pub fn update(&mut self, database: &Database, dt: f64) {
        self.update_begin(database, dt);
        self.update_units(database, dt);
        self.update_end(database, dt);
    }

    /// What a step does before its units' turns (`updateBegin`): time passes, launches are counted from none, the
    /// map's objects due come back, hardpoints being repaired take their step, no unit interdicts yet, the world is
    /// filed for the turns ([`World::begin_turns`]), and every half second the abilities waiting for their targets,
    /// then automatic ones, take their turn ([`World::use_automatic`]).
    pub fn update_begin(&mut self, database: &Database, dt: f64) {
        self.time += dt;
        self.launches = 0;
        if !self.respawns.is_empty() {
            self.respawn_due(database);
        }
        if !self.repairs.is_empty() {
            self.tick_repairs(database, dt);
        }
        self.interdictors.clear();
        self.begin_turns(database, dt);
        self.auto_timer -= dt;
        if self.auto_timer <= 0.0 {
            self.auto_timer = 0.5;
            self.use_automatic(database);
        }
    }

    /// Abilities wait and fire by themselves (`updateBegin`): each live unit, then squadron, waiting to use one checks
    /// on it ([`World::check_pending`]); then each live unit of a player, out of hyperspace, with an automatic ability,
    /// uses those it may ([`World::ai_use_abilities`]), a squadron's for it by its first fighter. Units and squadrons
    /// made meanwhile take their turn too.
    pub fn use_automatic(&mut self, database: &Database) {
        let mut place = 0;
        while place < self.units.len() {
            let unit = &self.units[place];
            if unit.pending_ability.is_some() && !unit.dead {
                self.check_pending(database, unit.id);
            }
            place += 1;
        }
        place = 0;
        while place < self.squads.len() {
            let squad = &self.squads[place];
            if squad.pending_ability.is_some() && !squad.dead {
                self.check_pending(database, squad.id);
            }
            place += 1;
        }
        place = 0;
        while place < self.units.len() {
            let unit = &self.units[place];
            let automatic = unit.abilities.iter().any(|ability| ability.auto);
            if !unit.dead && unit.player >= 0 && unit.hyper.is_none() && automatic {
                let id = unit.id;
                let user = match unit.wing.map(|wing| wing.squad) {
                    None => Some(id),
                    Some(squad) => {
                        let first = self.squad(squad).and_then(|squad| squad.fighters.first().copied());
                        (first == Some(id)).then_some(squad)
                    }
                };
                if let Some(user) = user {
                    self.ai_use_abilities(database, user, true);
                }
            }
            place += 1;
        }
    }

    /// What a step does once its units' turns are over (`updateEnd`): the fighters decide and fly
    /// ([`World::move_fighters`]), the gathered enemies no scan read are dropped, each live squadron takes its turn,
    /// bonuses and projectiles' mods run out, a skirmish pays the losing sides every half second, the shots in flight
    /// take their step, sight is worked out again every quarter second, a campaign battle checks for an overrun every
    /// 15 steps, and the dead are dropped every 3 seconds that more than 64 units are held.
    pub fn update_end(&mut self, database: &Database, dt: f64) {
        self.move_fighters(database, dt);
        self.scan_ahead = ScanAhead::default();
        if !self.wings.is_empty() {
            self.merge_wings(database);
        }
        if !self.forces.is_empty() {
            self.recheck_forces(database);
        }
        let mut place = 0;
        while place < self.squads.len() {
            if !self.squads[place].dead {
                self.update_squad(database, place, dt);
            }
            place += 1;
        }
        if !self.bonus_holders.is_empty() {
            self.tick_bonuses(database);
        }
        self.expire_projectile_mods(database);
        for weapon in 0..self.special_weapons.len() {
            self.update_special(database, weapon);
        }
        self.update_tactical_superweapons(database);
        if self.skirmish {
            self.bonus_timer -= dt;
            if self.bonus_timer <= 0.0 {
                self.bonus_timer += 0.5;
                self.losing_team_bonus(database, 0.5);
            }
        }
        self.update_projectiles(database, dt);
        self.look_about(database, dt);
        self.overrun_frame += 1;
        if self.overrun_frame.is_multiple_of(15) {
            self.check_overrun(database);
        }
        if self.units.len() > 64 {
            self.gc_timer = or_zero(self.gc_timer) + dt;
            if self.gc_timer > 3.0 {
                self.drop_dead();
            }
        }
    }

    /// The dead units and squadrons are let go (`updateEnd`), with the units whose income modifiers count and the
    /// dead's routes, which the reference keeps on the units, and the unit grid is held stale until the next step
    /// files it, its lookups reading every unit. A unit whose target is let go has none: the reference keeps the dead
    /// one until its next scan, an idle ship turning to where it died. Those whose hits did not diminish are noted, for
    /// their shots still flying, and those that stood in ships' way are held there ([`World::hold_dropped_solids`]).
    fn drop_dead(&mut self) {
        self.gc_timer = 0.0;
        let units = &self.units;
        self.income_mod_units.retain(|&id| units.iter().any(|unit| unit.id == id && !unit.dead));
        for unit in self.units.iter().filter(|unit| unit.dead) {
            self.paths.forget(u64::from(unit.id));
        }
        let plain = self.units.iter().filter(|unit| unit.dead && !unit.mods.diminish).map(|unit| unit.id);
        self.plain_hitters_gone.extend(plain);
        self.hold_dropped_solids();
        self.units.retain(|unit| !unit.dead);
        self.squads.retain(|squad| !squad.dead);
        let kept: HashSet<u32> = self.units.iter().map(|unit| unit.id).collect();
        for unit in &mut self.units {
            if unit.target.is_some_and(|target| !kept.contains(&target)) {
                unit.target = None;
            }
        }
        self.unit_grid = None;
    }

    /// A skirmish of three teams pays the sides behind (`losingTeamBonus`) a share of how far behind they are for a
    /// time ([`tactical::losing_side_bonus`]), the share its constant gives: each team's players of playable factions,
    /// what their live finished units earn by the second, and whether its main station stands. Each player is paid
    /// as its handicap pays it.
    fn losing_team_bonus(&mut self, database: &Database, span: f64) {
        let share = number_or(&database.constants(), "Multiplayer_Losing_Team_Bonus_Credit_Percentage", 0.0);
        if share <= 0.0 {
            return;
        }
        let playable = |id: i32| {
            let faction = self.player(id).and_then(|player| database.factions.at(player.faction));
            id >= 0 && faction.is_some_and(|faction| yes(Some(faction.str("Is_Playable"))))
        };
        let groups: Vec<Vec<i32>> = self
            .teams
            .iter()
            .map(|team| team.players.iter().copied().filter(|&id| playable(id)).collect::<Vec<i32>>())
            .filter(|group| !group.is_empty())
            .collect();
        if groups.len() != 3 {
            return;
        }
        let mut rates: HashMap<i32, f64> = HashMap::new();
        for unit in &self.units {
            let Some(income) = &unit.income else { continue };
            if unit.dead || unit.building.construction.is_some() || unit.player < 0 {
                continue;
            }
            let earns = income.rate.unwrap_or_else(|| income.value / js::max(1e-3, income.interval));
            let rate = rates.entry(unit.player).or_insert(0.0);
            *rate = or_zero(*rate) + earns;
        }
        let rate_of = |id: i32| or_zero(rates.get(&id).copied().unwrap_or(0.0));
        let teams: Vec<tactical::Earners<i32>> = groups
            .into_iter()
            .map(|players| {
                let earn = players.iter().fold(0.0, |earn, &id| earn + rate_of(id));
                let team = self.player(players[0]).and_then(|player| self.team(player.team));
                let station = team.and_then(|team| team.station).and_then(|station| self.unit(station));
                tactical::Earners { players, earn, paid: station.is_some_and(|station| !station.dead) }
            })
            .collect();
        let defeated =
            |id: i32| self.player(id).and_then(|player| self.team(player.team)).is_some_and(|team| team.defeated);
        for (id, given) in tactical::losing_side_bonus(&teams, rate_of, share * span, defeated) {
            if let Some(player) = self.player_mut(id) {
                let paid = given * player.adjust.map_or(1.0, |adjust| adjust.credit);
                player.credits += paid;
                player.stats.earned += paid;
            }
        }
    }

    /// A campaign battle under fog weighs its two sides' combat power (`checkOverrun`), once it has run its least
    /// time: where the stronger, the first of equals, holds more than the constant's multiple of the other's, the fog
    /// lifts for it, the first time, and the room is told.
    fn check_overrun(&mut self, database: &Database) {
        let constants = database.constants();
        let multiple = or_zero(js::parse_float(constants.str("Tactical_Overrun_Multiple")));
        let least = FRAMES * number_or(&constants, "Minimum_Tactical_Overrun_Time_In_Secs", 30.0);
        let [first, second, ..] = self.overrun_sides[..] else { return };
        if !self.campaign || !self.fog || multiple <= 0.0 || (self.overrun_frame as f64) < least {
            return;
        }
        let power = |team: i32| {
            let live = self.units.iter().filter(|unit| !unit.dead && self.team_of(unit) == Some(team));
            live.fold(0.0, |power, unit| {
                let kind = database.types.at(unit.kind);
                power + js::max(0.0, kind.map_or(0.0, |kind| number_or(&kind, "AI_Combat_Power", 0.0)))
            })
        };
        let (a, b) = (power(first), power(second));
        let strong = if a >= b { first } else { second };
        let Some(bit) = self.team(strong).map(|team| team.bit) else { return };
        if js::max(a, b) > js::min(a, b) * multiple && self.fog_lifted & bit == 0 {
            self.fog_lifted |= bit;
            self.update_sight(database);
            self.events.push(crate::events::Event::Overrun { team: strong });
        }
    }
}
