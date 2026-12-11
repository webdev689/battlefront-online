//! The space world as its AI sees it (`spacebrain.js`'s view of the world, `target`, `FILES` and `SETS`): units,
//! players, teams, fields and retreats, and what a perception is about. The space skirmish AI (`ai.js`) builds it from
//! the world.

/// A unit as the space AI sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceUnit {
    pub id: u32,
    pub kind: usize,
    /// Its player's place among the players.
    pub player: usize,
    pub dead: bool,
    pub pad: bool,
    pub hyper: bool,
    pub x: f64,
    pub y: f64,
    pub hit_radius: f64,
    pub max_range: f64,
    pub weapon_range: Option<f64>,
    pub health_fraction: Option<f64>,
    pub shield: f64,
    pub max_shield: f64,
    /// Its hardpoints' kinds and whether each is alive.
    pub hardpoints: Vec<(String, bool)>,
    pub structure: bool,
    /// What it is building, where it is.
    pub building: Option<usize>,
    pub pad_child: bool,
    pub pad_owner: Option<usize>,
    pub capture: bool,
    pub mobile: bool,
    pub engine_alive: bool,
    pub seen_by: u32,
}

/// A player as the space AI sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpacePlayer {
    /// Below 0 for no player (a neutral side).
    pub id: i64,
    pub team: usize,
    pub bit: u32,
    pub reinforcements: Vec<usize>,
    pub tech_level: f64,
    pub pop_cap: f64,
    pub pop: f64,
    pub credits: f64,
    pub faction: String,
    pub difficulty: String,
    pub station: Option<usize>,
}

/// A team's first station and its station now, by unit place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceTeam {
    pub first_station: Option<usize>,
    pub station: Option<usize>,
}

/// A field of asteroids or a nebula.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceField {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub asteroid: bool,
    pub nebula: bool,
}

/// A retreat: which players may retreat (0 where one may), and the team retreating, where one is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceRetreat {
    pub can_retreat: Vec<i32>,
    pub active_team: Option<usize>,
}

/// The space world as its AI sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceView {
    pub units: Vec<SpaceUnit>,
    pub players: Vec<SpacePlayer>,
    pub teams: Vec<SpaceTeam>,
    pub fog: bool,
    pub campaign: bool,
    pub time: f64,
    pub fields: Vec<SpaceField>,
    pub defender_team: Option<usize>,
    pub retreat: Option<SpaceRetreat>,
    pub min: (f64, f64),
    pub max: (f64, f64),
}

/// What a perception is about (`target`): a unit, a place, or a region of the map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceTarget {
    pub key: String,
    pub unit: Option<usize>,
    pub x: f64,
    pub y: f64,
    pub kind: Option<usize>,
    /// Its rectangle: left, top, width, height.
    pub rect: Option<(f64, f64, f64, f64)>,
}

impl SpaceTarget {
    /// A unit as a target (`target.unit`).
    #[must_use]
    pub fn unit(view: &SpaceView, at: usize) -> Self {
        let unit = &view.units[at];
        Self { key: format!("u{}", unit.id), unit: Some(at), x: unit.x, y: unit.y, kind: Some(unit.kind), rect: None }
    }

    /// A place and its reach (`target.place`).
    #[must_use]
    pub fn place(x: f64, y: f64, reach: f64) -> Self {
        let key = format!("l{},{}", js::number_text(js::round(x)), js::number_text(js::round(y)));
        Self { key, unit: None, x, y, kind: None, rect: Some((x - reach, y - reach, 2.0 * reach, 2.0 * reach)) }
    }

    /// A region of the map (`target.region`).
    #[must_use]
    pub fn region(index: usize, x0: f64, y0: f64, width: f64, height: f64, size: f64) -> Self {
        let rect = Some((x0, y0, width, height));
        Self { key: format!("r{index}"), unit: None, x: x0 + size / 2.0, y: y0 + size / 2.0, kind: None, rect }
    }
}

/// The equation files and goal sets of a space brain (`FILES`, `SETS`).
pub const SPACE_EQUATION_FILES: [&str; 6] = [
    "OffensiveSpaceEquations",
    "AI_Equations_Underworld_Space",
    "AI_Equations_ExpansionGeneric_LandSkirmish",
    "BasicGalacticEquations",
    "BudgetingEquations",
    "HeroEquations",
];
pub const SPACE_GOAL_SETS: [&str; 2] = ["BasicOffensiveSpaceSet", "AI_GoalSet_Underworld_Space"];
