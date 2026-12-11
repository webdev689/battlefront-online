//! The battle's sides (`sim.js`'s `Team` and `Player`): teams by their number, players by the number the battle's
//! setup gives them, -1 being the neutral side's.

use indexmap::{IndexMap, IndexSet};

use crate::income::IncomeMod;

/// A team (`Team`): its faction, its players, its station and where its reinforcements come in.
#[derive(Debug, Clone, PartialEq)]
pub struct Team {
    pub id: i32,
    pub faction_name: String,
    /// Its players' numbers, in the order they joined.
    pub players: Vec<i32>,
    /// Its main station's unit, and the first it had.
    pub station: Option<u32>,
    pub first_station: Option<u32>,
    /// Where its reinforcements may come in, and the way they face (not a number where none), as the setup gives them.
    pub spawn_points: Vec<[f64; 3]>,
    /// The upgrades its players hold, by name, in the order first given, and what they do to its income, in the
    /// order given (`incomeMods`).
    pub upgrades: IndexSet<String>,
    pub income_mods: Vec<IncomeMod>,
    pub defeated: bool,
    /// Its bit among the teams' (`1 << id`, as JavaScript shifts a 32-bit number), none for the neutral team.
    pub bit: i32,
    /// Whether it is a side the map itself sets out.
    pub map_side: bool,
}

impl Team {
    #[must_use]
    pub fn new(id: i32, faction_name: &str) -> Self {
        let bit = u32::try_from(id).map_or(0, |id| 1_i32.wrapping_shl(id));
        Self {
            id,
            faction_name: faction_name.to_owned(),
            players: Vec::new(),
            station: None,
            first_station: None,
            spawn_points: Vec::new(),
            upgrades: IndexSet::new(),
            income_mods: Vec::new(),
            defeated: false,
            bit,
            map_side: false,
        }
    }
}

/// What a player's battle is made easier or harder by (`adjust`): their hulls' health and shields, the damage they
/// deal, the credits they earn and how long they take to build in space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjust {
    pub health: f64,
    pub shield: f64,
    pub damage: f64,
    pub credit: f64,
    pub build_space: f64,
}

/// What a player has done in the battle (`stats`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    pub built: f64,
    pub lost: f64,
    pub killed: f64,
    pub earned: f64,
}

/// A player (`Player`), of a team; their faction is their team's.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub id: i32,
    /// Their team's number, -1 for the neutral team.
    pub team: i32,
    /// Their faction's place in the database's factions, and its name as the database gives it.
    pub faction: usize,
    pub faction_name: String,
    pub human: bool,
    pub name: String,
    pub difficulty: String,
    pub credits: f64,
    pub pop: f64,
    pub pop_cap: f64,
    /// The population limit the setup holds them to, where above 0.
    pub pop_cap_fixed: f64,
    /// The room their units give beyond the faction's limit, as last counted: not a number before it is first
    /// counted, as the reference leaves it unset.
    pub pop_extra: f64,
    pub stats: Stats,
    pub bounty: f64,
    /// The tech level a campaign gives them, in place of their station's.
    pub campaign_tech: Option<f64>,
    pub credit_cap: f64,
    /// The types waiting to come in as their reinforcements.
    pub reinforcements: Vec<usize>,
    /// How many of each type they ever bought, by its place (`everBought`), and the types scripts lock them out of
    /// building (`lockedTech`).
    pub ever_bought: IndexMap<usize, f64>,
    pub locked_tech: IndexSet<usize>,
    pub adjust: Option<Adjust>,
    pub ai_player_type: Option<String>,
    /// Whether their units fire abilities by themselves, where the setup says.
    pub autofire: Option<bool>,
    /// Where their AI gathers, where the setup says (`spawn`).
    pub spawn: Option<[f64; 2]>,
    /// When a hardpoint they set last fired, and the seconds it then takes to show charged again (`manualStart`,
    /// `manualSpan`).
    pub manual_start: f64,
    pub manual_span: f64,
    /// Whether they have left the battle (`left`).
    pub left: bool,
}

/// What a setup says of a player (`Player`'s options), the reference's defaults where it does not.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSetup {
    pub human: bool,
    pub credits: f64,
    pub pop_cap: f64,
    pub name: String,
    pub difficulty: String,
}

impl Default for PlayerSetup {
    fn default() -> Self {
        Self { human: false, credits: 6000.0, pop_cap: 0.0, name: String::new(), difficulty: "medium".to_owned() }
    }
}

impl Player {
    /// A player of a team and faction: named by the setup, else `You` where human, else `Bot` and their number.
    #[must_use]
    pub fn new(id: i32, team: i32, faction: usize, faction_name: &str, setup: &PlayerSetup) -> Self {
        let name = if !setup.name.is_empty() {
            setup.name.clone()
        } else if setup.human {
            "You".to_owned()
        } else {
            format!("Bot {id}")
        };
        Self {
            id,
            team,
            faction,
            faction_name: faction_name.to_owned(),
            human: setup.human,
            name,
            difficulty: setup.difficulty.clone(),
            credits: setup.credits,
            pop: 0.0,
            pop_cap: 0.0,
            pop_cap_fixed: setup.pop_cap,
            pop_extra: f64::NAN,
            stats: Stats::default(),
            bounty: 0.0,
            campaign_tech: None,
            credit_cap: f64::INFINITY,
            reinforcements: Vec::new(),
            ever_bought: IndexMap::new(),
            locked_tech: IndexSet::new(),
            adjust: None,
            ai_player_type: None,
            autofire: None,
            spawn: None,
            manual_start: 0.0,
            manual_span: 0.0,
            left: false,
        }
    }

    /// Whether another player is on their team (`allied`).
    #[must_use]
    pub fn allied(&self, other: &Self) -> bool {
        other.team == self.team
    }

    /// Gives them credits, or takes them, held between 0 and their limit (`addCredits`): what changed.
    pub fn add_credits(&mut self, amount: f64) -> f64 {
        let was = self.credits;
        self.credits = js::max(0.0, js::min(self.credit_cap, was + amount));
        self.credits - was
    }
}
