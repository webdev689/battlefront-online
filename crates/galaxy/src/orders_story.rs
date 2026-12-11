//! The story's orders as the room runs them (`galacticnet.js`'s `runCommand`: `select`, `zoom`, `ui`, `dialog`,
//! `choice`), the dialogs a game of several humans waits on (`galactic.js`'s `holdForDialog`, `dialogDone`), and the
//! computer taking over a side as its player leaves (`takeOver`). What the story does with each is its own, through
//! [`TurnHooks`].

use xml::Database;

use crate::game::Game;
use crate::orders::Order;
use crate::record::key;
use crate::turn::{Told, TurnHooks};

impl Game {
    /// Runs a story's order for a seat: a planet selected or zoomed (`storySelect`, `storyZoom`) where there is one at
    /// the place, read as a 32-bit whole number, none as 0 (`p | 0`); a button clicked (`scriptClick`); a dialog read
    /// (`dialogDone`); a choice of heroes answered (`neutralizeAnswer`). Others are not the story's.
    pub(crate) fn story_order(&mut self, hooks: &dyn TurnHooks, (seat, faction): (usize, &str), order: Order) {
        #[expect(clippy::cast_possible_truncation, reason = "`p | 0` keeps the low 32 bits")]
        let planet = |place: Option<i64>| usize::try_from(place.unwrap_or(0) as i32).ok();
        let planets = self.galaxy.planets.len();
        match order {
            Order::Select { planet: place } => {
                if let Some(planet) = planet(place).filter(|&planet| planet < planets) {
                    let name = self.galaxy.planets[planet].name.clone();
                    hooks.signal(self, Some(seat), "STORY_SELECT_PLANET", &name);
                }
            }
            Order::Zoom { planet: place, out } => {
                if let Some(planet) = planet(place).filter(|&planet| planet < planets) {
                    let name = self.galaxy.planets[planet].name.clone();
                    let signal = if out { "STORY_ZOOM_OUT_PLANET" } else { "STORY_ZOOM_INTO_PLANET" };
                    hooks.signal(self, Some(seat), signal, &name);
                }
            }
            Order::Ui { name, native } => hooks.script_click(self, seat, &name, native),
            Order::Dialog { id: Some(id) } => self.dialog_done(hooks, seat, id),
            Order::Choice { id, index, gui } => hooks.neutralize_answer(self, faction, (id, index), gui.as_deref()),
            _ => {}
        }
    }

    /// Holds the galaxy for a story dialog until the human seats of its audience still playing have read it
    /// (`holdForDialog`): only in a game of several humans, for a dialog with an id, and where any seat reads it.
    pub fn hold_for_dialog(&mut self, id: i64, audience: Option<&str>) {
        if !self.setup.net || id == 0 {
            return;
        }
        let audience = key(audience);
        let seats: Vec<usize> = self
            .setup
            .seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| seat.human && !seat.left && key(Some(&seat.faction)) == audience)
            .map(|(at, _)| at)
            .collect();
        if !seats.is_empty() {
            self.dialogs.insert(id, seats);
        }
    }

    /// A seat has read a dialog (`dialogDone`): once every seat held for it has, the hold goes and the story closes
    /// its dialog.
    pub fn dialog_done(&mut self, hooks: &dyn TurnHooks, seat: usize, id: i64) {
        let Some(waiting) = self.dialogs.get_mut(&id) else { return };
        waiting.retain(|&held| held != seat);
        if !waiting.is_empty() {
            return;
        }
        self.dialogs.shift_remove(&id);
        hooks.story_generic(self, "close_story_dialog");
    }

    /// A seat's player has left (`takeOver`): the seat is gone, and has read every dialog held for it. Where another
    /// human still plays its side, the battle rooms are told it left; else its side is no longer human, the computer
    /// named by its faction's Basic_AI plays it, and the battle rooms and the AI are told. Whether a computer took
    /// over; nothing for a seat with no faction. The room calls it as a seat first leaves, before its order to leave.
    pub fn take_over(&mut self, database: &Database, hooks: &dyn TurnHooks, seat: usize) -> bool {
        let Some(faction) = self.setup.seats.get(seat).map(|at| at.faction.clone()).filter(|name| !name.is_empty())
        else {
            return false;
        };
        let id = faction.to_uppercase();
        self.setup.seats[seat].left = true;
        let held: Vec<i64> =
            self.dialogs.iter().filter(|(_, waiting)| waiting.contains(&seat)).map(|(&id, _)| id).collect();
        for dialog in held {
            self.dialog_done(hooks, seat, dialog);
        }
        let others = self.setup.seats.iter().any(|at| at.human && !at.left && at.faction.to_uppercase() == id);
        if others {
            hooks.told(Told::Left { seat, faction, taken: false });
            return false;
        }
        if let Some(humans) = &mut self.galaxy.humans {
            humans.retain(|human| *human != id);
        }
        let player = self.galaxy.players.iter_mut().find(|player| player.faction.to_uppercase() == id);
        let computer = player.is_some_and(|player| {
            player.ai = database
                .faction(&player.faction)
                .map(|named| named.str("Basic_AI").to_owned())
                .filter(|ai| !ai.is_empty());
            player.ai.is_some()
        });
        hooks.told(Told::Left { seat, faction, taken: true });
        computer
    }
}
