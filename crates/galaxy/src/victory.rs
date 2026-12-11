//! Galactic victory (`galacticvictory.js`): the conditions each player plays to, tested as the galaxy changes, and
//! the winner declared, whose campaign ends once its frames run out.

use indexmap::IndexSet;
use xml::{Database, Object};

use crate::forces::is_human_faction;
use crate::record::{Galaxy, Planet, Player};

#[path = "victory_events.rs"]
mod events;
#[path = "victory_matches.rs"]
mod matches;

pub use events::BattleOutcome;

/// The conditions by their place, which the records name them by (`GALACTIC_VICTORIES`); 11 to 22 are the story's.
pub const GALACTIC_VICTORIES: [&str; 11] = [
    "Galactic_All_Planets_Controlled",
    "Galactic_Opponent_Controls_No_Planets",
    "Galactic_Credits_Accrued",
    "Galactic_Super_Weapon_Destruction",
    "Galactic_Percentage_Control",
    "Galactic_Conquer_Enemy_Homeworld_And_Leader",
    "Galactic_Super_Weapon_Destroys_Last_Enemy_Planet",
    "Galactic_Super_Weapon_Kills_Enemy_Leader",
    "Galactic_Kill_Enemy_Leader",
    "Galactic_Control_Named_Planets",
    "Galactic_Cycles_Elapsed",
];

/// A name as victory compares it: in capitals, untrimmed (`key`).
fn key(name: Option<&str>) -> String {
    name.unwrap_or_default().to_uppercase()
}

/// Whether the second faction is the first's ally (`allied`): named, and the same as the first or among the first's
/// Allies.
#[must_use]
pub(crate) fn allied(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    if b.is_none_or(str::is_empty) {
        return false;
    }
    key(a) == key(b)
        || a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Allies").iter().any(|name| key(Some(name)) == key(b)))
}

/// Whether the second faction is among the first's Enemies (`enemy`), named.
fn enemy(database: &Database, a: Option<&str>, b: Option<&str>) -> bool {
    b.is_some_and(|b| !b.is_empty())
        && a.filter(|a| !a.is_empty())
            .and_then(|a| database.faction(a))
            .is_some_and(|faction| faction.list("Enemies").iter().any(|name| key(Some(name)) == key(b)))
}

/// Who holds a planet now: its political holder, else its owner (`currentOwner`).
#[must_use]
pub fn current_owner(planet: &Planet) -> Option<&str> {
    planet.political_owner.as_deref().or(planet.owner.as_deref())
}

/// Who a planet is turning to: the faction politics turns it to, else its owner (`targetOwner`).
#[must_use]
pub fn target_owner(planet: &Planet) -> Option<&str> {
    planet.political_target_owner.as_deref().or(planet.owner.as_deref())
}

/// Whether a planet counts for victory (`campaignPlanet`): owned, and of a type with the Behavior PLANET, or, of a
/// type there is not, not in the background.
#[must_use]
pub fn campaign_planet(database: &Database, planet: &Planet) -> bool {
    planet.owner.as_deref().is_some_and(|owner| !owner.is_empty())
        && database
            .types
            .at(planet.kind)
            .map_or(!planet.background, |object| object.list("Behavior").iter().any(|name| key(Some(name)) == "PLANET"))
}

/// A condition a player plays to: its place among the conditions, the player, the frames it gives before the campaign
/// ends, the names and value it is read with.
#[derive(Debug, Clone, PartialEq)]
pub struct VictoryRecord {
    pub kind: usize,
    pub player: String,
    pub frames: f64,
    pub names: Vec<String>,
    pub value: f64,
}

/// The condition met first: its place, the player, the frames left before the campaign ends, and whether its notice
/// is kept back.
#[derive(Debug, Clone, PartialEq)]
pub struct Winner {
    pub kind: usize,
    pub player: String,
    pub frames: f64,
    pub suppress_notice: bool,
}

/// A faction's leader killed: its type, owner and killer.
#[derive(Debug, Clone, PartialEq)]
pub struct DeadLeader {
    pub kind: String,
    pub owner: Option<String>,
    pub killer: Option<String>,
}

/// What a game saves of victory (`snapshot`).
#[derive(Debug, Clone, PartialEq)]
pub struct VictorySaved {
    pub records: Vec<VictoryRecord>,
    pub disable_depth: u32,
    pub deferred: Vec<(usize, Option<String>)>,
    pub winner: Option<Winner>,
    pub last_frame: f64,
    pub next_leader_frame: f64,
    pub dead_leaders: Vec<DeadLeader>,
}

/// Victory's state (`GalacticVictory`). `ai_controllers`, where the AI is running, names the factions it plays, in
/// capitals (`game.ai.controllers`); `me` is the game's own faction, for the percentage notice.
#[derive(Debug, Clone, PartialEq)]
pub struct Victory {
    pub records: Vec<VictoryRecord>,
    pub disable_depth: u32,
    pub deferred: Vec<(usize, Option<String>)>,
    pub winner: Option<Winner>,
    pub finished: bool,
    pub dead_leaders: Vec<DeadLeader>,
    pub last_frame: f64,
    pub next_leader_frame: f64,
    pub credits: Vec<(String, f64)>,
    pub announcing: bool,
    pub ai_controllers: Option<IndexSet<String>>,
    /// Where a percentage short of its target was tested while announcing for the game's own faction: the share held
    /// and the target, for the turn's notice (`TEXT_GALACTIC_PERCENTAGE_CONTROL`).
    pub percentage_notice: Option<(f64, f64)>,
    pub me: Option<String>,
}

/// The tag a condition's names or value is read from, after `Human_Victory_` or `AI_Victory_`.
fn field(kind: usize) -> Option<&'static str> {
    match kind {
        1 => Some("Faction_Names"),
        2 => Some("Credit_Target"),
        4 => Some("Galactic_Control"),
        7 | 8 => Some("Leader_Names"),
        9 => Some("Planet_Names"),
        10 => Some("Cycle_Limit"),
        _ => None,
    }
}

impl Victory {
    /// Victory for a galaxy and its campaign (`constructor`): each player not neutral plays to the conditions its
    /// campaign names for humans or the AI, with their names and values, and to 0 and 6 (and 1, for the AI); a saved
    /// game's state replaces it.
    #[must_use]
    pub fn new(galaxy: &Galaxy, database: &Database, campaign: &Object<'_>, saved: Option<VictorySaved>) -> Self {
        let last_frame = (galaxy.time * 30.0).floor();
        let mut records = Vec::new();
        for player in &galaxy.players {
            if database.faction(&player.faction).is_some_and(|faction| faction.bool("Is_Neutral") == Some(true)) {
                continue;
            }
            let human = is_human_faction(galaxy, &player.faction);
            let prefix = if human { "Human_" } else { "AI_" };
            for token in campaign.list(&format!("{prefix}Victory_Conditions")) {
                let token = key(Some(token));
                let Some(kind) = GALACTIC_VICTORIES.iter().position(|name| key(Some(name)) == token) else { continue };
                let param = format!("{prefix}Victory_{}", field(kind).unwrap_or("undefined"));
                let names = if [1, 7, 8, 9].contains(&kind) {
                    campaign.list(&param).into_iter().map(|name| key(Some(name))).collect()
                } else {
                    Vec::new()
                };
                let value = campaign.num(&param).unwrap_or(if kind == 4 { 1.0 } else { 0.0 });
                records.push(VictoryRecord { kind, player: player.faction.clone(), frames: 30.0, names, value });
            }
            let always: &[usize] = if human { &[0, 6] } else { &[0, 6, 1] };
            for &kind in always {
                let player = player.faction.clone();
                records.push(VictoryRecord { kind, player, frames: 30.0, names: Vec::new(), value: 0.0 });
            }
        }
        let mut victory = Self {
            records,
            disable_depth: 0,
            deferred: Vec::new(),
            winner: None,
            finished: false,
            dead_leaders: Vec::new(),
            last_frame,
            next_leader_frame: last_frame + 30.0,
            credits: galaxy.players.iter().map(|player| (player.faction.clone(), player.credits)).collect(),
            announcing: false,
            ai_controllers: None,
            percentage_notice: None,
            me: None,
        };
        if let Some(saved) = saved {
            victory.records = saved.records;
            victory.disable_depth = saved.disable_depth;
            victory.deferred = saved.deferred;
            victory.winner = saved.winner;
            victory.last_frame = saved.last_frame;
            victory.next_leader_frame = saved.next_leader_frame;
            victory.dead_leaders = saved.dead_leaders;
        }
        victory
    }

    /// What a game saves (`snapshot`).
    #[must_use]
    pub fn snapshot(&self) -> VictorySaved {
        VictorySaved {
            records: self.records.clone(),
            disable_depth: self.disable_depth,
            deferred: self.deferred.clone(),
            winner: self.winner.clone(),
            last_frame: self.last_frame,
            next_leader_frame: self.next_leader_frame,
            dead_leaders: self.dead_leaders.clone(),
        }
    }

    /// The condition of a place a player plays to, where it does (`registered`).
    #[must_use]
    pub fn registered(&self, kind: usize, owner: Option<&str>) -> Option<&VictoryRecord> {
        self.records.iter().find(|record| record.kind == kind && key(Some(&record.player)) == key(owner))
    }

    /// Whether the AI plays a player (`hasAI`): among the running AI's factions; else its own AI's name, or Human
    /// for a human, or its faction's Basic_AI, is not Human.
    #[must_use]
    pub fn has_ai(&self, galaxy: &Galaxy, database: &Database, player: Option<&Player>) -> bool {
        let faction = player.map(|player| player.faction.as_str());
        if let Some(controllers) = &self.ai_controllers {
            return controllers.contains(&key(faction));
        }
        let name = player.and_then(|player| player.ai.clone()).unwrap_or_else(|| {
            if is_human_faction(galaxy, faction.unwrap_or_default()) {
                "Human".to_owned()
            } else {
                let basic =
                    faction.and_then(|faction| database.faction(faction)).map(|faction| faction.str("Basic_AI"));
                basic.filter(|name| !name.is_empty()).unwrap_or("Human").to_owned()
            }
        });
        !name.is_empty() && key(Some(&name)) != "HUMAN"
    }

    /// Declares a player the winner by a condition it plays to, unless there is one (`declareCondition`), giving the
    /// frames before the campaign ends. Whether it did; the turn signals the story's victory for 11 to 22.
    pub fn declare_condition(&mut self, kind: usize, owner: Option<&str>, frames: f64, suppress_notice: bool) -> bool {
        if self.winner.is_some() {
            return false;
        }
        let Some(record) = self.registered(kind, owner) else { return false };
        self.winner = Some(Winner { kind, player: record.player.clone(), frames, suppress_notice });
        true
    }

    /// Holds tests back, or lets them go once nothing holds them (`enable`): those held are tested then.
    pub fn enable(&mut self, galaxy: &Galaxy, database: &Database, on: bool) {
        if !on {
            self.disable_depth += 1;
            return;
        }
        self.disable_depth = self.disable_depth.saturating_sub(1);
        if self.disable_depth == 0 {
            for (kind, owner) in core::mem::take(&mut self.deferred) {
                self.test(galaxy, database, kind, owner.as_deref());
            }
        }
    }

    /// A story's victory for a player (`storyVictory`): nothing holds tests back, and the player wins by 16 after 210
    /// frames, or 30 with the notice kept back. Whether it won.
    pub fn story_victory(&mut self, galaxy: &Galaxy, owner: Option<&str>, suppress: bool) -> bool {
        let Some(player) = galaxy.players.iter().find(|player| key(Some(&player.faction)) == key(owner)) else {
            return false;
        };
        let faction = player.faction.clone();
        self.disable_depth = 0;
        self.records.push(VictoryRecord {
            kind: 16,
            player: faction.clone(),
            frames: 30.0,
            names: Vec::new(),
            value: 0.0,
        });
        self.declare_condition(16, Some(&faction), if suppress { 30.0 } else { 210.0 }, suppress)
    }

    /// Planets changed hands (`ownershipChanged`): each player's 0, 1, 4, 5 and 9 are tested, announcing, until one
    /// wins.
    pub fn ownership_changed(&mut self, galaxy: &Galaxy, database: &Database) {
        self.announcing = true;
        'players: for player in &galaxy.players {
            for kind in [0, 1, 4, 5, 9] {
                if self.test(galaxy, database, kind, Some(&player.faction)) || self.winner.is_some() {
                    break 'players;
                }
            }
        }
        self.announcing = false;
    }

    /// Tests a condition a player plays to (`test`): held back while tests are, else whether it is the winner's, else
    /// declared where met. Whether it won.
    pub fn test(&mut self, galaxy: &Galaxy, database: &Database, kind: usize, owner: Option<&str>) -> bool {
        let Some(record) = self.registered(kind, owner).cloned() else { return false };
        if self.disable_depth > 0 {
            if !self.deferred.iter().any(|(held, player)| *held == kind && key(player.as_deref()) == key(owner)) {
                self.deferred.push((kind, owner.map(str::to_owned)));
            }
            return false;
        }
        if let Some(winner) = &self.winner {
            return winner.kind == kind && key(Some(&winner.player)) == key(owner);
        }
        if self.matches(galaxy, database, &record) {
            return self.declare_condition(kind, owner, record.frames, false);
        }
        false
    }
}
