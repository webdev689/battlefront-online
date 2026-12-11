//! The space world as the script host runs on it (`sim.js`'s `World`, which the reference's host reads as
//! `game.world`), with the object database its types come from.

use std::rc::Rc;

use game::RuleMode;
use indexmap::IndexSet;
use xml::Database;

use crate::host::{Battle, PlayerInfo};

/// A space battle: its world and the database its types come from.
#[derive(Debug)]
pub struct SpaceBattle {
    pub world: space::World,
    pub database: Rc<Database>,
}

impl Battle for SpaceBattle {
    fn time(&self) -> f64 {
        self.world.time
    }

    fn draw(&mut self) -> f64 {
        self.world.random.draw()
    }

    fn database(&self) -> Option<&Database> {
        Some(&self.database)
    }

    fn rules(&self) -> RuleMode {
        self.world.rules
    }

    fn player_ids(&self) -> Vec<i32> {
        self.world.players.iter().map(|player| player.id).collect()
    }

    fn neutral_id(&self) -> Option<i32> {
        Some(self.world.neutral.id)
    }

    fn player(&self, id: i32) -> Option<PlayerInfo> {
        let player = self.world.player(id)?;
        let faction = self.database.factions.at(player.faction);
        Some(PlayerInfo {
            id: player.id,
            team: player.team,
            faction_name: player.faction_name.clone(),
            neutral_faction: faction.and_then(|faction| faction.bool("Is_Neutral")).unwrap_or(false),
            name: player.name.clone(),
            human: player.human,
            credits: player.credits,
            difficulty: player.difficulty.clone(),
            tech_level: self.world.tech_level(&self.database, player),
            credit_adjust: player.adjust.map(|adjust| adjust.credit),
        })
    }

    fn set_credits(&mut self, id: i32, credits: f64) {
        if let Some(player) = self.world.player_mut(id) {
            player.credits = credits;
        }
    }

    fn locked_tech(&self, id: i32) -> Option<&IndexSet<usize>> {
        self.world.player(id).map(|player| &player.locked_tech)
    }

    fn locked_tech_mut(&mut self, id: i32) -> Option<&mut IndexSet<usize>> {
        self.world.player_mut(id).map(|player| &mut player.locked_tech)
    }

    /// `joinTeam`: the player taken from their team's list and put on the other's.
    fn join_team(&mut self, id: i32, other: i32) {
        let Some(team) = self.world.player(other).map(|player| player.team) else { return };
        self.move_to(id, team);
    }

    /// `leaveTeam`: a team of the player's faction added, numbered by its place, and the player moved to it.
    fn leave_team(&mut self, id: i32) {
        let Some(faction) = self.world.player(id).map(|player| player.faction_name.clone()) else { return };
        let team = self.world.add_team(&faction);
        self.move_to(id, team);
    }
}

impl SpaceBattle {
    fn move_to(&mut self, id: i32, team: i32) {
        let Some(player) = self.world.player_mut(id) else { return };
        let was = player.team;
        player.team = team;
        if let Some(old) = self.world.team_mut(was) {
            old.players.retain(|&member| member != id);
        }
        if let Some(new) = self.world.team_mut(team)
            && !new.players.contains(&id)
        {
            new.players.push(id);
        }
    }
}
