//! A battle waiting for its players, begun and settled as the game runs it (`galacticpending.js`'s `begin`, `show`,
//! `click`, `resolve`, `fight`, `tick` and the vote's `netBegin`, `answer` and `left`; `galactic.js`'s `startBattle`
//! as it bears on the rules). Its dialogs, sounds, music and the outcome's presenting are the client's.

use xml::{CampaignData, Database};

use crate::battles::{BattleRequest, BattleTurn, Battles, Engagement, TurnState};
use crate::battles_fight::{FightContext, Fought};
use crate::game::{BattlePath, Game, Setup};
use crate::movement::MoveHooks;
use crate::pause::Pause;
use crate::pending::{Choice, Decision, Pending, PendingContext};
use crate::record::Galaxy;
use crate::turn::{Sides, Told, TurnHooks};
use crate::turn_fleets::merge_fleets;
use crate::victory::Victory;

type Data<'a> = (&'a Database, &'a CampaignData);

/// The request a battle waiting is saved and voted on as.
pub(crate) fn request_of(engagement: &Engagement) -> BattleRequest {
    BattleRequest {
        planet: engagement.planet,
        attacker: engagement.attacker.clone(),
        defender: engagement.defender.clone(),
        land: engagement.land,
        raid: engagement.raid,
        ids: engagement.invasion_ids.clone().unwrap_or_default(),
    }
}

fn engagement_of(request: BattleRequest) -> Engagement {
    let invasion_ids = (!request.ids.is_empty()).then_some(request.ids);
    Engagement {
        planet: request.planet,
        attacker: request.attacker,
        defender: request.defender,
        land: request.land,
        raid: request.raid,
        invasion_ids,
        ..Engagement::default()
    }
}

/// The parts of the game a battle waiting changes, apart from the galaxy and the battles' bookkeeping, which the
/// battles' step holds as it begins one: the battles fought (`fighting`), the pending battle, the battle under way,
/// the pause and victory.
pub(crate) struct GameTurn<'a> {
    pub(crate) fighting: &'a mut Battles,
    pub(crate) pending: &'a mut Pending,
    pub(crate) waiting: &'a mut Option<Engagement>,
    pub(crate) fight_only: &'a mut bool,
    pub(crate) deferred: &'a mut Option<Engagement>,
    pub(crate) presenting: &'a mut bool,
    pub(crate) battle: &'a mut Option<Engagement>,
    pub(crate) pause: &'a mut Pause,
    pub(crate) victory: &'a mut Victory,
    pub(crate) setup: &'a Setup,
    pub(crate) me: &'a Option<String>,
    pub(crate) humans: (Option<Vec<String>>, String),
    pub(crate) data: Data<'a>,
    pub(crate) hooks: &'a dyn TurnHooks,
}

fn human(humans: &(Option<Vec<String>>, String), faction: Option<&str>) -> bool {
    let id = faction.unwrap_or_default().to_uppercase();
    !id.is_empty()
        && match &humans.0 {
            Some(list) => list.contains(&id),
            None => id == humans.1.to_uppercase(),
        }
}

impl Game {
    /// The parts a battle waiting changes, its fighting done with the game's own battles.
    pub(crate) fn turn<'a>(&'a mut self, data: Data<'a>, hooks: &'a dyn TurnHooks) -> (&'a mut Galaxy, GameTurn<'a>) {
        let Self {
            galaxy,
            battles,
            pending,
            waiting,
            fight_only,
            deferred,
            presenting,
            battle,
            pause,
            victory,
            setup,
            me,
            ..
        } = self;
        let humans = (galaxy.humans.clone(), galaxy.active.clone());
        let turn = GameTurn {
            fighting: battles,
            pending,
            waiting,
            fight_only,
            deferred,
            presenting,
            battle,
            pause,
            victory,
            setup,
            me,
            humans,
            data,
            hooks,
        };
        (galaxy, turn)
    }

    /// Where the turn stands, for the battles.
    pub(crate) fn turn_state(&self) -> TurnState {
        TurnState { paused: self.pause.paused, battle: self.battle.is_some(), busy: self.busy(), pending: true }
    }

    /// Begins a battle that waits for a player (`pendingBattle.begin`). Whether it began.
    pub fn begin(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, engagement: Engagement) -> bool {
        let (galaxy, mut turn) = self.turn(data, hooks);
        turn.begin(galaxy, engagement)
    }

    /// Engages a battle for a player (`battles.engage`): the companies sent found, then begun. Whether it began.
    pub fn engage(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, engagement: Engagement) -> bool {
        let state = self.turn_state();
        let (galaxy, mut turn) = self.turn(data, hooks);
        Battles::engage(galaxy, data.0, (&mut turn, state), engagement)
    }

    /// The player's answer to the prompt (`click`): fought, the galaxy let go; or auto-resolved, held until presented,
    /// where the prompt offered it (not where it could only be fought when shown).
    pub fn choose(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, choice: Choice) -> bool {
        if self.battle_path() == BattlePath::Vote {
            return false;
        }
        let Some(engagement) = self.waiting.take() else { return false };
        let (galaxy, mut turn) = self.turn(data, hooks);
        if choice == Choice::Resolve && *turn.fight_only {
            *turn.waiting = Some(engagement);
            return false;
        }
        match choice {
            Choice::Fight => {
                turn.pause.pause(false);
                turn.fight(galaxy, engagement)
            }
            Choice::Resolve => turn.resolve(galaxy, engagement, true, false),
        }
    }

    /// A seat's answer to the vote (`answer`), settled once all have answered.
    pub fn answer(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, (seat, id): (usize, u32), choice: Choice) {
        let (galaxy, mut turn) = self.turn(data, hooks);
        let context = turn.context(galaxy);
        let decision = turn.pending.answer(&context, (seat, id), choice);
        turn.decide(galaxy, decision);
    }

    /// A seat left the vote (`left`), its side with it where it left the game.
    pub fn left(&mut self, data: Data<'_>, hooks: &dyn TurnHooks, (seat, faction): (usize, &str), gone: bool) {
        let (galaxy, mut turn) = self.turn(data, hooks);
        let context = turn.context(galaxy);
        let decision = turn.pending.left(&context, (seat, faction), gone);
        turn.decide(galaxy, decision);
    }

    /// A step of the battle waiting (`tick`): one deferred for the story begins once it need wait no longer, and the
    /// vote counts the step unless the story holds the galaxy.
    pub fn tick(&mut self, data: Data<'_>, hooks: &dyn TurnHooks) {
        let held = self.held();
        let (galaxy, mut turn) = self.turn(data, hooks);
        if turn.deferred.is_some() && !hooks.deferring() {
            let waiting = turn.deferred.take().expect("deferred");
            turn.begin(galaxy, waiting);
        }
        let context = turn.context(galaxy);
        let decision = turn.pending.tick(&context, held);
        turn.decide(galaxy, decision);
    }
}

impl GameTurn<'_> {
    fn voting(&self) -> bool {
        self.setup.net || self.setup.lone_human == BattlePath::Vote
    }

    /// What the battle waiting reads of the game; the parts are references the turn holds, apart from itself.
    fn context<'b>(&self, galaxy: &'b Galaxy) -> PendingContext<'b>
    where
        Self: 'b,
    {
        let (setup, me): (&'b Setup, &'b Option<String>) = (self.setup, self.me);
        PendingContext {
            galaxy,
            data: self.data,
            seats: &setup.seats,
            me: me.as_deref().unwrap_or_default(),
            single_player_campaign: setup.single_player_campaign,
            auto_resolve: setup.auto_resolve,
            linked_tactical: self.hooks.linked_tactical(),
        }
    }

    /// Fights with the battles, on what fighting reads of the game.
    pub(crate) fn fighting<T>(
        &mut self,
        galaxy: &mut Galaxy,
        act: impl FnOnce(&mut Battles, &mut Galaxy, &FightContext) -> T,
    ) -> T {
        let Self { fighting, setup, humans, data, hooks, .. } = self;
        let hooks = *hooks;
        let entry = |fleet: usize, planet: usize| hooks.entry_allowed(fleet, planet);
        let moves = MoveHooks { story_entry: &entry, ai: hooks.routes() };
        let is_human = |faction: Option<&str>| human(humans, faction);
        let (contrast, story) = (hooks.contrast(), hooks.story());
        let bounty = (!story || hooks.bounty_on() != Some(false), setup.net);
        let context =
            FightContext { data: *data, contrast: &contrast, story, bounty, hooks: &moves, is_human: &is_human };
        act(fighting, galaxy, &context)
    }

    /// Tells what fighting at a planet told, a superweapon destroyed giving its winner victory's condition 3, and the
    /// battles changed merging the fleets (`galacticBattleChanged`).
    pub(crate) fn tell(
        &mut self,
        galaxy: &mut Galaxy,
        (planet, sides, space): (usize, Sides, bool),
        events: Vec<Fought>,
    ) {
        for event in events {
            if let Fought::SuperweaponDestroyed { winner } = &event {
                self.victory.declare_condition(3, winner.as_deref(), 5.0, false);
            }
            let changed = event == Fought::Changed;
            self.hooks.told(Told::Fought { planet, sides: sides.clone(), space, event });
            if changed {
                merge_fleets(galaxy);
            }
        }
    }

    /// Begins a battle waiting (`begin`), not while another waits, is deferred or is being presented (a battle under
    /// way does not stop it; the battles' engaging does): by vote where votes are taken; deferred while the story says;
    /// fought where the constants queue no battles; auto-resolved where the player's option or the campaign says, or it
    /// settles by itself; auto-resolved silently where an overrun the story has not barred; else put to the player.
    pub(crate) fn begin(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool {
        if self.waiting.is_some() || self.deferred.is_some() || *self.presenting {
            return false;
        }
        if self.voting() {
            return self.net_begin(galaxy, engagement);
        }
        if self.hooks.deferring() {
            *self.deferred = Some(engagement);
            return true;
        }
        if self.data.0.constants().bool("Strategic_Queue_Tactical_Battles") == Some(false) {
            return self.fight(galaxy, engagement);
        }
        let request = request_of(&engagement);
        let ground = self.pending.ground_auto(&self.context(galaxy), &request);
        if self.setup.auto_resolve_option || galaxy.campaign_auto_resolve == Some(0.0) || ground {
            return self.resolve(galaxy, engagement, false, false);
        }
        let records = engagement.records.as_deref().map(|held| galaxy.held_places(held));
        let restricted = self.pending.restricted(engagement.planet);
        if !restricted
            && self
                .fighting(galaxy, |_, galaxy, context| Battles::overrun(galaxy, context, &request, records.as_deref()))
        {
            return self.resolve(galaxy, engagement, false, true);
        }
        *self.fight_only = self.pending.single(&self.context(galaxy), &request);
        *self.waiting = Some(engagement.clone());
        self.pause.pause(true);
        self.hooks.told(Told::Prompted(engagement));
        true
    }

    /// Begins a vote (`netBegin`), or auto-resolves at once where it says.
    fn net_begin(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool {
        let humans = self.humans.clone();
        let is_human = |faction: &str| human(&humans, Some(faction));
        let context = self.context(galaxy);
        match self.pending.net_begin(&context, request_of(&engagement), &is_human) {
            Some(_) => self.resolve(galaxy, engagement, false, false),
            None => {
                *self.waiting = Some(engagement.clone());
                self.hooks.told(Told::VoteOpened(engagement));
                true
            }
        }
    }

    /// Settles a vote's decision: fought, or auto-resolved.
    fn decide(&mut self, galaxy: &mut Galaxy, decision: Option<Decision>) {
        match decision {
            Some(Decision::Fight(request)) => {
                let engagement = self.waiting.take().unwrap_or_else(|| engagement_of(request));
                self.fight(galaxy, engagement);
            }
            Some(Decision::Resolve { request, held }) => {
                let engagement = self.waiting.take().unwrap_or_else(|| engagement_of(request));
                self.resolve(galaxy, engagement, held, false);
            }
            None => {}
        }
    }

    /// Auto-resolves a battle waiting (`resolve`): bounties cleared, then fought out and presented; fought by its
    /// players where it could not be. On one machine the galaxy is paused while it is, unless held already, and the
    /// game is busy with the outcome until it is presented ([`Game::presented`]).
    pub(crate) fn resolve(&mut self, galaxy: &mut Galaxy, engagement: Engagement, held: bool, silent: bool) -> bool {
        let voting = self.voting();
        if !voting && !held {
            self.pause.pause(true);
        }
        for player in &mut galaxy.players {
            player.bounty = 0.0;
        }
        let request = request_of(&engagement);
        let records = engagement.records.as_deref().map_or_else(Vec::new, |held| galaxy.held_places(held));
        let outcome =
            self.fighting(galaxy, |battles, galaxy, context| battles.resolve_for(galaxy, context, &request, &records));
        let Some((resolved, events)) = outcome else {
            if !voting {
                self.pause.pause(false);
            }
            return self.fight(galaxy, engagement);
        };
        let sides = (engagement.attacker.clone(), engagement.defender.clone());
        self.tell(galaxy, (engagement.planet, sides, !engagement.land), events);
        self.hooks.told(Told::Presented { request, resolved: Box::new(resolved), silent });
        if !voting {
            *self.presenting = true;
        }
        true
    }

    /// Begins a battle for its players to fight (`startBattle`): the planet's and the sides' last conflict of its kind
    /// stamped with the time, the AI told of the conflict, and the battle under way.
    pub(crate) fn fight(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool {
        let now = galaxy.time;
        let (planet, space) = (engagement.planet, !engagement.land);
        if let Some(at) = galaxy.planets.get_mut(planet) {
            if space { at.last_space_conflict = Some(now) } else { at.last_ground_conflict = Some(now) }
        }
        if let Some(player) =
            galaxy.players.iter_mut().find(|player| Some(&player.faction) == engagement.defender.as_ref())
        {
            if space { player.last_space_defense = Some(now) } else { player.last_ground_defense = Some(now) }
        }
        if let Some(player) =
            galaxy.players.iter_mut().find(|player| Some(&player.faction) == engagement.attacker.as_ref())
        {
            if space { player.last_space_attack = Some(now) } else { player.last_ground_attack = Some(now) }
        }
        let sides = (engagement.attacker.clone(), engagement.defender.clone());
        self.hooks.told(Told::Conflict { planet, sides, space });
        *self.battle = Some(engagement.clone());
        self.hooks.told(Told::BattleBegun(engagement));
        true
    }
}

impl BattleTurn for GameTurn<'_> {
    fn battles(&mut self) -> &mut Battles {
        self.fighting
    }

    fn is_human(&self, faction: Option<&str>) -> bool {
        human(&self.humans, faction)
    }

    fn begin(&mut self, galaxy: &mut Galaxy, engagement: Engagement) -> bool {
        GameTurn::begin(self, galaxy, engagement)
    }

    fn space(&mut self, galaxy: &mut Galaxy, planet: usize, attacker: Option<&str>, defender: Option<&str>) {
        let (_, events) = self
            .fighting(galaxy, |battles, galaxy, context| battles.space(galaxy, context, (planet, attacker, defender)));
        let sides = (attacker.map(str::to_owned), defender.map(str::to_owned));
        self.tell(galaxy, (planet, sides, true), events);
    }
}
