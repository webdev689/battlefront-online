//! Asteroid fields, nebulae and ion storms (`sim.js`'s `addField`, `ionFieldAt`, `inIonStorm`, `updateFields`,
//! `randomHardpoint`, `hazardous`, `inHazard` and `clearOf`, and `orders.js`'s `fieldPassed`): the field a map object
//! makes, a unit's turn among them every quarter second, asteroids striking the ships they harm, a nebula's hold on
//! abilities and an ion storm's on shields, and the fields that harm a unit or squadron. The path finder steers ships
//! round them ([`paths`]); safe moves and attack spots keep clear of them. Their sounds and debris are the client's.

use std::f64::consts::TAU;

use paths::Field;
use xml::{Database, Object};

use crate::damage::Hit;
use crate::formation::Mover;
use crate::numbers::{STEPS_PER_SECOND, clamp, or_zero, rand, truthy};
use crate::orders::Order;
use crate::squad::SQUAD_RADIUS;
use crate::status::definitions;
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// Seconds between a unit's turns among the fields.
const FIELD_SECONDS: f64 = 0.25;

/// The kinds of ability that stay in play as their unit enters a nebula (`NEBULA_KEEPS`).
const NEBULA_KEEPS: [&str; 12] = [
    "HUNT",
    "LURE",
    "LUCKY_SHOT",
    "DEPLOY_TROOPERS",
    "DEPLOY_STORMTROOPERS",
    "SELF_DESTRUCT",
    "SPRINT",
    "ION_CANNON_SHOT",
    "SPOILER_LOCK",
    "MAXIMUM_FIREPOWER",
    "MAX_FIREPOWER",
    "STIM_PACK",
];

/// A unit among the fields, as its last turn among them found it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InFields {
    /// Seconds until its next turn among them, none before its first (`fieldTimer`).
    pub timer: Option<f64>,
    /// Whether it is in an asteroid field, a nebula and an ion storm (`inAsteroids`, `inNebula`, `inIon`).
    pub asteroids: bool,
    pub nebula: bool,
    pub ion: bool,
    /// Until when a nebula holds its abilities, 0 before one has (`abilityLock`).
    pub ability_lock: f64,
    /// When its shields last came due in an ion storm, -1 where they last did outside one (`ionStormAt`).
    pub ion_storm_at: f64,
    /// When asteroids striking it may show next, none before they first have (`asteroidFx`).
    pub shown_at: Option<f64>,
}

impl Default for InFields {
    fn default() -> Self {
        Self {
            timer: None,
            asteroids: false,
            nebula: false,
            ion: false,
            ability_lock: 0.0,
            ion_storm_at: -1.0,
            shown_at: None,
        }
    }
}

impl InFields {
    /// Whether a nebula holds the unit's abilities now.
    #[must_use]
    pub fn locked(&self, now: f64) -> bool {
        or_zero(self.ability_lock) > now
    }
}

/// The field a map object of a type makes where it stands, at a scale (`addField`): an asteroid field, a nebula, an
/// ion storm or more than one at once, reaching its type's Space_Obstacle_Radius by the scale; none of another type,
/// or reaching no further than 0.
#[must_use]
pub fn field_of(kind: &Object<'_>, x: f64, y: f64, scale: f64) -> Option<Field> {
    let says = |key: &str| kind.bool(key).unwrap_or(false);
    let (asteroid, nebula, ion) = (says("Is_Asteroid_Field"), says("Is_Nebula"), says("Is_Ion_Storm"));
    let radius = number_or(kind, "Space_Obstacle_Radius", 0.0) * scale;
    if !(asteroid || nebula || ion) || radius <= 0.0 {
        return None;
    }
    Some(Field { x, y, radius, asteroid, ion, nebula })
}

/// Whether an order to fly through fields of the kinds `through` names (4 asteroid fields, 8 ion storms, 16 nebulae)
/// lets one through a field, any of whose kinds it names (`fieldPassed`).
pub(crate) fn passed(field: &Field, through: u32) -> bool {
    through != 0
        && ((field.asteroid && through & 4 != 0)
            || (field.ion && through & 8 != 0)
            || (field.nebula && through & 16 != 0))
}

/// The square of how far a point is from a field's middle.
fn squared(field: &Field, [x, y]: [f64; 2]) -> f64 {
    let (dx, dy) = (x - field.x, y - field.y);
    dx * dx + dy * dy
}

/// Whether a point is in a field, its edge counted in.
fn within(field: &Field, at: [f64; 2]) -> bool {
    squared(field, at) <= field.radius * field.radius
}

/// Whether ion storms hold a unit's shields (`inIonStorm`): its shields last came due in one, less than
/// Ion_Storm_Shield_Disable_Time (5) seconds ago.
pub(crate) fn in_ion_storm(database: &Database, now: f64, unit: &Unit) -> bool {
    let at = unit.fields.ion_storm_at;
    at >= 0.0 && now - at < number_or(&database.constants(), "Ion_Storm_Shield_Disable_Time", 5.0)
}

/// Whether a unit stands in an ion storm (`ionFieldAt`).
pub(crate) fn ion_field_at(fields: &[Field], unit: &Unit) -> bool {
    fields.iter().any(|field| field.ion && within(field, [unit.x, unit.y]))
}

impl World {
    /// A unit's turn among the fields, while the battle has any and the unit is a player's: every quarter second,
    /// the first a share of one on by its number ([`World::update_fields`]). Whether it took one.
    pub(crate) fn field_turn(&mut self, database: &Database, place: usize, dt: f64) -> bool {
        let unit = &mut self.units[place];
        if self.fields.is_empty() || unit.player < 0 {
            return false;
        }
        let timer = unit.fields.timer.unwrap_or_else(|| f64::from(unit.id % 8) * 0.03) - dt;
        unit.fields.timer = Some(timer);
        if timer > 0.0 {
            return false;
        }
        unit.fields.timer = Some(FIELD_SECONDS);
        self.update_fields(database, place);
        true
    }

    /// A unit's turn among the fields (`updateFields`): which it is in. In a nebula its abilities are held for
    /// Nebula_Ability_Disable_Time (5) seconds more, and on entering one, each of its abilities in play but those a
    /// nebula keeps is switched off, a fighter's through its squadron. A ship that moves, out of hyperspace, among
    /// asteroid fields that harm it is struck by them ([`World::asteroids_strike`]).
    fn update_fields(&mut self, database: &Database, place: usize) {
        let unit = &self.units[place];
        let (mut asteroids, mut nebula, mut ion) = (0_u32, false, false);
        for field in self.fields.iter().filter(|field| within(field, [unit.x, unit.y])) {
            asteroids += u32::from(field.asteroid);
            nebula |= field.nebula;
            ion |= field.ion;
        }
        let now = self.time;
        let unit = &mut self.units[place];
        let entered = nebula && !unit.fields.nebula;
        unit.fields.asteroids = asteroids > 0;
        unit.fields.nebula = nebula;
        unit.fields.ion = ion;
        if nebula {
            unit.fields.ability_lock = now + number_or(&database.constants(), "Nebula_Ability_Disable_Time", 5.0);
            if entered {
                self.cancel_for_nebula(database, place);
            }
        }
        let unit = &self.units[place];
        if asteroids > 0 && unit.asteroid_damage && unit.speed > 0.0 && unit.hyper.is_none() {
            self.asteroids_strike(database, place, asteroids);
        }
    }

    /// Switches off each of a unit's abilities in play that a nebula does not keep, in turn, through its squadron
    /// where it is a fighter. Telling scripts that each was cancelled comes with them.
    fn cancel_for_nebula(&mut self, database: &Database, place: usize) {
        let unit = &self.units[place];
        let user = unit.wing.map_or(unit.id, |wing| wing.squad);
        let definitions = definitions(database, unit);
        for (index, definition) in definitions.iter().enumerate().take(unit.abilities.len()) {
            let kind = definition.kind.as_str();
            if self.units[place].abilities[index].active && !NEBULA_KEEPS.contains(&kind) {
                // The answer goes nowhere, as the reference's does.
                let _ = self.use_ability(database, user, kind, false, None);
            }
        }
    }

    /// Asteroids striking a ship among `count` asteroid fields, for a quarter second: for each field and step in it,
    /// a strike drawn at Asteroid_Field_Damage_Rate (0.2). Where any strike, at a point drawn within seven tenths of
    /// its hit radius, shown where due (then not again for 0.6 to 1.2 seconds, drawn), each deals its
    /// Asteroid_Field_Damage (20) as Damage_Asteroid to a hardpoint drawn ([`World::random_hardpoint`]) or the hull,
    /// while the ship lives.
    fn asteroids_strike(&mut self, database: &Database, place: usize, count: u32) {
        let constants = database.constants();
        let chance = number_or(&constants, "Asteroid_Field_Damage_Rate", 0.2);
        let steps = libm::round(FIELD_SECONDS * STEPS_PER_SECOND);
        let mut draws = steps * f64::from(count);
        let mut hits = 0_u32;
        while draws > 0.0 {
            if self.random.draw() <= chance {
                hits += 1;
            }
            draws -= 1.0;
        }
        if hits == 0 {
            return;
        }
        let reach = self.units[place].hit_radius * 0.7;
        // Where they strike only shows them: the draws are made as the reference makes them.
        rand(&mut self.random, 0.0, TAU);
        rand(&mut self.random, 0.0, reach);
        let now = self.time;
        if now >= self.units[place].fields.shown_at.unwrap_or(0.0) {
            self.units[place].fields.shown_at = Some(now + rand(&mut self.random, 0.6, 1.2));
        }
        let amount = number_or(&constants, "Asteroid_Field_Damage", 20.0);
        let id = self.units[place].id;
        for _ in 0..hits {
            if self.units[place].dead {
                break;
            }
            let hardpoint = self.random_hardpoint(place);
            let hit = Hit { damage_type: "Damage_Asteroid".to_owned(), hardpoint, ..Hit::default() };
            self.damage(database, id, amount, &hit);
        }
    }

    /// A hardpoint of a unit that can fall and stands, looked for from one drawn at random on (`randomHardpoint`):
    /// none where its hull is not held to its hardpoints, it has none, or none such stands.
    fn random_hardpoint(&mut self, place: usize) -> Option<(u32, usize)> {
        let unit = &self.units[place];
        let (id, count) = (unit.id, unit.hardpoints.len());
        if !unit.hardpoints_driven || count == 0 {
            return None;
        }
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a draw below 1 by the count")]
        let start = ((self.random.draw() * count as f64).floor() as usize).min(count - 1);
        let unit = &self.units[place];
        (0..count)
            .map(|step| (start + step) % count)
            .find(|&index| unit.hardpoints[index].destroyable && unit.hardpoints[index].alive)
            .map(|index| (id, index))
    }

    /// What a field test reads of a unit or squadron: its lead (a squadron's first fighter), the order it is under
    /// (a fighter's squadron's), where it is, and its radius (a squadron's 60).
    fn field_reader(&self, mover: Mover) -> (Option<&Unit>, &Order, [f64; 2], f64) {
        match mover {
            Mover::Unit(place) => {
                let unit = &self.units[place];
                let squad = unit.wing.and_then(|wing| self.squad(wing.squad));
                (Some(unit), squad.map_or(&unit.order, |squad| &squad.order), [unit.x, unit.y], unit.radius)
            }
            Mover::Squad(place) => {
                let squad = &self.squads[place];
                let lead = squad.fighters.first().and_then(|&fighter| self.unit(fighter));
                (lead, &squad.order, [squad.x, squad.y], SQUAD_RADIUS)
            }
        }
    }

    /// Whether a field harms a unit or squadron (`hazardous`): an asteroid field where its lead takes their damage, an
    /// ion storm where its lead has shields, but not one its order lets it fly through.
    pub(crate) fn hazardous(&self, field: &Field, mover: Mover) -> bool {
        let (lead, order, _, _) = self.field_reader(mover);
        let Some(lead) = lead else { return false };
        let harms = (field.asteroid && lead.asteroid_damage) || (field.ion && lead.max_shield > 0.0);
        harms && !passed(field, order.through)
    }

    /// Whether a unit or squadron, by number, stands inside a field that harms it, its edge left out (`inHazard`).
    #[must_use]
    pub fn in_hazard(&self, id: u32) -> bool {
        let Some(mover) = self.mover(id) else { return false };
        let (_, _, at, _) = self.field_reader(mover);
        self.fields.iter().any(|field| self.hazardous(field, mover) && squared(field, at) < field.radius * field.radius)
    }

    /// The point nearest one given that a unit or squadron, by number, may stand at clear of the fields that harm it
    /// but those of the kinds `through` names ([`World::clear_of_mover`]); the point itself where none is known.
    #[must_use]
    pub fn clear_of(&self, id: u32, at: [f64; 2], through: u32) -> [f64; 2] {
        self.mover(id).map_or(at, |mover| self.clear_of_mover(mover, at, through))
    }

    /// The point nearest one given clear of the fields that harm a unit or squadron (`clearOf`): up to six times,
    /// the first such field (but one of a kind `through` names) the point is within, its radius and half the room
    /// it keeps (its radius, else 40, and 60) about it, pushes it straight out to the field's radius and that room,
    /// within the map; from its very middle, out away from the map's middle.
    pub(crate) fn clear_of_mover(&self, mover: Mover, [mut x, mut y]: [f64; 2], through: u32) -> [f64; 2] {
        let (_, _, _, radius) = self.field_reader(mover);
        let room = (if truthy(radius) { radius } else { 40.0 }) + 60.0;
        for _ in 0..6 {
            let near = |field: &&Field| {
                let reach = field.radius + room * 0.5;
                self.hazardous(field, mover) && !passed(field, through) && squared(field, [x, y]) < reach * reach
            };
            let Some(field) = self.fields.iter().find(near) else { break };
            let (mut dx, mut dy) = (x - field.x, y - field.y);
            let mut distance = js::hypot(&[dx, dy]);
            if distance < 1.0 {
                (dx, dy) = (-field.x, -field.y);
                distance = js::hypot(&[dx, dy]);
                distance = if truthy(distance) { distance } else { 1.0 };
            }
            x = clamp(field.x + (dx / distance) * (field.radius + room), self.min[0], self.max[0]);
            y = clamp(field.y + (dy / distance) * (field.radius + room), self.min[1], self.max[1]);
        }
        [x, y]
    }

    /// Whether a field keeps a ship from a spot near where its target will be (`obstacleAt`'s fields): each taken as
    /// the first of an asteroid field, ion storm and nebula it is, but one the group may fly through, an asteroid field
    /// that does not harm the ship, and a kind the ship or that place stands in already; it keeps the ship out where
    /// the spot is within its radius and the ship's room.
    pub(crate) fn field_blocks(&self, ship: usize, through: u32, at: [f64; 2], room: f64, target: [f64; 2]) -> bool {
        let unit = &self.units[ship];
        let inside = |point: [f64; 2], kind: fn(&Field) -> bool| {
            self.fields.iter().any(|field| kind(field) && squared(field, point) < field.radius * field.radius)
        };
        let either = |kind: fn(&Field) -> bool| inside([unit.x, unit.y], kind) || inside(target, kind);
        for field in &self.fields {
            let kind: fn(&Field) -> bool = if field.asteroid {
                |field| field.asteroid
            } else if field.ion {
                |field| field.ion
            } else if field.nebula {
                |field| field.nebula
            } else {
                continue;
            };
            let harmless = field.asteroid && !self.hazardous(field, Mover::Unit(ship));
            if passed(field, through) || harmless || either(kind) {
                continue;
            }
            let reach = field.radius + room;
            if squared(field, at) < reach * reach {
                return true;
            }
        }
        false
    }
}
