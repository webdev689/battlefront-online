//! A side's retreat from a campaign battle (`retreat.js`'s `RetreatCoordinator`): whether it may retreat, the countdown
//! once asked, the losses as it goes, and in space the flight out. The battle it serves answers its questions and is
//! told what happens through [`RetreatBattle`], as the reference's adapter does; the countdown's line and its sounds
//! are told as they are, for the client to show and play.

use js::trim;
use xml::{Database, Object};

/// Which battle a retreat is from, naming the tags it reads (`Space_Retreat_…`, `Land_Retreat_…`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleKind {
    Space,
    Land,
}

impl BattleKind {
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Space => "Space",
            Self::Land => "Land",
        }
    }
}

/// What a retreat is set up with (the reference's adapter's `prefix`, `campaign` and `principals`): the battle's kind,
/// whether it is a campaign's, and the factions alone that may retreat where the campaign names them.
#[derive(Debug, Clone, PartialEq)]
pub struct RetreatRules {
    pub kind: BattleKind,
    pub campaign: bool,
    pub principals: Option<Vec<String>>,
}

/// Where a retreat stands: counting down, or flying out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Countdown,
    Flight,
}

/// A retreat under way, as the battle is shown it (the reference's `state`): who retreats, what goes with them, and
/// where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct RetreatState<P, E> {
    pub player: P,
    pub list: Vec<E>,
    pub phase: Phase,
    pub kind: BattleKind,
}

impl<P, E> RetreatState<P, E> {
    /// The factor on the top speed of a faction's units pursuing the retreat (`pursue`), 1 where it gives none.
    #[must_use]
    pub fn pursuit(&self, database: &Database, faction: &str) -> f64 {
        self.faction_factor(database, faction, "Pursue_Max_Speed_Mod_Factor")
    }

    /// The factor on the damage a faction's units take as it retreats (`damaged`), 1 where it gives none.
    #[must_use]
    pub fn damage(&self, database: &Database, faction: &str) -> f64 {
        self.faction_factor(database, faction, "Units_Damaged_Mod_Factor")
    }

    fn faction_factor(&self, database: &Database, faction: &str, name: &str) -> f64 {
        let tag = format!("{}_Retreat_{name}", self.kind.prefix());
        database.faction(faction).map_or(1.0, |faction| faction.num(&tag).unwrap_or(1.0))
    }
}

/// The countdown's line (`line`): the text's id and colour as the faction names them, and the seconds left.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub color: String,
    pub left: f64,
}

/// A countdown under way (`active`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Countdown<P> {
    pub(crate) player: P,
    pub(crate) left: f64,
    pub(crate) text: String,
    pub(crate) color: String,
}

/// A flight out under way (`flight`): frames flown and the last, the place of the last unit let go at full speed and
/// the last whose going was told, and the frames to wait before the next.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flight<P, E> {
    pub(crate) player: P,
    pub(crate) list: Vec<E>,
    pub(crate) frame: f64,
    pub(crate) released: f64,
    pub(crate) wait: f64,
    pub(crate) acc: f64,
    pub(crate) total: f64,
    pub(crate) sounded: Option<f64>,
}

/// The battle a retreat serves (the reference's adapter). It answers for its players (by `Player`, compared as the
/// reference compares them) and what they field (by `Entity`), and is told what the retreat does. What the reference
/// leaves out of one battle's adapter has its default here.
pub trait RetreatBattle {
    type Player: Copy + PartialEq;
    type Entity: Copy + PartialEq;

    fn time(&self) -> f64;
    fn players(&self) -> Vec<Self::Player>;
    fn faction_of(&self, player: Self::Player) -> String;
    fn team_of(&self, player: Self::Player) -> usize;
    /// Whether the player fights the battle as one of its sides.
    fn is_side(&self, player: Self::Player) -> bool;
    fn is_local(&self, _player: Self::Player) -> bool {
        false
    }
    fn skirmish_rules(&self) -> bool {
        false
    }
    /// Whether the player's faction may not retreat now (the reference's disabled list).
    fn retreat_disabled(&self, faction: &str) -> bool;
    /// What stops the player retreating: 0 for nothing, else the reason's code.
    fn blocker(&self, player: Self::Player) -> u32;
    /// What goes with the player as they retreat.
    fn units(&self, player: Self::Player) -> Vec<Self::Entity>;
    /// All the player has in the battle.
    fn everything(&self, player: Self::Player) -> Vec<Self::Entity>;
    fn blockaded(&self, _player: Self::Player) -> bool {
        false
    }
    fn type_of<'d>(&self, database: &'d Database, entity: Self::Entity) -> Option<Object<'d>>;
    /// The type the entity carries, where it carries one.
    fn carried<'d>(&self, _database: &'d Database, _entity: Self::Entity) -> Option<Object<'d>> {
        None
    }
    /// What the entity holds: its fighters, members, what it holds and its cargo, in that order.
    fn parts(&self, _entity: Self::Entity) -> Vec<Self::Entity> {
        Vec::new()
    }
    /// Whether the entity has died or is gone.
    fn dead(&self, entity: Self::Entity) -> bool;
    /// Whether its retreats fly out, moving what goes (the reference's `move`).
    fn flies(&self) -> bool {
        false
    }
    fn retreat_reachable(&self, _player: Self::Player) -> bool {
        true
    }
    fn kept_anyway(&self, _entity: Self::Entity) -> bool {
        false
    }
    /// The next number of the battle's random stream.
    fn draw(&mut self) -> f64;
    /// Readies the flight's camera; the frames the flight lasts, where the battle sets them.
    fn camera_start(
        &mut self,
        _state: &RetreatState<Self::Player, Self::Entity>,
        _list: &[Self::Entity],
    ) -> Option<f64> {
        None
    }

    fn play(&mut self, sound: &str, player: Self::Player);
    fn generic(&mut self, _name: &str) {}
    fn show(&mut self, _line: Option<Line>) {}
    fn begin(&mut self, _state: &RetreatState<Self::Player, Self::Entity>) {}
    fn cancelled(&mut self, _state: &RetreatState<Self::Player, Self::Entity>) {}
    fn flight_start(&mut self, _state: &RetreatState<Self::Player, Self::Entity>, _list: &[Self::Entity]) {}
    fn camera_frame(&mut self, _frame: f64) {}
    fn camera_end(&mut self) {}
    fn explode(&mut self, _player: Self::Player) {}
    fn released(&mut self, _entity: Self::Entity) {}
    fn move_by(&mut self, _entity: Self::Entity, _distance: f64) {}
    /// The battle ends: won by the first enemy side, where there is one, the player having retreated.
    fn end(&mut self, enemy: Option<Self::Player>, player: Self::Player);
    /// Takes the entity from the battle, as lost or as gone with the retreat.
    fn remove(&mut self, entity: Self::Entity, lost: bool);
    fn flight_end(&mut self, _state: &RetreatState<Self::Player, Self::Entity>) {}
}

/// A battle's retreats (`RetreatCoordinator`): one side at a time, and none once one has gone.
#[derive(Debug, Clone, PartialEq)]
pub struct Retreat<P, E> {
    pub(crate) rules: RetreatRules,
    pub(crate) active: Option<Countdown<P>>,
    pub(crate) done: bool,
    pub(crate) start: f64,
    pub(crate) state: Option<RetreatState<P, E>>,
    pub(crate) flight: Option<Flight<P, E>>,
}

/// The reference's `key`: a faction's name as compared.
pub(crate) fn key(name: &str) -> String {
    name.to_uppercase()
}

/// Each once, at its first place, as a set holds them.
pub(crate) fn once<E: PartialEq>(list: Vec<E>) -> Vec<E> {
    let mut kept = Vec::with_capacity(list.len());
    for entity in list {
        if !kept.contains(&entity) {
            kept.push(entity);
        }
    }
    kept
}

impl<P: Copy + PartialEq, E: Copy + PartialEq> Retreat<P, E> {
    /// A battle's retreats, from the battle's time now.
    #[must_use]
    pub const fn new(rules: RetreatRules, time: f64) -> Self {
        Self { rules, active: None, done: false, start: time, state: None, flight: None }
    }

    /// Whether a side has retreated.
    #[must_use]
    pub const fn done(&self) -> bool {
        self.done
    }

    /// The retreat under way, from its countdown until its flight ends.
    #[must_use]
    pub const fn state(&self) -> Option<&RetreatState<P, E>> {
        self.state.as_ref()
    }

    /// Whether a retreat is flying out.
    #[must_use]
    pub const fn flying(&self) -> bool {
        self.flight.is_some()
    }

    /// A faction's tag for this kind of retreat (`tag`), empty where it has none.
    pub(crate) fn tag<B: RetreatBattle<Player = P>>(
        &self,
        battle: &B,
        database: &Database,
        player: P,
        name: &str,
    ) -> String {
        let tag = format!("{}_Retreat_{name}", self.rules.kind.prefix());
        database.faction(&battle.faction_of(player)).map(|faction| faction.str(&tag).to_owned()).unwrap_or_default()
    }

    /// Whether a player may retreat now (`canRetreat`): 0 where they may, else why not. 1: not here, not now, or not
    /// this faction; 2: too soon after the battle began; 5: another side is retreating; or the battle's own reason.
    pub fn can_retreat<B: RetreatBattle<Player = P, Entity = E>>(
        &self,
        battle: &B,
        database: &Database,
        player: P,
    ) -> u32 {
        if !self.rules.campaign || battle.skirmish_rules() || self.done || !battle.is_side(player) {
            return 1;
        }
        let faction = battle.faction_of(player);
        if let Some(principals) = &self.rules.principals
            && !principals.iter().any(|principal| key(principal) == key(&faction))
        {
            return 1;
        }
        let allowed = format!("{}_Retreat_Allowed_Countdown_Seconds", self.rules.kind.prefix());
        if battle.time() - self.start < database.constants().num(&allowed).unwrap_or(30.0) {
            return 2;
        }
        if self.active.as_ref().is_some_and(|active| active.player != player) {
            return 5;
        }
        let playable = database.faction(&faction).and_then(|faction| faction.bool("Is_Playable")) == Some(true);
        if !playable || battle.retreat_disabled(&faction) {
            return 1;
        }
        battle.blocker(player)
    }

    /// The sound a refusal plays (`refusal`): the faction's for the reason where it has one (a blocker's 3, 4 or 6),
    /// else its sound for any refusal.
    pub fn refusal<B: RetreatBattle<Player = P>>(
        &self,
        battle: &B,
        database: &Database,
        player: P,
        code: u32,
    ) -> String {
        let reason = match code {
            3 => Some(1),
            4 => Some(2),
            6 => Some(3),
            _ => None,
        };
        let named =
            reason.map(|reason| self.tag(battle, database, player, &format!("Not_Allowed_Reason_{reason}_SFXEvent")));
        match named.as_deref().map(trim).filter(|sound| !sound.is_empty()) {
            Some(sound) => sound.to_owned(),
            None => trim(&self.tag(battle, database, player, "Not_Allowed_SFXEvent")).to_owned(),
        }
    }

    /// The first side of a faction asks to retreat for the AI (`requestByFaction`): whether it began. Not while a
    /// retreat counts down, nor for a side played here.
    pub fn request_by_faction<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        faction: &str,
    ) -> bool {
        let Some(player) = self.side_of(battle, faction) else { return false };
        if self.active.is_some() || battle.is_local(player) {
            return false;
        }
        self.request(battle, database, player) == 0
    }

    /// The first side of a faction asks to retreat for a script (`requestByScript`): whether it began. Not while a
    /// retreat counts down, nor where the side may not.
    pub fn request_by_script<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        faction: &str,
    ) -> bool {
        let Some(player) = self.side_of(battle, faction) else { return false };
        if self.active.is_some() || self.can_retreat(battle, database, player) != 0 {
            return false;
        }
        self.request(battle, database, player) == 0
    }

    fn side_of<B: RetreatBattle<Player = P>>(&self, battle: &B, faction: &str) -> Option<P> {
        let faction = key(faction);
        battle
            .players()
            .into_iter()
            .find(|&player| battle.is_side(player) && key(&battle.faction_of(player)) == faction)
    }

    /// A player asks to retreat by a plan of the AI's (`requestByPlan`): 0 where it began, else why not (5 while one
    /// is under way); 1 for no player or one played here.
    pub fn request_by_plan<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        player: Option<P>,
    ) -> u32 {
        let Some(player) = player.filter(|&player| !battle.is_local(player)) else { return 1 };
        let code = self.can_retreat(battle, database, player);
        if code != 0 {
            return code;
        }
        if self.active.is_some() || self.flight.is_some() {
            return 5;
        }
        self.request(battle, database, player)
    }

    /// A player asks to retreat (`request`): 0 where its countdown began, or where theirs was under way and is
    /// cancelled; else why not, its refusal played.
    pub fn request<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        player: P,
    ) -> u32 {
        if self.active.as_ref().is_some_and(|active| active.player == player) {
            self.cancel(battle, database, false);
            return 0;
        }
        let code = self.can_retreat(battle, database, player);
        if code != 0 {
            let sound = self.refusal(battle, database, player, code);
            if !sound.is_empty() {
                battle.play(&sound, player);
            }
            return code;
        }
        let seconds = format!("{}_Retreat_Countdown_Seconds", self.rules.kind.prefix());
        let faction = database.faction(&battle.faction_of(player));
        let left = faction.map_or(f64::NAN, |faction| faction.num(&seconds).unwrap_or(10.0));
        let text = self.tag(battle, database, player, "Countdown_Text_ID");
        let color = self.tag(battle, database, player, "Countdown_Color_RGBA");
        self.active = Some(Countdown { player, left, text, color });
        let list = battle.units(player);
        self.begin(battle, player, list);
        if battle.is_local(player) {
            battle.generic("retreat_clicked");
        }
        let start = self.unit_sound(battle, database, "SFXEvent_Retreat_Start");
        let start = if start.is_empty() { self.tag(battle, database, player, "Begin_SFXEvent") } else { start };
        battle.play(&start, player);
        let enemy = self.tag(battle, database, player, "Enemy_Begin_SFXEvent");
        for other in battle.players() {
            if other != player && battle.is_side(other) && battle.team_of(other) != battle.team_of(player) {
                battle.play(&enemy, other);
            }
        }
        battle.show(self.line());
        0
    }

    /// The retreat begins for what goes with the player (`begin`, `beginWith`), the battle told.
    pub(crate) fn begin<B: RetreatBattle<Player = P, Entity = E>>(&mut self, battle: &mut B, player: P, list: Vec<E>) {
        let state = RetreatState { player, list: once(list), phase: Phase::Countdown, kind: self.rules.kind };
        battle.begin(&state);
        self.state = Some(state);
    }

    /// A sound the first unit going plays (`unitSound`), empty where it has none.
    fn unit_sound<B: RetreatBattle<Entity = E>>(&self, battle: &B, database: &Database, tag: &str) -> String {
        let first = self.state.as_ref().and_then(|state| state.list.first().copied());
        let kind = first.and_then(|first| battle.type_of(database, first));
        kind.map(|kind| trim(kind.str(tag)).to_owned()).unwrap_or_default()
    }

    /// Cancels the countdown under way (`cancel`): its sound the first unit's, unless cancelled by itself, else the
    /// faction's.
    pub fn cancel<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        automatic: bool,
    ) {
        let Some(active) = &self.active else { return };
        let player = active.player;
        let own = if automatic { String::new() } else { self.unit_sound(battle, database, "SFXEvent_Retreat_Cancel") };
        let sound = if own.is_empty() { self.tag(battle, database, player, "Cancel_SFXEvent") } else { own };
        self.active = None;
        if let Some(state) = self.state.take() {
            battle.cancelled(&state);
        }
        battle.play(&sound, player);
        battle.show(None);
    }

    /// The countdown's line (`line`), while one is under way.
    #[must_use]
    pub fn line(&self) -> Option<Line> {
        let active = self.active.as_ref()?;
        Some(Line { text: active.text.clone(), color: active.color.clone(), left: active.left })
    }

    /// A step of the battle (`step`): a flight flies on; a countdown is cancelled once its side may not retreat, else
    /// counts down, and the side goes once it is out.
    pub fn step<B: RetreatBattle<Player = P, Entity = E>>(
        &mut self,
        battle: &mut B,
        database: &Database,
        seconds: f64,
    ) {
        if self.flight.is_some() {
            self.step_flight(battle, database, seconds);
            return;
        }
        let Some(player) = self.active.as_ref().map(|active| active.player) else { return };
        if self.done {
            return;
        }
        if self.can_retreat(battle, database, player) != 0 {
            self.cancel(battle, database, true);
            return;
        }
        let Some(active) = self.active.as_mut() else { return };
        active.left -= seconds;
        if active.left > 0.0 {
            battle.show(self.line());
            return;
        }
        self.go(battle, database, player);
    }
}
