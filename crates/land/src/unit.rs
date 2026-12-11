//! A land unit (`land.js`'s `LandUnit`) and a squad of them (`LandSquad`): what the world holds of each so far, and a
//! squad's totals over its members.

use std::collections::BTreeMap;

use js::{max, min};

use tactical::{CombatMods, Mod};

use crate::combat::{Energy, ModSource, UnitMods};
use crate::economy::{Heal, Income};
use crate::sight::{Glimpse, Spot};
use crate::standing::Standing;
use crate::tracking::DamageTrack;

/// What a unit is for targeting (`kind`), by its categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Infantry,
    Air,
    Structure,
    Vehicle,
}

/// The order a turret picks targets in, by their kind, least first (`ranks`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranks {
    pub vehicle: f64,
    pub infantry: f64,
    pub air: f64,
    pub other: f64,
}

impl UnitKind {
    /// Its name as the reference spells it (`kind`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Infantry => "INFANTRY",
            Self::Air => "AIR",
            Self::Structure => "STRUCTURE",
            Self::Vehicle => "VEHICLE",
        }
    }
}

/// A unit's turret, as its model gives it (`turret`): how far it turns either way, and where it is turned now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turret {
    pub extent: f64,
    pub yaw: f64,
}

/// The health shares at which a unit shows wear, and the sounds it makes (`wear`).
#[derive(Debug, Clone, PartialEq)]
pub struct Wear {
    pub at: Vec<f64>,
    pub sounds: Vec<String>,
}

/// A land unit: what the world reads of every unit, and what `spawn` gives it from its type
/// ([`LandWorld::spawn`](crate::LandWorld::spawn)).
#[derive(Debug, Clone, PartialEq)]
pub struct LandUnit {
    /// Its number, in the order the world made it.
    pub id: u32,
    /// Its type, by its place among the database's types.
    pub object_type: usize,
    pub side: i32,
    /// The squad it is in, by the squad's number.
    pub squad: Option<u32>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub dead: bool,
    pub health: f64,
    pub max_health: f64,
    pub shield: f64,
    pub max_shield: f64,
    pub hit_radius: f64,
    /// Its range before combat modifiers (`baseRange`); none where it has none.
    pub base_range: Option<f64>,
    /// The name dealt to it, where its type's list gives one.
    pub unit_name: Option<String>,
    /// The type it carries as a rider, the company's member it stands for (`rider`).
    pub rider: Option<usize>,
    /// Its place in its squad's formation, back and across (`off`).
    pub offset: [f64; 2],
    /// Its speed and turning, a second (`speed`, `turn`), and its turning when stopped (`stopTurn`).
    pub speed: f64,
    pub turn: f64,
    pub stop_turn: f64,
    pub untargetable: bool,
    pub armor: String,
    /// How high it is aimed at (`aimZ`).
    pub aim_z: f64,
    pub min_range: f64,
    pub kind: UnitKind,
    /// Whether it counts toward taking a capture point (`captures`).
    pub captures: bool,
    /// How high it floats or flies (`lift`), and hovers when it moves (`hoverH`).
    pub lift: f64,
    pub flies: bool,
    pub hover_height: f64,
    pub crusher: bool,
    pub supercrusher: bool,
    pub squashable: bool,
    pub squashable_big: bool,
    /// Its aim's spread against each category, in capitals (`inaccuracy`).
    pub inaccuracy: Vec<(String, f64)>,
    pub ranks: Option<Ranks>,
    pub wear: Option<Wear>,
    /// Whether it goes on foot (`foot`), its body's radius (`body`) and its need on the ground (`need`).
    pub foot: bool,
    pub body: f64,
    pub need: u32,
    pub pre_turns: bool,
    pub walk_transition: bool,
    /// Whether it was restored from a saved battle with its health (`restoring`).
    pub restoring: bool,
    /// Its model's box, scaled, from the room's models, for how much room it takes.
    pub model_box: Option<[[f64; 3]; 2]>,
    pub scale: f64,
    /// The way it is walking, point by point (`path`).
    pub path: Vec<paths::LandPoint>,
    /// Whether it is a structure built on a site (`structure`), and hidden by an ability (`cloaked`).
    pub structure: bool,
    pub cloaked: bool,
    /// How far it sees, read from its type when first asked (`sight`).
    pub sight: Option<f64>,
    /// When each team last saw it, by team (`vis`), and the sides its firing showed it to (`spotted`).
    pub vis: BTreeMap<i32, Glimpse>,
    pub spotted: Vec<Spot>,
    /// Whether it is inside another, a transport or a garrison (`inside`).
    pub inside: bool,
    /// How near an enemy may not bring reinforcements in round it, a structure (`noReinforce`).
    pub no_reinforce: Option<f64>,
    /// Until when its force abilities are kept off (`noForce`).
    pub no_force: Option<f64>,
    /// A structure's income stream and healing (`income`, `heals`), and whether it stands on a base's build site
    /// (`site.base`), which build sites give.
    pub income: Option<Income>,
    pub heals: Vec<Heal>,
    pub base_site: bool,
    /// Whether it is gone from the battle after dying (`gone`).
    pub gone: bool,
    /// Its combat modifiers (`cmods`), and what abilities and upgrades multiply of it (`mod`), which spawning gives.
    pub combat_mods: CombatMods<ModSource>,
    pub mods: Option<UnitMods>,
    /// Its energy: not yet asked for, none, or its pool (`energy`); and whether it is cut off from power
    /// (`unpowered`).
    pub energy: Option<Option<Energy>>,
    pub unpowered: bool,
    /// The surface under it as last read ([`Standing`]).
    pub standing: Standing,
    /// Kept out of the battle by a script (`limbo`), and from taking or being targets of opportunity
    /// (`noOpportunity`).
    pub limbo: bool,
    pub no_opportunity: bool,
    /// Until when an ability has it fight its own side (`confuseUntil`), and whether it is leaving the battle
    /// (`retreating`).
    pub confuse_until: Option<f64>,
    pub retreating: bool,
    /// Whether it may target what flies, as first worked out (`antiAir`).
    pub anti_air: Option<bool>,
    /// The priority set a script or plan gave it, by name (`prioSet`), and how near death its target must be to be
    /// kept (`stickiness`).
    pub priority_set: Option<String>,
    pub stickiness: Option<f64>,
    /// The damage it has taken, where its type tracks it (`dmgTrack`), and when it next looks for a better target
    /// (`rethinkAt`).
    pub damage_track: Option<DamageTrack>,
    pub rethink_at: Option<f64>,
    /// Whether it has a weapon (`weapon`), which arming gives (slice 14); its turret, which its model gives; and
    /// whether it is rooted (`rooted`) or set up (`setup`), which abilities give.
    pub armed: bool,
    pub turret: Option<Turret>,
    pub rooted: bool,
    pub setup: bool,
}

impl LandUnit {
    #[must_use]
    pub fn new(id: u32, object_type: usize, side: i32) -> Self {
        Self {
            id,
            object_type,
            side,
            squad: None,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            heading: 0.0,
            dead: false,
            health: 0.0,
            max_health: 0.0,
            shield: 0.0,
            max_shield: 0.0,
            hit_radius: 0.0,
            base_range: None,
            unit_name: None,
            rider: None,
            offset: [0.0; 2],
            speed: 0.0,
            turn: 0.0,
            stop_turn: 0.0,
            untargetable: false,
            armor: String::new(),
            aim_z: 0.0,
            min_range: 0.0,
            kind: UnitKind::Vehicle,
            captures: true,
            lift: 0.0,
            flies: false,
            hover_height: 0.0,
            crusher: false,
            supercrusher: false,
            squashable: false,
            squashable_big: false,
            inaccuracy: Vec::new(),
            ranks: None,
            wear: None,
            foot: false,
            body: 0.0,
            need: 1,
            pre_turns: false,
            walk_transition: false,
            restoring: false,
            model_box: None,
            scale: 1.0,
            path: Vec::new(),
            structure: false,
            cloaked: false,
            sight: None,
            vis: BTreeMap::new(),
            spotted: Vec::new(),
            inside: false,
            no_reinforce: None,
            no_force: None,
            income: None,
            heals: Vec::new(),
            base_site: false,
            gone: false,
            combat_mods: CombatMods::new(),
            mods: None,
            energy: None,
            unpowered: false,
            standing: Standing::default(),
            limbo: false,
            no_opportunity: false,
            confuse_until: None,
            retreating: false,
            anti_air: None,
            priority_set: None,
            stickiness: None,
            damage_track: None,
            rethink_at: None,
            armed: false,
            turret: None,
            rooted: false,
            setup: false,
        }
    }

    /// Its range with its range modifiers (`range`).
    #[must_use]
    pub fn range(&self) -> Option<f64> {
        self.base_range.map(|range| range * self.combat_factor(Mod::Range))
    }
}

/// A squad, or a company's part of one (`LandSquad`): its type, side and members; the rest comes with the slices
/// that use it.
#[derive(Debug, Clone, PartialEq)]
pub struct LandSquad {
    /// Its number (`id`), from the world's count (`SQUAD_ID`).
    pub id: u32,
    pub object_type: usize,
    pub side: i32,
    /// Its members, by their numbers, in the order they joined.
    pub members: Vec<u32>,
    /// The company it was made in, by the world's count (`COMPANY_ID`).
    pub company: Option<u32>,
    /// Whether its members are still being made (`forming`).
    pub forming: bool,
    /// The health it is counted at least at (`full`).
    pub full: f64,
    /// Where a script put it while it has no members (`scriptPosition`).
    pub script_position: Option<[f64; 3]>,
    /// How many members it gets as it is made (`expected`).
    pub expected: u32,
    /// The squads made with it in its company, by their numbers (`mates`).
    pub mates: Vec<u32>,
    /// What it was made of, to be made again from a saved battle (`roster`).
    pub roster: Vec<RosterEntry>,
    /// Whether it is a structure's (`structure`), the map's own (`native`), or a company still arriving, counted
    /// whole (`arriving`).
    pub structure: bool,
    pub native: bool,
    pub arriving: bool,
}

/// A member a squad was made with: its type, its rider and its place in the formation.
#[derive(Debug, Clone, PartialEq)]
pub struct RosterEntry {
    pub object_type: usize,
    pub rider: Option<usize>,
    pub offset: [f64; 2],
}

/// A member of a squad as `spawn` takes it back from a saved battle (`saved`): its type and rider by name, where it
/// stood, and its health and shields where the save kept them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedMember {
    pub object_type: String,
    pub rider: Option<String>,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub health: Option<f64>,
    pub shield: Option<f64>,
    pub offset: Option<[f64; 2]>,
}

/// A squad's totals over its members, which the world gives it in order.
#[derive(Debug, Clone, Copy)]
pub struct Members<'units> {
    pub squad: &'units LandSquad,
    pub units: &'units [&'units LandUnit],
}

impl LandSquad {
    #[must_use]
    pub fn new(id: u32, object_type: usize, side: i32) -> Self {
        Self {
            id,
            object_type,
            side,
            members: Vec::new(),
            company: None,
            forming: false,
            full: 0.0,
            script_position: None,
            expected: 0,
            mates: Vec::new(),
            roster: Vec::new(),
            structure: false,
            native: false,
            arriving: false,
        }
    }

    /// Whether it is gone: no members and none being made (`dead`).
    #[must_use]
    pub const fn dead(&self) -> bool {
        self.members.is_empty() && !self.forming
    }
}

impl Members<'_> {
    fn sum(&self, value: impl Fn(&LandUnit) -> f64) -> f64 {
        self.units.iter().fold(0.0, |sum, unit| sum + value(unit))
    }

    #[must_use]
    pub fn health(&self) -> f64 {
        self.sum(|unit| unit.health)
    }

    /// Its members' most health, its own at least (`maxHealth`).
    #[must_use]
    pub fn max_health(&self) -> f64 {
        let full = if self.squad.full.is_nan() || self.squad.full == 0.0 { 0.0 } else { self.squad.full };
        max(self.sum(|unit| unit.max_health), full)
    }

    /// Its health as a share of the most, from 0 to 1 (`healthFrac`).
    #[must_use]
    pub fn health_share(&self) -> f64 {
        let most = max(self.squad.full, self.sum(|unit| unit.max_health));
        let most = if most.is_nan() || most == 0.0 { 1.0 } else { most };
        max(0.0, min(1.0, self.health() / most))
    }

    #[must_use]
    pub fn shield(&self) -> f64 {
        self.sum(|unit| unit.shield)
    }

    #[must_use]
    pub fn max_shield(&self) -> f64 {
        self.sum(|unit| unit.max_shield)
    }

    /// Its first member's hit radius, 0 for none (`hitRadius`).
    #[must_use]
    pub fn hit_radius(&self) -> f64 {
        self.units
            .first()
            .map_or(0.0, |unit| if unit.hit_radius.is_nan() || unit.hit_radius == 0.0 { 0.0 } else { unit.hit_radius })
    }

    /// Its members' longest range (`maxRange`).
    #[must_use]
    pub fn max_range(&self) -> f64 {
        self.units.iter().fold(0.0, |longest, unit| {
            let range = unit.range().filter(|range| !range.is_nan() && *range != 0.0).unwrap_or(0.0);
            max(longest, range)
        })
    }

    /// Where it is: its first member's place, else where a script put it, else 0 (`x`, `y`, `z`).
    #[must_use]
    pub fn place(&self) -> [f64; 3] {
        if let Some(first) = self.units.first() {
            return [first.x, first.y, first.z];
        }
        let at = self.squad.script_position.unwrap_or([0.0; 3]);
        at.map(|value| if value.is_nan() || value == 0.0 { 0.0 } else { value })
    }

    /// The type its heroes are of: its first member's, else its own (`heroType`).
    #[must_use]
    pub fn hero_type(&self) -> usize {
        self.units.first().map_or(self.squad.object_type, |unit| unit.object_type)
    }
}
