//! A space unit's death (`sim.js`'s `kill`, `removeUnit`, `collectBounty`, `respawnLater`, `respawnDue`,
//! `checkVictory` and `addCredits`): it leaves the battle, the map's object to come back where its type says, its
//! survivors made around it and its hardpoints with it; its owner's loss and its killer's kill are counted, the
//! bounties paid, and a side whose main station falls is beaten; a fighter leaves its squadron, which dies with its
//! last, leaving its dogfight. The wreck, explosions and voices are the client's, but the numbers the wreck draws are
//! drawn. A building's pad comes with its slice.

use std::f64::consts::PI;

use tactical::{bounty_value, survivor_picks};
use xml::{Database, Object};

use crate::events::{Event, Respawn};
use crate::numbers::or_zero;
use crate::unit_type::number_or;
use crate::world::World;

/// How far past its hit radius a survivor is made, and the hit radius taken where it has none.
const SURVIVOR_GAP: f64 = 20.0;

/// The type a dying unit's wreck takes (`cloneType`): one of the types its Death_Clone pairs name for normal damage,
/// drawn where there are several, else its own.
fn clone_type<'a>(database: &'a Database, kind: &Object<'a>, random: &mut game::Random) -> Object<'a> {
    let pairs = kind.list("Death_Clone");
    let clones: Vec<Object<'a>> = pairs
        .chunks_exact(2)
        .filter(|pair| pair[0].to_uppercase() == "DAMAGE_NORMAL")
        .filter_map(|pair| database.object_type(pair[1]))
        .collect();
    match clones.len() {
        0 => *kind,
        1 => clones[0],
        count => {
            let last = count - 1;
            let drawn = (random.draw() * count as f64).floor();
            clones[if drawn < last as f64 { drawn as usize } else { last }]
        }
    }
}

impl World {
    /// Kills a unit (`kill`), by a player where one did it. One that cannot die keeps at least 1 health instead.
    pub fn kill(&mut self, database: &Database, id: u32, attacker: Option<i32>) {
        let Some(place) = self.place_of(id) else { return };
        let unit = &mut self.units[place];
        if unit.dead {
            return;
        }
        if unit.cannot_die {
            unit.health = js::max(1.0, unit.health);
            return;
        }
        unit.dead = true;
        let unit = &self.units[place];
        let (owner, x, y, heading) = (unit.player, unit.x, unit.y, unit.heading);
        let reach = if unit.hit_radius > 0.0 { unit.hit_radius } else { SURVIVOR_GAP } + SURVIVOR_GAP;
        let (is_station, under_construction, wing) = (unit.is_station, unit.under_construction, unit.wing);
        if let Some(map_index) = unit.map_index.filter(|_| wing.is_none()) {
            self.map_gone.insert(map_index);
        }
        self.respawn_later(database, place);
        let Some(kind) = database.types.at(self.units[place].kind) else { return };
        for pick in survivor_picks(database, &kind, &mut self.random) {
            let angle = self.random.draw() * PI * 2.0;
            let at = [x + libm::cos(angle) * reach, y + libm::sin(angle) * reach, or_zero(heading)];
            self.spawn(database, &pick, owner, at);
        }
        for hardpoint in &mut self.units[place].hardpoints {
            if hardpoint.destroyable && hardpoint.alive {
                hardpoint.alive = false;
                hardpoint.health = 0.0;
            }
        }
        let wreck = clone_type(database, &kind, &mut self.random);
        if wreck.bool("Spin_Away_On_Death") == Some(true) {
            // Whether the wreck spins away is the client's to show; the draw is the battle's.
            self.random.draw();
        }
        if owner >= 0
            && !under_construction
            && let Some(player) = self.player_mut(owner)
        {
            player.stats.lost += 1.0;
        }
        if let Some(player) = attacker.filter(|&attacker| attacker >= 0).and_then(|attacker| self.player_mut(attacker))
        {
            player.stats.killed += 1.0;
        }
        self.events.push(Event::Killed { unit: id, killer: attacker });
        if let Some(squad) = wing.and_then(|wing| self.squad_place(wing.squad)) {
            self.squads[squad].fighters.retain(|&fighter| fighter != id);
            self.collect_bounty(database, place, attacker);
            if self.squads[squad].fighters.is_empty() {
                self.squads[squad].dead = true;
                self.dog_remove(squad);
                self.events.push(Event::Died { unit: self.squads[squad].id });
            }
        } else {
            self.events.push(Event::Died { unit: id });
            self.collect_bounty(database, place, attacker);
        }
        self.free_pad(database, place);
        let team = self.player(owner).map(|player| player.team);
        let main = team.and_then(|team| self.team(team)).and_then(|team| team.station) == Some(id);
        if is_station && main && !self.campaign {
            self.beaten(team.unwrap_or(-1));
        }
        self.recount_pop(database);
    }

    /// The pad a killed unit stood on is free (`kill`'s): it holds nothing and nobody, its capture starts again, and
    /// where its type goes with what stands on it and it may be razed, it leaves the world, to come back in time.
    fn free_pad(&mut self, database: &Database, place: usize) {
        let Some(pad) = self.units[place].building.pad_of.and_then(|pad| self.place_of(pad)) else { return };
        let unit = &mut self.units[pad];
        unit.building.pad_child = None;
        unit.pad_owner = None;
        if let Some(capture) = &mut unit.capture {
            capture.progress = 0.0;
        }
        let goes = database.types.at(unit.kind).is_some_and(|kind| kind.bool("Destroy_When_Child_Dies") == Some(true));
        if unit.dead || !goes || !self.razable(database, pad) {
            return;
        }
        let unit = &mut self.units[pad];
        unit.dead = true;
        let (id, map_index) = (unit.id, unit.map_index);
        if let Some(map_index) = map_index {
            self.map_gone.insert(map_index);
        }
        self.respawn_later(database, pad);
        self.events.push(Event::Died { unit: id });
    }

    /// Pays the bounties a kill earns (`collectBounty`): none for a pad, a unit being built, a kill by the neutral
    /// side or by its own team. Each player paid takes their credit adjustment of it.
    fn collect_bounty(&mut self, database: &Database, place: usize, killer: Option<i32>) {
        let unit = &self.units[place];
        let killer = killer.filter(|&killer| killer >= 0).and_then(|killer| self.player(killer));
        let owner = self.player(unit.player);
        let (Some(killer), Some(owner)) = (killer, owner) else { return };
        if !self.bounty.enabled || unit.is_pad || unit.under_construction || owner.team == killer.team {
            return;
        }
        let Some(kind) = database.types.at(unit.kind) else { return };
        let worth = bounty_value(database, &kind, self.skirmish);
        let players: Vec<i32> = self.players.iter().map(|player| player.id).filter(|&id| id >= 0).collect();
        let team = |id: &i32| self.player(*id).map(|player| player.team);
        let paid =
            self.bounty.payouts(&players, Some(&killer.id), &owner.faction_name, worth, |a, b| team(a) == team(b));
        for (id, amount) in paid {
            let Some(player) = self.player_mut(id) else { continue };
            let credit = player.adjust.map_or(1.0, |adjust| adjust.credit);
            player.add_credits(amount * credit);
            player.bounty += amount;
        }
    }

    /// Keeps a map's object killed to come back where it stood (`respawnLater`), after its type's respawn time where
    /// above 0; a capture point comes back the neutral side's.
    fn respawn_later(&mut self, database: &Database, place: usize) {
        let unit = &self.units[place];
        let Some(map_index) = unit.map_index.filter(|_| unit.wing.is_none()) else { return };
        let after =
            database.types.at(unit.kind).map_or(0.0, |kind| number_or(&kind, "Tactical_Respawn_Time_In_Secs", 0.0));
        if after.is_nan() || after <= 0.0 {
            return;
        }
        self.respawns.push(Respawn {
            at: self.time + after,
            kind: unit.kind,
            x: unit.x,
            y: unit.y,
            z: unit.z,
            heading: unit.heading,
            map_index,
            owner: if unit.capture.is_some() { -1 } else { unit.player },
            old: unit.id,
        });
    }

    /// Brings back the map's objects whose time has come (`respawnDue`), each in its old place among the map's
    /// objects: its owner's, or the neutral side's where the owner's team is beaten.
    pub fn respawn_due(&mut self, database: &Database) {
        let time = self.time;
        if !self.respawns.iter().any(|respawn| respawn.at <= time) {
            return;
        }
        let (due, waiting) = std::mem::take(&mut self.respawns).into_iter().partition(|respawn| respawn.at <= time);
        self.respawns = waiting;
        for respawn in due {
            let Some(kind) = database.types.at(respawn.kind) else { continue };
            let team = self.player(respawn.owner).map(|player| player.team);
            let beaten = respawn.owner >= 0 && team.and_then(|team| self.team(team)).is_some_and(|team| team.defeated);
            let owner = if beaten { self.neutral.id } else { respawn.owner };
            let Some(id) = self.spawn(database, &kind, owner, [respawn.x, respawn.y, respawn.heading]) else {
                continue;
            };
            if self.squad(id).is_some() {
                continue;
            }
            if let Some(old) = self.place_of(respawn.old)
                && self.units[old].map_index == Some(respawn.map_index)
            {
                self.units[old].map_index = None;
            }
            self.map_gone.shift_remove(&respawn.map_index);
            if let Some(place) = self.place_of(id) {
                self.units[place].z = respawn.z;
                self.units[place].map_index = Some(respawn.map_index);
            }
        }
    }

    /// A team is beaten (`checkVictory`): where one other team still stands, apart from the map's own sides, it wins.
    fn beaten(&mut self, loser: i32) {
        if let Some(team) = self.team_mut(loser) {
            team.defeated = true;
        }
        let standing: Vec<i32> =
            self.teams.iter().filter(|team| !team.defeated && !team.map_side).map(|team| team.id).collect();
        match standing.as_slice() {
            [winner] => {
                self.winner = Some(*winner);
                self.events.push(Event::GameOver { winner: *winner });
            }
            [winner, ..] => self.events.push(Event::TeamDefeated { team: loser, winner: *winner }),
            [] => {}
        }
    }
}
