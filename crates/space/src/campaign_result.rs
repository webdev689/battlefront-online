//! What a campaign's space battle hands back to the galaxy (`campaignbattle.js`'s `battleResult` and `sideBeaten`):
//! which of the galaxy's ships live on, the station and orbital structures, and who won.

use xml::{Database, Object};

use crate::campaign_battle::{CampaignBattle, CampaignBook};
use crate::unit_type::number_or;
use crate::world::World;

/// A campaign's space battle's result (`battleResult`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BattleResult {
    pub planet: Option<usize>,
    /// The galaxy's ships that live on, by their names there.
    pub alive: Vec<String>,
    /// Whether the defender's station stands, and at what level.
    pub station: bool,
    pub station_level: Option<f64>,
    /// The station type and orbital structures the defender fought with.
    pub station_fought: Option<String>,
    pub orbital_fought: Vec<String>,
    pub attacker_won: bool,
    /// For a linked battle, a player's first live station, its type's name and base level (`linkedStation`).
    pub linked_station: Option<Option<(String, f64)>>,
}

/// Whether a type counts for victory in space (`spaceVictoryRelevant`).
#[must_use]
pub fn space_victory_relevant(kind: &Object<'_>) -> bool {
    kind.bool("Victory_Relevant") == Some(true) || kind.bool("Space_Victory_Relevant") == Some(true)
}

impl World {
    /// Whether a team is beaten in space (`sideBeaten`): none of its players' live units, but pads, nor squadrons
    /// counts for victory.
    #[must_use]
    pub fn side_beaten(&self, database: &Database, team: i32) -> bool {
        let ours = |player: i32| player >= 0 && self.player(player).is_some_and(|player| player.team == team);
        let counts = |kind: usize| database.types.at(kind).is_some_and(|kind| space_victory_relevant(&kind));
        let unit = self.units.iter().any(|unit| !unit.dead && ours(unit.player) && !unit.is_pad && counts(unit.kind));
        !unit && !self.squads.iter().any(|squad| !squad.dead && ours(squad.player) && counts(squad.kind))
    }

    /// Whether something the battle made lives on: it is made and not dead; and whether it went over to another of
    /// the world's teams than the one it came for (the neutral side's being none of them).
    fn lives(&self, id: u32, team: i32) -> (bool, bool) {
        let made = self.unit(id).map(|unit| (unit.dead, unit.player));
        let Some((dead, player)) = made.or_else(|| self.squad(id).map(|squad| (squad.dead, squad.player))) else {
            return (false, false);
        };
        let ours = |team: i32| team >= 0 && self.team(team).is_some();
        let side = self.player(player).map(|player| player.team).filter(|&side| ours(side));
        let changed = ours(team) && side.is_some_and(|side| side != team);
        (!dead, changed)
    }

    /// Whether a unit or squadron left the battle by retreating.
    fn retreated(&self, id: u32) -> bool {
        self.retreated.contains_key(&id)
    }

    /// A squadron's type, its count of members and what it has left: all its members where it retreated, else its
    /// live fighters.
    fn squad_left(&self, id: u32) -> Option<(usize, usize, usize)> {
        if let Some(&Some((kind, members))) = self.retreated.get(&id) {
            return Some((kind, members, members));
        }
        let squad = self.squad(id)?;
        let flying = squad.fighters.iter().filter(|&&fighter| self.unit(fighter).is_some_and(|unit| !unit.dead));
        Some((squad.kind, squad.members.len(), flying.count()))
    }

    /// Whether a squadron lost every fighter of a member that respawns its whole team when killed
    /// (`wholeTeamLost`).
    fn whole_team_lost(&self, database: &Database, id: u32) -> bool {
        let Some(squad) = self.squad(id) else { return false };
        let respawns =
            |name: &str| database.object_type(name).and_then(|kind| kind.bool("Respawn_Whole_Team_When_Killed"));
        squad.members.iter().enumerate().any(|(member, name)| {
            respawns(name) == Some(true)
                && !squad.fighters.iter().any(|&fighter| {
                    self.unit(fighter).and_then(|fighter| fighter.wing).is_some_and(|wing| wing.member == member)
                })
        })
    }

    /// What the battle hands back to the galaxy (`battleResult`): the ships that could not be made; each made that
    /// lives or retreated, on the side it came for, and has not lost a whole team but by retreating; of each side's
    /// squadrons of a type, its fighters left (all of a squadron that retreated) filling the first in turn, a squadron kept only while filled to the refill share
    /// (`Squadron_Refill_Threshold`, a half where unset); of those waiting, each still waiting, else the first of
    /// its type called down and not yet counted, while it lives or once it retreated; the orbital structures not made or living; the
    /// station and its level; and who won, by the winner's team.
    #[must_use]
    pub fn battle_result(
        &self,
        database: &Database,
        book: &CampaignBook,
        battle: &CampaignBattle,
        winner: i32,
    ) -> BattleResult {
        let mut alive = book.absent.clone();
        let attacking = |gid: &str| battle.attacker.units.iter().any(|unit| unit.gid == gid);
        for (gid, &id) in &book.entity {
            let team = if attacking(gid) { battle.attacker.team } else { battle.defender.team };
            let (lives, changed) = self.lives(id, team);
            let retreated = self.retreated(id);
            if (lives || retreated) && !changed && (retreated || !self.whole_team_lost(database, id)) {
                alive.push(gid.clone());
            }
        }
        let mut squadrons: indexmap::IndexMap<String, (f64, f64, Vec<String>)> = indexmap::IndexMap::new();
        for (gid, &id) in &book.entity {
            let Some((kind, members, count)) = self.squad_left(id) else { continue };
            if members == 0 || !alive.contains(gid) {
                continue;
            }
            let name = database.types.at(kind).map_or("", |kind| kind.name());
            let key = format!("{}{name}", if attacking(gid) { "a:" } else { "d:" });
            let group = squadrons.entry(key).or_insert((members as f64, 0.0, Vec::new()));
            group.1 += count as f64;
            group.2.push(gid.clone());
        }
        let refill = number_or(&database.constants(), "Squadron_Refill_Threshold", 0.5);
        for (nominal, count, gids) in squadrons.into_values() {
            let mut left = count;
            for gid in gids {
                let count = js::min(nominal, left);
                left -= count;
                if !(count > 0.0 && count / nominal >= refill)
                    && let Some(at) = alive.iter().position(|kept| *kept == gid)
                {
                    alive.remove(at);
                }
            }
        }
        for team in [battle.attacker.team, battle.defender.team] {
            self.waiting_alive(book, team, &mut alive);
        }
        let linked_station = battle.linked.as_ref().map(|_| {
            let station = self.units.iter().find(|unit| !unit.dead && unit.is_station && unit.player >= 0);
            let kind = station.and_then(|station| database.types.at(station.kind));
            kind.map(|kind| (kind.name().to_owned(), number_or(&kind, "Base_Level", 0.0)))
        });
        let station = book.station.filter(|&id| self.lives(id, battle.defender.team).0);
        let station_level = station.map(|id| {
            let kind = self.made_kind(Some(id)).and_then(|kind| database.types.at(kind));
            let base = kind.map_or(0.0, |kind| number_or(&kind, "Base_Level", 0.0));
            self.unit(id).and_then(|station| station.station_level).unwrap_or(base)
        });
        for (gid, made) in &book.orbital {
            if made.is_none_or(|id| self.lives(id, battle.defender.team).0) {
                alive.push(gid.clone());
            }
        }
        BattleResult {
            planet: battle.planet,
            alive,
            station: station.is_some(),
            station_level,
            station_fought: battle.defender.station.clone().filter(|name| !name.is_empty()),
            orbital_fought: book.orbital.keys().cloned().collect(),
            attacker_won: winner == battle.attacker.team,
            linked_station,
        }
    }

    /// Those of a team's waiting ships that live on: each of a type still waiting, else the first of its type the
    /// team called down and not yet counted, while it lives.
    fn waiting_alive(&self, book: &CampaignBook, team: i32, alive: &mut Vec<String>) {
        let mut left: indexmap::IndexMap<usize, usize> = indexmap::IndexMap::new();
        let players = self.team(team).map_or(&[][..], |team| team.players.as_slice());
        for player in players.iter().filter_map(|&id| self.player(id)) {
            for &kind in &player.reinforcements {
                *left.entry(kind).or_default() += 1;
            }
        }
        let mut counted: Vec<u32> = Vec::new();
        let called = book.called.get(&team).map_or(&[][..], Vec::as_slice);
        for waiting in book.waiting.iter().filter(|waiting| waiting.team == team) {
            if let Some(count) = left.get_mut(&waiting.kind).filter(|count| **count > 0) {
                *count -= 1;
                alive.push(waiting.gid.clone());
                continue;
            }
            let found = called.iter().find(|(id, kind)| *kind == waiting.kind && !counted.contains(id));
            if let Some(&(id, _)) = found {
                counted.push(id);
                if self.lives(id, team).0 || self.retreated(id) {
                    alive.push(waiting.gid.clone());
                }
            }
        }
    }
}
