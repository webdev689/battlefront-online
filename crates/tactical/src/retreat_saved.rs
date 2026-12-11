//! A retreat as a saved battle keeps it (`retreat.js`'s `snapshot`, `restore` and `beginWith`), and the factions a
//! campaign has stopped retreating (its disabled list, which the reference keeps for the page and a saved campaign
//! keeps; here whoever holds the campaign keeps it).

use xml::Database;

use crate::retreat::{Countdown, Flight, Phase, Retreat, RetreatBattle, key};

/// A countdown as saved: the player by their place among the battle's players, the seconds left and what goes.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCountdown<E> {
    pub player: Option<usize>,
    pub left: f64,
    pub list: Vec<E>,
}

/// A flight as saved: the player by their place, what flies, and how far it has flown.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFlight<E> {
    pub player: Option<usize>,
    pub list: Vec<E>,
    pub frame: f64,
    pub released: f64,
    pub wait: f64,
    pub acc: f64,
    pub total: f64,
}

/// A battle's retreats as saved (`snapshot`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedRetreat<E> {
    pub start: f64,
    pub done: bool,
    pub countdown: Option<SavedCountdown<E>>,
    pub flight: Option<SavedFlight<E>>,
}

impl<P: Copy + PartialEq, E: Copy + PartialEq> Retreat<P, E> {
    /// The retreats as a saved battle keeps them (`snapshot`).
    #[must_use]
    pub fn snapshot<B: RetreatBattle<Player = P, Entity = E>>(&self, battle: &B) -> SavedRetreat<E> {
        let players = battle.players();
        let place = |player: P| players.iter().position(|&other| other == player);
        let countdown = self.active.as_ref().map(|active| SavedCountdown {
            player: place(active.player),
            left: active.left,
            list: self.state.as_ref().map(|state| state.list.clone()).unwrap_or_default(),
        });
        let flight = self.flight.as_ref().map(|flight| SavedFlight {
            player: place(flight.player),
            list: flight.list.clone(),
            frame: flight.frame,
            released: flight.released,
            wait: flight.wait,
            acc: flight.acc,
            total: flight.total,
        });
        SavedRetreat { start: self.start, done: self.done, countdown, flight }
    }

    /// The retreats as saved, taken up again (`restore`): what has died since is left out, a countdown shown again
    /// and a flight's camera readied again, flying no less long than saved.
    pub fn restore<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        saved: &SavedRetreat<E>,
    ) {
        let players = battle.players();
        self.start = saved.start;
        self.done = saved.done;
        let player_at = |place: Option<usize>| place.and_then(|place| players.get(place).copied());
        if let Some(countdown) = &saved.countdown
            && let Some(player) = player_at(countdown.player)
        {
            let text = self.tag(battle, database, player, "Countdown_Text_ID");
            let color = self.tag(battle, database, player, "Countdown_Color_RGBA");
            self.active = Some(Countdown { player, left: countdown.left, text, color });
            let list = countdown.list.iter().copied().filter(|&entity| !battle.dead(entity)).collect();
            self.begin(battle, player, list);
            battle.show(self.line());
        }
        if let Some(flight) = &saved.flight
            && let Some(player) = player_at(flight.player)
        {
            let list: Vec<E> = flight.list.iter().copied().filter(|&entity| !battle.dead(entity)).collect();
            self.begin(battle, player, list.clone());
            let Some(state) = self.state.as_mut() else { return };
            state.phase = Phase::Flight;
            let total = battle.camera_start(state, &list).unwrap_or(flight.total);
            battle.flight_start(state, &list);
            self.flight = Some(Flight {
                player,
                list,
                frame: flight.frame,
                released: flight.released,
                wait: flight.wait,
                acc: flight.acc,
                total: js::max(total, flight.total),
                sounded: None,
            });
        }
    }
}

/// The factions a campaign has stopped retreating (the reference's disabled list), as compared: each once, in the
/// order first stopped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetreatDisabled {
    factions: Vec<String>,
}

impl RetreatDisabled {
    /// The list as saved (`retreatDisabledList`).
    #[must_use]
    pub fn list(&self) -> &[String] {
        &self.factions
    }

    /// The list as a saved campaign gives it (`setRetreatDisabledList`).
    pub fn set_list(&mut self, list: &[String]) {
        self.factions.clear();
        for faction in list {
            self.set(faction, true);
        }
    }

    /// Stops a faction retreating, or lets it again (`setRetreatDisabled`).
    pub fn set(&mut self, faction: &str, on: bool) {
        let faction = key(faction);
        if on {
            if !self.factions.contains(&faction) {
                self.factions.push(faction);
            }
        } else {
            self.factions.retain(|other| *other != faction);
        }
    }

    /// Whether a faction may not retreat (`retreatDisabled`).
    #[must_use]
    pub fn contains(&self, faction: &str) -> bool {
        self.factions.contains(&key(faction))
    }
}
