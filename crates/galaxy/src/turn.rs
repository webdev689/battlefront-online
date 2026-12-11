//! What the turn asks of and tells the story, the AI, the battle rooms and the client (`galactic.js`'s calls out of
//! its rules): asked through [`TurnHooks`], told in order as [`Told`].

use crate::autoresolve::Contrast;
use crate::battle_result::BattleTally;
use crate::battles::{BattleRequest, Engagement};
use crate::battles_fight::{Fought, Resolved};
use crate::corruption_step::CorruptionChanged;
use crate::economy::Payment;
use crate::fleets::AiRoutes;
use crate::forces::OrbitEntry;
use crate::game::Game;
use crate::hero_respawn::Respawned;
use crate::orders_panel::Picked;
use crate::politics::Capture;
use crate::queue::Built;
use crate::record::{GalacticUnit, Galaxy, UnitPlace};
use crate::victory::Winner;

/// A battle's attacker and defender.
pub type Sides = (Option<String>, Option<String>);

/// What the turn tells, in order: fighting at a planet (its sides, whether in space, and what fighting told), the AI's conflict as a battle begins
/// (`plans.conflict`), a battle begun for a battle room to fight (`startBattle`), a battle waiting put to its player
/// (the prompt, `show`) or to a vote (`openVote`), and an auto-resolved battle's outcome to present, silently where an
/// overrun (`present`), and the AI's plans to be worked out again (`ai.invalidate`). As the galaxy steps: the incomes
/// paid (for the AI), corruption changed, a planet captured by politics (for the story), heroes found by detection,
/// what production did, a fleet bounced off a restricted planet or entering orbit (its id, and the planet it raids),
/// heroes come back, and the campaign won. As orders run: a fleet entering orbit, a seat's jump begun, a unit sold.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    Fought {
        planet: usize,
        sides: Sides,
        space: bool,
        event: Fought,
    },
    Conflict {
        planet: usize,
        sides: (Option<String>, Option<String>),
        space: bool,
    },
    BattleBegun(Engagement),
    Prompted(Engagement),
    VoteOpened(Engagement),
    Presented {
        request: BattleRequest,
        resolved: Box<Resolved>,
        silent: bool,
    },
    Invalidated,
    Income(Vec<Payment>),
    Corrupted(Vec<CorruptionChanged>),
    Captured(Capture),
    Detected(Vec<GalacticUnit>),
    Produced(Box<Built>),
    Bounced {
        fleet: Option<u32>,
        owner: Option<String>,
        planet: usize,
    },
    Entered {
        fleet: Option<u32>,
        owner: Option<String>,
        planet: usize,
        raid: Option<usize>,
    },
    Respawned(Vec<Respawned>),
    Won(Winner),
    /// A fleet entered orbit as an order sent companies up (`onOrbit`, the story's `fleetEntered`).
    Orbited(OrbitEntry),
    /// A seat's side began a jump it ordered (the story's `start_hyperspace`, as that seat's side).
    StartHyperspace {
        seat: usize,
    },
    /// A unit sold, for the story to mark its object dead.
    Sold(Box<GalacticUnit>),
    /// A hero's pick from its panel at a planet, and what it did (for the story's despawns and the client's word).
    Picked {
        actor: Box<GalacticUnit>,
        planet: usize,
        picked: Picked,
    },
    /// A planet destroyed, and what died there, for the story to mark its objects dead, and whether its events of a
    /// planet destroyed fire (`notify`; not where a battle destroyed it).
    Destroyed {
        planet: usize,
        dead: Vec<GalacticUnit>,
        notify: bool,
    },
    /// A fought battle's losses as the seat sees them, for the galaxy's log (`logBattle`).
    Logged(BattleTally),
    /// A computer faction's credits after a battle, for its budget (`applyTacticalCredits`): its id in capitals, the
    /// parts spent by budget category, and the change spread by the categories' weights.
    Budget {
        faction: String,
        parts: Vec<(String, f64)>,
        delta: f64,
    },
    /// A seat's player left (`takeOver`), for the battle rooms (`mpBattles.left`) and, where the computer took the
    /// side over, the AI (`ai.reconcile`).
    Left {
        seat: usize,
        faction: String,
        taken: bool,
    },
}

/// What the turn asks of the story, the AI and the client: whether a story runs and its bounties are on
/// (`story.bountyOn`), the AI's contrast table and routes, whether a battle waiting must wait for the story (controls
/// locked or a movie playing), whether a story's linked battle waits, whether the story lets a fleet into a
/// restricted planet (`storyEntry`), and whether it bounces an invasion of a planet (`invasionBounced`). Each is told what the turn did through `told`.
pub trait TurnHooks {
    fn told(&self, told: Told);

    fn story(&self) -> bool {
        false
    }

    fn bounty_on(&self) -> Option<bool> {
        None
    }

    fn contrast(&self) -> Contrast {
        Contrast::default()
    }

    fn routes(&self) -> Option<&dyn AiRoutes> {
        None
    }

    fn deferring(&self) -> bool {
        false
    }

    fn linked_tactical(&self) -> bool {
        false
    }

    fn entry_allowed(&self, _fleet: usize, _planet: usize) -> bool {
        false
    }

    fn invasion_bounced(&self, _planet: usize) -> bool {
        false
    }

    /// Whether the story has locked the player's controls (`controlsLocked`).
    fn controls_locked(&self) -> bool {
        false
    }

    /// The story's step (`story.update`, then `storyMoviesDone`): the game time it runs, and its own frame's.
    fn story_step(&self, _game: &mut Game, _seconds: f64, _real: f64) {}

    /// The AI's step (`ai.update`).
    fn ai_update(&self, _galaxy: &mut Galaxy, _seconds: f64) {}

    /// The story activating a unit's ability slot as its owner (`activateSlot`), offering a human's panel through
    /// [`Game::offer_panel`]; whether it did.
    fn activate_slot(&self, _game: &mut Game, _unit: UnitPlace, _planet: usize, _owner: Option<&str>) -> bool {
        false
    }

    /// A signal to the story (`story.signal`) with its value; given a seat, as that seat's side where it shares the
    /// story's (`storyPartner`, `asStorySide`).
    fn signal(&self, _game: &mut Game, _seat: Option<usize>, _signal: &str, _value: &str) {}

    /// A story's generic event (`story.generic`).
    fn story_generic(&self, _game: &mut Game, _event: &str) {}

    /// A seat's click on a button of the story's screen (`scriptClick`), native where one of the galaxy screen's own.
    fn script_click(&self, _game: &mut Game, _seat: usize, _name: &str, _native: bool) {}

    /// A faction's answer to the story's choice of heroes to neutralize (`neutralizeAnswer`): the choice's id and the
    /// row picked, and the button clicked.
    fn neutralize_answer(&self, _game: &mut Game, _faction: &str, _choice: (i64, i64), _gui: Option<&str>) {}
}
