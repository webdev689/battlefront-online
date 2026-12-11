//! The story, the AI and the client as `reference/galaxy/turn.mjs`'s stand-in game records them, for the turn's
//! comparisons (`landing`, `simulate`, `orders`).

use std::cell::{Cell, RefCell};

use galaxy::{ContrastList, Game, Told, TurnHooks, UnitPlace};
use serde_json::{Value, json};
use xml::Database;

use super::fight::{calls, on_land, type_name};
use super::{encoded, text};
use crate::cases::{list, number};

pub(super) struct Recorder<'a> {
    pub database: &'a Database,
    pub contrast: Vec<(String, ContrastList)>,
    pub story: bool,
    pub bounty_on: Option<bool>,
    /// The planets whose invasions the story bounces.
    pub bounced: Vec<bool>,
    pub calls: RefCell<Vec<Value>>,
    /// Whether the story holds the galaxy as it steps.
    pub holds_on_step: bool,
    /// Whether the story has locked the player's controls.
    pub locked: Cell<bool>,
}

impl<'a> Recorder<'a> {
    pub fn new(database: &'a Database, case: &Value, story: bool, bounced: Vec<bool>) -> Self {
        let contrast = list(&case["contrast"])
            .iter()
            .map(|entry| {
                let kinds = list(&entry[1]).iter().map(|pair| (text(&pair[0]).to_owned(), number(&pair[1]))).collect();
                (text(&entry[0]).to_owned(), ContrastList { types: Vec::new(), kinds })
            })
            .collect();
        let bounty_on = case["galaxy"]["bountyOn"].as_bool();
        Self {
            database,
            contrast,
            story,
            bounty_on,
            bounced,
            calls: RefCell::new(Vec::new()),
            holds_on_step: false,
            locked: Cell::new(false),
        }
    }

    /// The calls heard, but the client's refreshes.
    pub fn heard(&self) -> Value {
        json!(self.calls.borrow().iter().filter(|call| call[0].as_str() != Some("changed")).collect::<Vec<_>>())
    }

    fn push(&self, call: Value) {
        self.calls.borrow_mut().push(call);
    }
}

impl TurnHooks for Recorder<'_> {
    fn told(&self, told: Told) {
        let story = self.story;
        match told {
            Told::Fought { planet, sides, space, event } => {
                let made = calls(self.database, (planet, [sides.0.as_deref(), sides.1.as_deref()], story), &[event]);
                self.calls.borrow_mut().extend(if space { made } else { on_land(made) });
            }
            Told::Invalidated => self.push(json!(["invalidate"])),
            Told::Conflict { planet, sides, space } => {
                self.push(json!(["conflict", planet, sides.0, sides.1, space, true]))
            }
            Told::Presented { request, silent, .. } => self.push(json!(["present", request.planet, silent])),
            Told::Captured(capture) if story => self.push(json!(["captured", capture.planet, capture.old])),
            Told::Entered { owner, planet, raid, .. } if story => self.push(json!(["entered", planet, owner, raid])),
            Told::Bounced { owner, planet, .. } if story => self.push(json!(["bounced", planet, owner])),
            Told::Orbited(entry) => {
                let units: Vec<Value> =
                    entry.units.iter().map(|unit| type_name(self.database, Some(unit.kind))).collect();
                let owner = (!entry.owner.is_empty()).then_some(entry.owner.as_str());
                self.push(json!(["orbit", entry.planet, owner, units]));
            }
            Told::StartHyperspace { seat } if story => self.push(json!(["hyperspace", seat])),
            Told::Destroyed { dead, .. } if story => {
                for unit in dead {
                    self.push(json!(["sold", type_name(self.database, Some(unit.kind))]));
                }
            }
            Told::Left { seat, faction, taken } => {
                self.push(json!(["left", faction, seat, taken]));
                if taken {
                    self.push(json!(["reconcile"]));
                }
            }
            Told::Budget { faction, .. } => self.push(json!(["budget", faction])),
            Told::Logged(tally) => self.push(json!([
                "logged",
                tally.planet,
                tally.side,
                tally.mine,
                tally.theirs,
                tally.defenders,
                tally.won
            ])),
            Told::Sold(unit) if story => self.push(json!(["sold", type_name(self.database, Some(unit.kind))])),
            Told::Produced(built) => {
                for entry in &built.entered {
                    let units: Vec<Value> =
                        entry.units.iter().map(|unit| type_name(self.database, Some(unit.kind))).collect();
                    let owner = (!entry.owner.is_empty()).then_some(entry.owner.as_str());
                    self.push(json!(["orbit", entry.planet, owner, units]));
                }
            }
            _ => {}
        }
    }

    fn story(&self) -> bool {
        self.story
    }

    fn story_step(&self, game: &mut Game, seconds: f64, real: f64) {
        if self.story {
            self.push(json!(["story", encoded(seconds), false, encoded(real)]));
            if self.holds_on_step {
                game.holds = 1;
            }
        }
    }

    fn bounty_on(&self) -> Option<bool> {
        self.bounty_on
    }

    fn contrast(&self) -> Vec<(String, ContrastList)> {
        self.contrast.clone()
    }

    fn deferring(&self) -> bool {
        self.locked.get()
    }

    fn controls_locked(&self) -> bool {
        self.locked.get()
    }

    fn invasion_bounced(&self, planet: usize) -> bool {
        self.story && self.bounced.get(planet).copied().unwrap_or(false)
    }

    fn activate_slot(&self, game: &mut Game, unit: UnitPlace, planet: usize, owner: Option<&str>) -> bool {
        if self.story {
            self.push(json!(["activate", type_name(self.database, Some(game.galaxy.unit(unit).kind)), planet, owner]));
        }
        false
    }

    fn signal(&self, _game: &mut Game, _seat: Option<usize>, signal: &str, value: &str) {
        if self.story {
            self.push(json!(["signal", signal, value]));
        }
    }

    fn story_generic(&self, _game: &mut Game, event: &str) {
        if self.story {
            self.push(json!(["generic", event]));
        }
    }

    fn script_click(&self, _game: &mut Game, seat: usize, name: &str, native: bool) {
        self.push(json!(["ui", seat, name, native]));
    }

    fn neutralize_answer(&self, _game: &mut Game, faction: &str, (id, index): (i64, i64), gui: Option<&str>) {
        if self.story {
            self.push(json!(["choice", faction, id, index, gui]));
        }
    }
}
