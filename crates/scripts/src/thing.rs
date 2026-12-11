//! A unit or squadron of the battle as the host's questions read it: what `scripts.js`'s `unitWrap` reads of the
//! entity it wraps, of its first member (`lead`) and of each member (`members`).

/// A unit or squadron, by its number among everything the battle makes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Thing {
    pub id: u32,
    /// Its type's place in the database's types (`type`).
    pub kind: usize,
    pub squad: bool,
    /// The player holding it (`owner`: a build pad's holder, else its player), by number.
    pub owner: i32,
    /// Where it stands, its height 0 where it has none (`z || 0`).
    pub place: [f64; 3],
    pub dead: bool,
    pub selectable: bool,
    /// Whether it is under an order other than idling, and what an attack order is on, by number.
    pub ordered: bool,
    pub attack_target: Option<u32>,
    /// The squadron it flies in and the unit that launched it, by number.
    pub squadron: Option<u32>,
    pub carrier: Option<u32>,
    /// A squadron's live fighters, the first leading; else the unit itself.
    pub members: Vec<Body>,
}

/// A unit as the questions about a unit or its squadron read it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Body {
    pub id: u32,
    pub kind: usize,
    pub dead: bool,
    /// Its share of its health (`healthFrac`), its health, and what is left to take before it dies (`toKill`).
    pub health_fraction: f64,
    pub health: f64,
    pub to_kill: f64,
    pub shield: f64,
    pub max_shield: f64,
    /// The damage it is taking by the second (`damageRate`).
    pub damage_rate: f64,
    /// The unit it is set on (`target`), by number.
    pub target: Option<u32>,
    /// Whether its engines run (`engineAlive`).
    pub engines_online: bool,
    /// Whether it is in a nebula, an asteroid field and an ion storm.
    pub in_nebula: bool,
    pub in_asteroids: bool,
    pub in_ion_storm: bool,
    /// Whether it is jumping in from hyperspace (`hyper`), and its speed and greatest speed.
    pub jumping: bool,
    pub speed: f64,
    pub max_speed: f64,
}

impl Thing {
    /// Its first member (`lead`): a squadron's first fighter, else itself.
    #[must_use]
    pub fn lead(&self) -> Option<&Body> {
        self.members.first()
    }

    /// Whether it is dead or gone (`gone`): dead, or a squadron with no fighters left.
    #[must_use]
    pub fn gone(&self) -> bool {
        self.dead || (self.squad && self.members.is_empty())
    }
}
