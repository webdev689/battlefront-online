//! The space world as the script host runs on it (`sim.js`'s `World`, which the reference's host reads as
//! `game.world`), with the object database its types come from.

use std::rc::Rc;

use game::RuleMode;
use indexmap::IndexSet;
use xml::Database;

use space::{Order, OrderKind, Unit};

use crate::host::{Battle, PlayerInfo};
use crate::thing::{Body, Thing};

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

    /// A unit (`Unit`) or squadron (`Squad`) of the world: a squadron's members its live fighters, at height 0.
    fn thing(&self, id: u32) -> Option<Thing> {
        let ordered = |order: &Order| order.kind != OrderKind::Idle;
        let attacking = |order: &Order| order.target.filter(|_| order.kind == OrderKind::Attack);
        if let Some(unit) = self.world.unit(id) {
            return Some(Thing {
                id,
                kind: unit.kind,
                squad: false,
                owner: unit.pad_owner.filter(|_| unit.is_pad).unwrap_or(unit.player),
                place: [unit.x, unit.y, if unit.z.is_nan() { 0.0 } else { unit.z }],
                dead: unit.dead,
                selectable: unit.selectable,
                ordered: ordered(&unit.order),
                attack_target: attacking(&unit.order),
                squadron: unit.wing.map(|wing| wing.squad),
                carrier: unit.carrier,
                members: vec![self.body(unit)],
            });
        }
        let squad = self.world.squad(id)?;
        let fighters = squad.fighters.iter().filter_map(|&fighter| self.world.unit(fighter));
        Some(Thing {
            id,
            kind: squad.kind,
            squad: true,
            owner: squad.player,
            place: [squad.x, squad.y, 0.0],
            dead: squad.dead,
            selectable: true,
            ordered: ordered(&squad.order),
            attack_target: attacking(&squad.order),
            squadron: None,
            carrier: squad.carrier,
            members: fighters.map(|unit| self.body(unit)).collect(),
        })
    }

    /// The station of the player's team (`station`) where it lives.
    fn station(&self, player: i32) -> Option<u32> {
        let team = self.world.team(self.world.player(player)?.team)?;
        team.station.filter(|&station| self.world.unit(station).is_some_and(|unit| !unit.dead))
    }
}

impl SpaceBattle {
    fn body(&self, unit: &Unit) -> Body {
        Body {
            id: unit.id,
            kind: unit.kind,
            dead: unit.dead,
            health_fraction: unit.health_fraction(),
            health: unit.health,
            to_kill: unit.to_kill(),
            shield: unit.shield,
            max_shield: unit.max_shield,
            damage_rate: self.world.damage_rate(unit),
            target: unit.target,
            engines_online: unit.engine_alive(),
            in_nebula: unit.fields.nebula,
            in_asteroids: unit.fields.asteroids,
            in_ion_storm: unit.fields.ion,
            jumping: unit.hyper.is_some(),
            speed: unit.speed,
            max_speed: unit.max_speed,
        }
    }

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
