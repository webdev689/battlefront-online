//! The room's game of galactic conquest (`galactic.js`'s `GalacticGame`, the state its rules read): the galaxy, its
//! battles, the battle waiting for players and the one under way, the pause, victory, the deal of units' names, and
//! who is human and playing as whom. What the reference's game holds for drawing, sound and input is the client's.

use game::UnitNames;
use xml::{CampaignData, Database, Object};

use indexmap::IndexMap;

use crate::battles::{Battles, Engagement};
use crate::forces::is_human_faction;
use crate::movement::{MoveHooks, MoveOrder, Moved, order_move};
use crate::orders_panel::PanelRows;
use crate::panel::PanelOffers;
use crate::pause::Pause;
use crate::pending::{Pending, PendingContext, Seat, playable};
use crate::record::Galaxy;
use crate::victory::Victory;

/// How a battle waiting for players is settled: the reference's prompt on one machine (the galaxy paused, no time
/// limit; `begin`), or its vote of the human seats (`netBegin`), timed by AutoResolveVoteDefaultTimeOut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattlePath {
    Prompt,
    Vote,
}

/// How the game was set up (`setup`): its seats, whether the campaign is for one player, whether it is a game of
/// several humans (the reference's network game, `net`), the path a lone human's battles take, the lobby's
/// auto-resolve option (`options.autoResolve`, 2 where not given) and the player's own (`autoResolveOption`).
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub seats: Vec<Seat>,
    pub single_player_campaign: bool,
    pub net: bool,
    /// Open for the owner: whether a lone human's battle takes the prompt or the vote. The room says which.
    pub lone_human: BattlePath,
    pub auto_resolve: Option<f64>,
    pub auto_resolve_option: bool,
}

/// The game: its galaxy, the battles found and fought, the battle waiting for players (`waiting`, put to them by a
/// prompt or a vote, the vote's count in [`Pending`]) and one deferred for the story, the battle under way (`battle`), the pause and the story's holds
/// on it, victory and whether the campaign is over, the faction the turn acts as (`me`), and the deal of units' names.
#[derive(Debug, Clone)]
pub struct Game {
    pub galaxy: Galaxy,
    pub battles: Battles,
    pub pending: Pending,
    pub waiting: Option<Engagement>,
    /// Whether the prompt shown offers only fighting (`name`, the story's shell), as it was when shown.
    pub fight_only: bool,
    pub deferred: Option<Engagement>,
    /// An auto-resolved battle's outcome being presented (`resolution`), on one machine.
    pub presenting: bool,
    pub battle: Option<Engagement>,
    pub pause: Pause,
    pub holds: u32,
    pub victory: Victory,
    pub over: bool,
    pub me: Option<String>,
    pub names: UnitNames,
    pub setup: Setup,
    /// The host's seat in a game of several humans (`hostPlayer`), whose settings alone count; none where unknown.
    pub host: Option<usize>,
    /// What human panels offered heroes, by the heroes' ids (`panelOffers`).
    pub panels: PanelOffers<u32, PanelRows>,
    /// The story dialogs held for, by id, and the seats still to read each (`holds`).
    pub dialogs: IndexMap<i64, Vec<usize>>,
}

impl Game {
    /// A game of a galaxy as it starts or was saved, every planet to be looked at for battles, acting as the galaxy's
    /// active faction as the database names it, else the first player's (`start`'s `me`).
    #[must_use]
    pub fn new(galaxy: Galaxy, database: &Database, campaign: &Object<'_>, setup: Setup, names: UnitNames) -> Self {
        let me = database
            .faction(&galaxy.active)
            .map(|faction| faction.name().to_owned())
            .or_else(|| galaxy.players.first().map(|player| player.faction.clone()));
        let victory = Victory::new(&galaxy, database, campaign, None);
        let battles = Battles::new(&galaxy);
        Self {
            galaxy,
            battles,
            pending: Pending::default(),
            waiting: None,
            fight_only: false,
            deferred: None,
            presenting: false,
            battle: None,
            pause: Pause::default(),
            holds: 0,
            victory,
            over: false,
            me,
            names,
            setup,
            host: None,
            panels: PanelOffers::default(),
            dialogs: IndexMap::new(),
        }
    }

    /// Whether a human plays a faction (`isHuman`).
    #[must_use]
    pub fn is_human(&self, faction: Option<&str>) -> bool {
        is_human_faction(&self.galaxy, faction.unwrap_or_default())
    }

    /// Whether the human sides given may fight a battle (`playable`).
    #[must_use]
    pub fn playable(&self, humans: &[String]) -> bool {
        playable(&self.setup.seats, self.setup.single_player_campaign, humans)
    }

    /// Whether a battle is under way or waits for players (`busy`), one is deferred for the story, or an outcome is
    /// being presented.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.battle.is_some() || self.waiting.is_some() || self.deferred.is_some() || self.presenting
    }

    /// An auto-resolved outcome presented (`finish`): the game busy with it no longer, and its pause let go. The room
    /// presents it as the step that resolved it ends.
    pub fn presented(&mut self) {
        if core::mem::take(&mut self.presenting) {
            self.pause.pause(false);
        }
    }

    /// Whether the story holds the galaxy (`held`): its pauses and the dialogs waited on.
    #[must_use]
    pub fn held(&self) -> bool {
        self.holds > 0 || !self.dialogs.is_empty()
    }

    /// The path a battle waiting for players takes: the vote in a game of several humans, else the setup's.
    #[must_use]
    pub fn battle_path(&self) -> BattlePath {
        if self.setup.net { BattlePath::Vote } else { self.setup.lone_human }
    }

    /// Runs `act` as a faction (`asFaction`): the turn acts as it, then as before.
    pub fn as_faction<T>(&mut self, faction: Option<&str>, act: impl FnOnce(&mut Self) -> T) -> T {
        let text = |name: Option<&str>| name.unwrap_or("null").to_uppercase();
        if text(faction) == text(self.me.as_deref()) {
            return act(self);
        }
        let me = core::mem::replace(&mut self.me, faction.map(str::to_owned));
        let done = act(self);
        self.me = me;
        done
    }

    /// What a battle waiting reads of the game.
    #[must_use]
    pub fn pending_context<'a>(
        &'a self,
        data: (&'a Database, &'a CampaignData),
        linked_tactical: bool,
    ) -> PendingContext<'a> {
        PendingContext {
            galaxy: &self.galaxy,
            data,
            seats: &self.setup.seats,
            me: self.me.as_deref().unwrap_or_default(),
            single_player_campaign: self.setup.single_player_campaign,
            auto_resolve: self.setup.auto_resolve,
            linked_tactical,
        }
    }

    /// Moves a fleet (`moveFleet`), not while busy: its units' abilities waiting for it to arrive and its raid are
    /// dropped, and it is ordered on by a human's route where it is the turn's faction's. The story's
    /// `start_hyperspace` is the caller's, where it moved.
    pub fn move_fleet(
        &mut self,
        data: (&Database, &CampaignData),
        (fleet, to): (usize, usize),
        (slot, path): (Option<u32>, Option<Vec<usize>>),
        hooks: &MoveHooks<'_>,
    ) -> Moved {
        if self.busy() {
            return Moved::Refused;
        }
        let mover = &mut self.galaxy.fleets[fleet];
        for unit in &mut mover.units {
            unit.pending_ability = None;
        }
        mover.raid = None;
        let human = mover.owner == self.me;
        let order = MoveOrder { human: Some(human), path, ..MoveOrder::default() };
        order_move(&mut self.galaxy, data, (fleet, to), None, (slot, &order), hooks)
    }
}
