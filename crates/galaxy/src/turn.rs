//! What the turn asks of and tells the story, the AI, the battle rooms and the client (`galactic.js`'s calls out of
//! its rules): asked through [`TurnHooks`], told in order as [`Told`].

use crate::autoresolve::Contrast;
use crate::battles::{BattleRequest, Engagement};
use crate::battles_fight::{Fought, Resolved};
use crate::fleets::AiRoutes;

/// What the turn tells, in order: fighting at a planet (what fighting told), the AI's conflict as a battle begins
/// (`plans.conflict`), a battle begun for a battle room to fight (`startBattle`), a battle waiting put to its player
/// (the prompt, `show`) or to a vote (`openVote`), and an auto-resolved battle's outcome to present, silently where an
/// overrun (`present`), and the AI's plans to be worked out again (`ai.invalidate`).
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    Fought { planet: usize, event: Fought },
    Conflict { planet: usize, sides: (Option<String>, Option<String>), space: bool },
    BattleBegun(Engagement),
    Prompted(Engagement),
    VoteOpened(Engagement),
    Presented { request: BattleRequest, resolved: Box<Resolved>, silent: bool },
    Invalidated,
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
}
