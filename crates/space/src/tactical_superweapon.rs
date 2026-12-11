//! Tactical superweapons (`tacticalsuperweapon.js`'s `TacticalSuperweapons`): a Death Star in a campaign's battle that
//! closes on the planet's target and, once a player fires it, powers up, fires and destroys the planet. Its record of
//! each runs a state machine a step at a time: 0 idle, 2 turned to its target, 3 closing, 4 in range and slowing, 5
//! powering up, 6 and 7 opening fire, 8 its attack playing out, 9 the planet's target destroyed, 10 waiting to put
//! down what the target leaves, 12 waiting after, 13 done. The camera, music, voice, what the planet leaves, the
//! target gone and the planet destroyed are told as events; its sounds and animations are the client's. Deciding
//! whether the planet's fall wins the battle (`destroyPlanet`, `requestVictory`) comes with a campaign's battle.

use xml::{Database, Object};

use crate::events::Event;
use crate::unit_type::number_or;
use crate::world::World;

/// Whether a type is a tactical superweapon (`isTacticalSuperweapon`).
#[must_use]
pub fn is_tactical_superweapon(kind: &Object<'_>) -> bool {
    kind.behaviors().iter().any(|behavior| behavior == "TACTICAL_SUPER_WEAPON")
}

/// Whether a type is what a tactical superweapon fires at: the planet's stand-in on the map
/// (`isSuperweaponTarget`).
#[must_use]
pub fn is_superweapon_target(kind: &Object<'_>) -> bool {
    kind.behaviors().iter().any(|behavior| behavior == "DUMMY_TACTICAL_SUPER_WEAPON_TARGET")
}

/// To the nearest single, as `Math.fround` rounds.
#[expect(clippy::cast_possible_truncation, reason = "Math.fround: to the nearest single")]
pub(crate) fn fround(number: f64) -> f64 {
    f64::from(number as f32)
}

/// The frames a number of seconds lasts, whole (`Math.trunc(f(30 * seconds))`).
pub(crate) fn frames(seconds: f64) -> f64 {
    fround(30.0 * seconds).trunc()
}

/// The planet a campaign's battle is fought over: its type, by its place among the database's, and whether it is
/// destroyed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuperweaponPlanet {
    pub kind: usize,
    pub destroyed: bool,
}

/// Where a target stood, and how it was turned and scaled, when it was destroyed (`transform`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rotation: [f64; 3],
    pub scale: f64,
}

/// What a tactical superweapon fires at: a map object of the neutral side, scenery to the client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuperweaponTarget {
    pub kind: usize,
    pub at: Transform,
    pub dead: bool,
}

/// A tactical superweapon's record (`records`' values).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuperweaponRecord {
    /// Its unit, by number.
    pub unit: u32,
    pub state: u8,
    /// Whether its first turn has placed it.
    pub initialized: bool,
    /// What it fires at, by its place among the targets, and the type of what it closed on (`targetType`).
    pub target: Option<usize>,
    pub target_kind: Option<usize>,
    /// Its speed and what is added to it each step; the steps left to wait; and how far it last stood from where it
    /// fires (`previousDistance`).
    pub speed: f64,
    pub acceleration: f64,
    pub left: f64,
    pub previous_distance: f64,
    /// Where its target stood when it was destroyed.
    pub transform: Option<Transform>,
    /// Whether its firing holds the battle's victory back, until its firing ends or is cut short.
    pub holding: bool,
}

/// A player's order to a tactical superweapon, carried out at the next step: to close on its target, else to fire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuperweaponCommand {
    pub unit: u32,
    pub player: i32,
    pub approach: bool,
}

/// The battle's tactical superweapons (`TacticalSuperweapons`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TacticalSuperweapons {
    /// The planet fought over, where the battle is a campaign's, and the team defending it, by number.
    pub planet: Option<SuperweaponPlanet>,
    pub defender: Option<i32>,
    /// Its superweapons' records, in the order added, and what they fire at, in the map's order.
    pub records: Vec<SuperweaponRecord>,
    pub targets: Vec<SuperweaponTarget>,
    /// How many firings hold the battle's victory back (`disableDepth`).
    pub disable_depth: u32,
    /// The players' orders waiting for the next step (`events`).
    pub commands: Vec<SuperweaponCommand>,
    /// The steps taken with a superweapon to take them, and whether one has destroyed the planet, and which.
    pub frame: u64,
    pub destroyed: bool,
    pub destroyer: Option<u32>,
}

impl TacticalSuperweapons {
    /// A battle's, of a planet and the team defending it.
    #[must_use]
    pub fn new(planet: Option<SuperweaponPlanet>, defender: Option<i32>) -> Self {
        Self { planet, defender, ..Self::default() }
    }

    /// A unit's record, where it is a superweapon of the battle's (`record`).
    #[must_use]
    pub fn record(&self, unit: u32) -> Option<&SuperweaponRecord> {
        self.records.iter().find(|record| record.unit == unit)
    }

    /// Whether the planet may yet be destroyed (`eligible`): there is one, it stands, and its type lets it.
    #[must_use]
    pub fn eligible(&self, database: &Database) -> bool {
        self.planet.is_some_and(|planet| {
            !planet.destroyed
                && database
                    .types
                    .at(planet.kind)
                    .is_none_or(|kind| kind.bool("Planet_Is_Destroyable_By_TSW") != Some(false))
        })
    }

    /// Whether a unit's superweapon is in range and may fire (`ready`).
    #[must_use]
    pub fn ready(&self, unit: u32) -> bool {
        self.record(unit).is_some_and(|record| record.state == 4)
    }

    /// Adds a map object a superweapon fires at, where its type is one and the planet is not destroyed already
    /// (`addTarget`, as the battle thread adds the map's objects, each once, in the map's order).
    pub fn add_target(&mut self, kind: &Object<'_>, at: Transform) {
        if is_superweapon_target(kind) && !self.planet.is_some_and(|planet| planet.destroyed) {
            self.targets.push(SuperweaponTarget { kind: kind.place(), at, dead: false });
        }
    }
}

impl World {
    fn superweapons(&mut self) -> &mut TacticalSuperweapons {
        self.tactical_superweapons.get_or_insert_with(TacticalSuperweapons::default)
    }

    /// A tactical superweapon's record, by its unit's number, and where it is among them.
    pub(crate) fn superweapon_at(&self, unit: u32) -> Option<usize> {
        self.tactical_superweapons.as_ref()?.records.iter().position(|record| record.unit == unit)
    }

    /// Gives the battle its tactical superweapons (`installTacticalBattle`, as the battle thread sets them up): its
    /// planet, defender and targets, then every standing unit that is one.
    pub fn install_tactical_superweapons(&mut self, database: &Database, manager: TacticalSuperweapons) {
        self.tactical_superweapons = Some(manager);
        let standing: Vec<u32> = self.units.iter().filter(|unit| !unit.dead).map(|unit| unit.id).collect();
        for unit in standing {
            self.add_tactical_superweapon(database, unit);
        }
    }

    /// Takes a unit as one of the battle's tactical superweapons, where the battle has them and its type is one
    /// (`add`). A squadron never is: see The world: tactical superweapons.
    pub fn add_tactical_superweapon(&mut self, database: &Database, unit: u32) {
        let Some(kind) = self.unit(unit).and_then(|unit| database.types.at(unit.kind)) else { return };
        if self.tactical_superweapons.is_none()
            || !is_tactical_superweapon(&kind)
            || self.superweapon_at(unit).is_some()
        {
            return;
        }
        self.superweapons().records.push(SuperweaponRecord {
            unit,
            state: 0,
            initialized: false,
            target: None,
            target_kind: None,
            speed: 0.0,
            acceleration: 0.0,
            left: 0.0,
            previous_distance: 0.0,
            transform: None,
            holding: false,
        });
    }

    /// The first of the battle's tactical superweapons still standing, where it is the player's or none is asked
    /// (`first`).
    #[must_use]
    pub fn first_superweapon(&self, player: Option<i32>) -> Option<u32> {
        let records = &self.tactical_superweapons.as_ref()?.records;
        let first = records.iter().map(|record| record.unit).find(|&id| self.superweapon_standing(id))?;
        player.is_none_or(|player| self.unit(first).is_some_and(|unit| unit.player == player)).then_some(first)
    }

    /// Whether a unit is on the map and has not fallen.
    fn superweapon_standing(&self, unit: u32) -> bool {
        self.unit(unit).is_some_and(|unit| !unit.dead)
    }

    /// A unit's side, in capitals: its player's faction, the neutral side's where it has none (`faction`).
    fn faction_key(&self, unit: u32) -> String {
        let name = self.unit(unit).and_then(|unit| self.player(unit.player)).map(|player| player.faction_name.as_str());
        name.filter(|name| !name.is_empty()).unwrap_or("Neutral").to_uppercase()
    }

    /// The nearest standing target not of a superweapon's side, by its place, the first of any as near (`nearest`).
    pub(crate) fn nearest_superweapon_target(&self, unit: u32) -> Option<usize> {
        let manager = self.tactical_superweapons.as_ref()?;
        let at = self.unit(unit)?;
        let side = self.faction_key(unit);
        let (mut target, mut best) = (None, f64::INFINITY);
        for (place, candidate) in manager.targets.iter().enumerate() {
            if candidate.dead || side == "NEUTRAL" {
                continue;
            }
            let [dx, dy, dz] = [candidate.at.x - at.x, candidate.at.y - at.y, candidate.at.z - at.z];
            let distance = dx * dx + dy * dy + dz * dz;
            if distance < best {
                (best, target) = (distance, Some(place));
            }
        }
        target
    }

    /// Sets a superweapon closing on the nearest target, where it stands, is idle and the planet may be destroyed
    /// (`approach`); whether it did. A fallen one does not: see The world: tactical superweapons.
    pub fn approach_superweapon(&mut self, database: &Database, unit: u32) -> bool {
        let Some(at) = self.superweapon_at(unit).filter(|_| self.superweapon_standing(unit)) else { return false };
        let manager = self.tactical_superweapons.as_ref().expect("a record is the manager's");
        if manager.records[at].state != 0 || !manager.eligible(database) {
            return false;
        }
        let Some(target) = self.nearest_superweapon_target(unit) else { return false };
        let manager = self.superweapons();
        let kind = manager.targets[target].kind;
        let record = &mut manager.records[at];
        (record.target, record.target_kind, record.state) = (Some(target), Some(kind), 2);
        true
    }

    /// Fires a superweapon that stands in range at its standing target, where the planet may be destroyed (`fire`): it
    /// powers up for its countdown and holds the battle's victory back. Whether it did.
    pub fn fire_superweapon(&mut self, database: &Database, unit: u32) -> bool {
        let Some(at) = self.superweapon_at(unit).filter(|_| self.superweapon_standing(unit)) else { return false };
        let manager = self.tactical_superweapons.as_ref().expect("a record is the manager's");
        let record = manager.records[at];
        let standing = record.target.is_some_and(|target| !manager.targets[target].dead);
        if record.state != 4 || !standing || !manager.eligible(database) {
            return false;
        }
        let Some(kind) = self.unit(unit).and_then(|unit| database.types.at(unit.kind)) else { return false };
        let target = record.target.expect("a standing target");
        self.events.push(Event::SuperweaponCamera { unit, target });
        let manager = self.superweapons();
        let record = &mut manager.records[at];
        record.state = 5;
        record.left = frames(number_or(&kind, "TSW_Power_Up_Countdown_Seconds", 0.0));
        record.holding = true;
        manager.disable_depth += 1;
        let music = kind.str("TSW_MusicEvent_Activation_Start").to_owned();
        self.events.push(Event::SuperweaponMusic { name: music });
        true
    }

    /// A player's order to a superweapon of theirs, carried out at the next step: to close on its target where it is
    /// idle, else to fire where it is in range (`command`). Whether it was taken.
    pub fn command_superweapon(&mut self, database: &Database, unit: u32, player: i32) -> bool {
        let Some(at) = self.superweapon_at(unit) else { return false };
        let theirs = self.superweapon_standing(unit) && self.unit(unit).is_some_and(|unit| unit.player == player);
        let manager = self.superweapons();
        let state = manager.records[at].state;
        if !theirs || !manager.eligible(database) || !matches!(state, 0 | 4) {
            return false;
        }
        manager.commands.push(SuperweaponCommand { unit, player, approach: state == 0 });
        true
    }
}
