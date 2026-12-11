//! A retreat going (`retreat.js`'s `go`, `flightFrame`, `stepFlight` and `finish`): the losses as it goes, and in space
//! the flight out, frame by frame, before the battle ends and what was left behind is taken from it.

use xml::Database;

use crate::retreat::{Flight, Phase, Retreat, RetreatBattle};

/// Frames a flight lasts where the battle sets none.
const FLIGHT_FRAMES: f64 = 89.0;
/// Frames before the units going are let go, one by one, and the frame they all stop moving.
const SLOW_FRAMES: f64 = 30.0;
/// The frame the player's station blows up.
const EXPLOSION_FRAME: f64 = 181.0;
/// How far each unit moves a frame until let go.
const SLOW_MOVE: f64 = 8.125;
/// Frames a second.
const FRAMES_A_SECOND: f64 = 30.0;

impl<P: Copy + PartialEq, E: Copy + PartialEq> Retreat<P, E> {
    /// The player's side goes (`go`): each unit going that carries no named hero is lost at the attrition's chance,
    /// less its protection; then it flies out where the battle flies, or the battle ends at once, all the player had
    /// taken from it, lost but for what went where a reinforcement point could take it, and what the battle keeps.
    pub(crate) fn go<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        player: P,
    ) {
        let attrition = self.attrition(battle, database, player) - self.mitigation(battle, database, player);
        self.done = true;
        self.active = None;
        battle.show(None);
        let Some(mut state) = self.state.take() else { return };
        let mut going = Vec::new();
        for entity in state.list.clone() {
            if !self.carries_named_hero(battle, database, entity, &mut Vec::new()) && battle.draw() < attrition {
                battle.remove(entity, true);
                state.list.retain(|&other| other != entity);
                continue;
            }
            if !battle.dead(entity) {
                going.push(entity);
            }
        }
        state.phase = Phase::Flight;
        if battle.flies() {
            let total = battle.camera_start(&state, &going).unwrap_or(FLIGHT_FRAMES);
            battle.flight_start(&state, &going);
            self.state = Some(state);
            let flight =
                Flight { player, list: going, frame: 0.0, released: 0.0, wait: 0.0, acc: 0.0, total, sounded: None };
            self.flight = Some(flight);
            if total <= 0.0 {
                self.finish(battle);
            }
            return;
        }
        let enemy = enemy_of(battle, player);
        battle.end(enemy, player);
        let kept = if battle.retreat_reachable(player) { going } else { Vec::new() };
        for entity in battle.everything(player) {
            let lost = !kept.contains(&entity) && !battle.kept_anyway(entity);
            battle.remove(entity, lost);
        }
        battle.flight_end(&state);
    }

    /// A frame of the flight out (`flightFrame`): for its first frames all going move slowly; then one by one, the
    /// faction's frames apart, each is let go at its full speed, told as it is; the player's station blows up at its
    /// frame. Whether the flight goes on.
    fn flight_frame<B: RetreatBattle<Player = P, Entity = E>>(&mut self, battle: &mut B, database: &Database) -> bool {
        let Some(flight) = self.flight.as_mut() else { return false };
        let faction = database.faction(&battle.faction_of(flight.player));
        let number =
            |tag: &str, otherwise: f64| faction.map_or(otherwise, |faction| faction.num(tag).unwrap_or(otherwise));
        let wait = number("Space_Retreat_Unit_Increment_Wait_Frames", 1.0);
        let fast = number("Space_Retreat_Flight_Move_Increment", 500.0);
        flight.frame += 1.0;
        battle.camera_frame(flight.frame);
        if flight.frame == EXPLOSION_FRAME {
            battle.explode(flight.player);
        }
        if flight.frame < FLIGHT_FRAMES {
            if flight.frame < SLOW_FRAMES {
                for &entity in &flight.list {
                    battle.move_by(entity, SLOW_MOVE);
                }
            } else {
                for (place, &entity) in flight.list.iter().enumerate() {
                    battle.move_by(entity, if place as f64 <= flight.released { fast } else { SLOW_MOVE });
                }
                let released = at(&flight.list, flight.released);
                if let Some(entity) = released
                    && flight.sounded != Some(flight.released)
                {
                    flight.sounded = Some(flight.released);
                    battle.released(entity);
                }
                flight.wait -= 1.0;
                if flight.wait <= 0.0 {
                    flight.released = js::min(flight.released + 1.0, flight.list.len() as f64 - 1.0);
                    flight.wait = wait;
                }
            }
        }
        flight.frame < flight.total
    }

    /// The flight flies on for the time, thirty frames a second (`stepFlight`), and finishes with its last.
    pub(crate) fn step_flight<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        seconds: f64,
    ) {
        let Some(flight) = self.flight.as_mut() else { return };
        flight.acc += seconds * FRAMES_A_SECOND;
        while let Some(flight) = self.flight.as_mut()
            && flight.acc >= 1.0
        {
            flight.acc -= 1.0;
            if !self.flight_frame(battle, database) {
                self.finish(battle);
                return;
            }
        }
    }

    /// The flight is over (`finish`): the battle ends, and all the player had is taken from it, lost but for what
    /// flew out.
    pub(crate) fn finish<B: RetreatBattle<Player = P, Entity = E>>(&mut self, battle: &mut B) {
        let Some(flight) = self.flight.take() else { return };
        battle.generic("retreat_complete");
        battle.camera_end();
        let enemy = enemy_of(battle, flight.player);
        battle.end(enemy, flight.player);
        for entity in battle.everything(flight.player) {
            battle.remove(entity, !flight.list.contains(&entity));
        }
        if let Some(state) = self.state.take() {
            battle.flight_end(&state);
        }
    }
}

/// The first side of another team than the player's.
fn enemy_of<B: RetreatBattle>(battle: &B, player: B::Player) -> Option<B::Player> {
    let team = battle.team_of(player);
    battle
        .players()
        .into_iter()
        .find(|&other| other != player && battle.is_side(other) && battle.team_of(other) != team)
}

/// What a list holds at a place given as a number, where it is a whole place within it.
fn at<E: Copy>(list: &[E], place: f64) -> Option<E> {
    (place >= 0.0 && place.fract() == 0.0).then(|| list.get(place as usize).copied()).flatten()
}
