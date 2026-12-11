//! What happens in a space battle that the room tells its scripts and clients (`sim.js`'s `onEvent`), the map's
//! objects waiting to come back, and what abilities leave on the battle: the places they show and where units
//! interdict.

use crate::tactical_superweapon::Transform;

/// Something that happened in a battle, as the reference names it to `onEvent`.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A station of a team with a human player was hit, told at most once in 30 seconds a team (`baseAttacked`).
    BaseAttacked {
        unit: u32,
    },
    /// A station's level fell with its hardpoints (`stationLevelLost`).
    StationLevelLost {
        unit: u32,
        level: f64,
    },
    /// A unit was killed, by a player where one did it (`killed`).
    Killed {
        unit: u32,
        killer: Option<i32>,
    },
    /// A unit left the battle (`died`).
    Died {
        unit: u32,
    },
    /// A campaign battle's stronger side overran the other and sees the whole map (`overrun`).
    Overrun {
        team: i32,
    },
    /// A team lost its main station while others stand, the first of them named (`teamDefeated`).
    TeamDefeated {
        team: i32,
        winner: i32,
    },
    /// Only one team stands (`gameover`).
    GameOver {
        winner: i32,
    },
    /// A healer that mends one unit at a time mended one (`healed`).
    Healed {
        unit: u32,
        by: u32,
    },
    /// A capture point went to a player (`captured`), or its holder lost it to nobody (`neutralised`).
    Captured {
        pad: u32,
        player: i32,
    },
    Neutralised {
        pad: u32,
        player: i32,
    },
    /// Something a player called in or built came, the unit or squadron it made where it made one and that one's type
    /// (the event's `entity`, which outlives the world's lists), and the building it rose from where it rose on a pad
    /// (`built`).
    Built {
        player: i32,
        kind: usize,
        unit: Option<u32>,
        unit_kind: Option<usize>,
        replaced: Option<u32>,
    },
    /// A player's upgrade was built (`upgrade`).
    Upgrade {
        player: i32,
        kind: usize,
    },
    /// What a human player built waits for them to call it in (`reinforcementReady`).
    ReinforcementReady {
        player: i32,
        kind: usize,
    },
    /// A player's upgrade raised a station, made in the old one's place (`stationUpgraded`).
    StationUpgraded {
        player: i32,
        station: u32,
        old: u32,
    },
    /// A special weapon, by its place among the world's, fired at a unit or squadron (`specialWeaponFired`), or is
    /// charged again (`specialWeaponOnline`).
    SpecialWeaponFired {
        weapon: usize,
        target: u32,
    },
    SpecialWeaponOnline {
        weapon: usize,
    },
    /// A unit's interdiction was switched on or off (`interdict`).
    Interdict {
        unit: u32,
        on: bool,
    },
    /// A tactical superweapon began its firing at a target, by its place among the targets: the camera turns to it
    /// (`superweaponCamera`).
    SuperweaponCamera {
        unit: u32,
        target: usize,
    },
    /// The music a tactical superweapon's firing plays, and none once it is over (`superweaponMusic`).
    SuperweaponMusic {
        name: String,
    },
    /// A tactical superweapon closing at full speed passed a mark of seconds from range, or came in range at 0
    /// (`voice`).
    SuperweaponVoice {
        unit: u32,
        threshold: f64,
    },
    /// What a destroyed target leaves where it stood: an explosion picked from its type's, then what takes its place
    /// (`tacticalReplacement`).
    SuperweaponReplacement {
        kind: usize,
        at: Transform,
        explosion: bool,
    },
    /// A target, by its place, was destroyed and is gone from the map (`superweaponTargetGone`).
    SuperweaponTargetGone {
        target: usize,
    },
    /// A tactical superweapon's firing is over, and its controls show afresh (`superweaponHUDReset`).
    SuperweaponReset,
    /// A tactical superweapon destroyed the planet (`destroyPlanet`); whether that wins the battle is a campaign's.
    PlanetDestroyed {
        by: u32,
    },
    /// A player placed a beacon (`beacon`): of a type, by its place among the database's types, where, and until when.
    Beacon {
        player: i32,
        kind: usize,
        at: [f64; 3],
        until: f64,
    },
}

/// A place an ability shows a team for a while (`reveals`' rows), out to a reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reveal {
    pub team: i32,
    pub x: f64,
    pub y: f64,
    pub reach: f64,
    pub until: f64,
}

/// Where a unit interdicting stood this step, and its team (`interdictors`' rows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interdictor {
    pub team: i32,
    pub x: f64,
    pub y: f64,
}

/// One of the map's objects killed, to come back where it stood (`respawns`' rows).
#[derive(Debug, Clone, PartialEq)]
pub struct Respawn {
    /// When, and of what type by its place.
    pub at: f64,
    pub kind: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub map_index: usize,
    /// Its owner's number: the neutral side's where it was a capture point.
    pub owner: i32,
    /// The unit it was.
    pub old: u32,
}
