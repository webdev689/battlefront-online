//! What a campaign's space battle holds beside its world as it is fought (the reference's `game` in
//! `spacecampaign.js`): its retreat ([`spaceRetreat`](crate::campaign_retreat)), its victory, the jumps out a story's
//! cinematic orders (`startCinematicRetreat`, `stepCinematicJumps`), and what it tells the client.

use tactical::{BattleKind, Retreat, RetreatDisabled, RetreatRules, TacticalVictory};
use xml::Database;

use crate::campaign_battle::CampaignBattle;
use crate::campaign_retreat::{Answering, CampaignTold};
use crate::numbers::truthy;
use crate::world::World;

/// Frames a second, as the reference counts its waits.
const FRAMES_A_SECOND: f64 = 30.0;
/// How far a ship in a cinematic moves a frame until it jumps, and the frames it flies once it has.
const CRUISE: f64 = 8.125;
const JUMP_FRAMES: f64 = 90.0;

/// A ship or squadron a cinematic sends out (`cinematicJumps`): by number, when it jumps, the frames it flies once
/// it has, and whether it has.
#[derive(Debug, Clone, PartialEq)]
pub struct CinematicJump {
    pub entity: u32,
    pub at: f64,
    pub left: f64,
    pub started: bool,
}

/// A campaign's space battle as it is fought: the attacker's and the defender's teams, the campaign's rules for
/// retreating (skirmish rules, and the factions it has stopped), the retreat, victory, the cinematic's jumps, and
/// what it has told since last asked.
#[derive(Debug, Clone)]
pub struct CampaignPlay {
    pub sides: [i32; 2],
    pub skirmish_rules: bool,
    pub disabled: RetreatDisabled,
    pub retreat: Retreat<i32, u32>,
    pub victory: TacticalVictory<i32>,
    pub jumps: Vec<CinematicJump>,
    pub told: Vec<CampaignTold>,
}

impl CampaignPlay {
    /// The battle's play from now (`spaceRetreat`'s set-up), with the factions that alone may retreat where the
    /// galaxy names them (its `sides`).
    #[must_use]
    pub fn new(world: &World, battle: &CampaignBattle, principals: Option<Vec<String>>, skirmish_rules: bool) -> Self {
        let rules = RetreatRules { kind: BattleKind::Space, campaign: true, principals };
        Self {
            sides: [battle.attacker.team, battle.defender.team],
            skirmish_rules,
            disabled: RetreatDisabled::default(),
            retreat: Retreat::new(rules, world.time),
            victory: TacticalVictory::new(),
            jumps: Vec::new(),
            told: Vec::new(),
        }
    }

    /// What it has told since last asked, oldest first.
    pub fn take_told(&mut self) -> Vec<CampaignTold> {
        std::mem::take(&mut self.told)
    }

    /// Acts on the retreat with the battle answering it.
    fn answer<R>(
        &mut self,
        world: &mut World,
        database: &Database,
        act: impl FnOnce(&mut Retreat<i32, u32>, &mut Answering<'_>) -> R,
    ) -> R {
        let Self { sides, skirmish_rules, disabled, retreat, victory, told, .. } = self;
        let mut answering =
            Answering { world, database, sides: *sides, skirmish_rules: *skirmish_rules, disabled, victory, told };
        act(retreat, &mut answering)
    }

    /// Whether a player may retreat now (`canRetreat`): 0 where they may, else why not.
    pub fn can_retreat(&mut self, world: &mut World, database: &Database, player: i32) -> u32 {
        self.answer(world, database, |retreat, battle| retreat.can_retreat(battle, database, player))
    }

    /// A player asks to retreat, or to stop their countdown (`request`): 0 where it began or stopped, else why not.
    pub fn request_retreat(&mut self, world: &mut World, database: &Database, player: i32) -> u32 {
        self.answer(world, database, |retreat, battle| retreat.request(battle, database, player))
    }

    /// The battle's step after the world's, of `dt` seconds: the retreat's, then the cinematic's jumps.
    pub fn step(&mut self, world: &mut World, database: &Database, dt: f64) {
        self.answer(world, database, |retreat, battle| retreat.step(battle, database, dt));
        self.step_jumps(world, database, dt);
    }

    /// A story's cinematic sends a player's ships out (`startCinematicRetreat`): each live one that is no structure,
    /// pad, station or under construction, after the seconds given and the faction's wait in frames apart.
    pub fn start_cinematic_retreat(&mut self, world: &World, database: &Database, player: i32, seconds: f64) {
        let Some(player) = world.players.iter().find(|other| other.id == player) else { return };
        if seconds.is_nan() || seconds < 0.0 {
            return;
        }
        let faction = database.faction(&player.faction_name);
        let wait =
            faction.map_or(1.0, |faction| faction.num("Space_Retreat_Unit_Increment_Wait_Frames").unwrap_or(1.0));
        let units = world.units.iter().filter(|unit| {
            unit.player == player.id
                && !unit.dead
                && !unit.is_structure
                && !unit.is_pad
                && !unit.is_station
                && !unit.under_construction
        });
        let squads = world.squads.iter().filter(|squad| squad.player == player.id && !squad.dead);
        let going = units.map(|unit| unit.id).chain(squads.map(|squad| squad.id));
        for (place, entity) in going.enumerate() {
            let at = world.time + (seconds * FRAMES_A_SECOND + place as f64 * wait) / FRAMES_A_SECOND;
            self.jumps.push(CinematicJump { entity, at, left: JUMP_FRAMES, started: false });
        }
    }

    /// The cinematic's ships fly on (`stepCinematicJumps`): a ship cruises along its heading until its time, then
    /// jumps, at its faction's flight speed, its sound played, and is gone once its frames are flown; a squadron's
    /// fighters fly by themselves. One that has died is let go.
    fn step_jumps(&mut self, world: &mut World, database: &Database, dt: f64) {
        let mut jumps = std::mem::take(&mut self.jumps);
        jumps.retain_mut(|jump| {
            let squad = world.squad_place(jump.entity);
            let unit = world.place_of(jump.entity);
            let dead =
                squad.map_or_else(|| unit.is_none_or(|place| world.units[place].dead), |at| world.squads[at].dead);
            if dead {
                return false;
            }
            let jumping = world.time >= jump.at;
            let faction = world.entity_player(jump.entity).and_then(|player| world.player(player));
            let faction = faction.and_then(|player| database.faction(&player.faction_name));
            let fast =
                faction.map_or(500.0, |faction| faction.num("Space_Retreat_Flight_Move_Increment").unwrap_or(500.0));
            if jumping && !jump.started {
                jump.started = true;
                for id in world.flown_by(jump.entity) {
                    if let Some(place) = world.place_of(id) {
                        world.units[place].retreat_flight = true;
                    }
                }
                let sound = world.jump_sound(database, jump.entity);
                if !sound.is_empty() {
                    let at = world.sound_place(jump.entity);
                    self.told.push(CampaignTold::Sound { sound, player: None, at });
                }
            }
            if let Some(place) = unit {
                let unit = &mut world.units[place];
                let heading = if truthy(unit.heading) { unit.heading } else { 0.0 };
                let step = if jumping { fast } else { CRUISE };
                unit.x += libm::cos(heading) * step * dt * FRAMES_A_SECOND;
                unit.y += libm::sin(heading) * step * dt * FRAMES_A_SECOND;
            }
            if !jumping {
                return true;
            }
            jump.left -= dt * FRAMES_A_SECOND;
            if jump.left > 0.0 {
                return true;
            }
            match (squad, unit) {
                (Some(at), _) => world.squads[at].dead = true,
                (None, Some(place)) => world.units[place].dead = true,
                (None, None) => {}
            }
            false
        });
        self.jumps = jumps;
    }
}
