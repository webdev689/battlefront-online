//! Orders given to a group (`orders.js`): where each of a group moved together stands once there
//! (`formationSlots`), the pace each goes at so that they arrive together (`formationSpeeds`), when each ship of a
//! layer sets off (`staggerStarts`), and the orders themselves: a move (`orderMove`), a move to points of the
//! player's own (`orderPlaced`), a guard (`orderGuard`) and a stop (`orderStop`). The squadrons of a move travel
//! together in wings ([`crate::wings`]); an attack and its attack spots come with their slice.

use xml::{Database, Object};

use crate::numbers::truthy;
use crate::orders::{Order, OrderKind};
use crate::squad::SQUAD_RADIUS;
use crate::unit_type::number_or;
use crate::world::World;

/// A unit or squadron a group order is given to, by its place among the world's units or squadrons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mover {
    Unit(usize),
    Squad(usize),
}

/// What a group order reads of one it moves: whether it is a squadron, where it stands, its layer, size, turn and
/// speeds, its heading, and whether it is a ship of a layer that sets off in turn (`layered`), and dead.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Body {
    pub squad: bool,
    pub x: f64,
    pub y: f64,
    pub layer: u32,
    pub radius: f64,
    pub turn_rate: f64,
    pub max_speed: f64,
    pub speed: f64,
    pub heading: f64,
    pub layered: bool,
    pub dead: bool,
}

/// How a move is given (`orderMove`'s flags): attacking what it meets on the way, added after the moves already
/// under way (`waypoint`), to points clear of the fields that would harm each (`safe`), through the fields given as
/// bits (`through`), and each at its own top speed with no formation pace or wings (`rush`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoveOptions {
    pub attack_move: bool,
    pub waypoint: bool,
    pub safe: bool,
    pub through: u32,
    pub rush: bool,
}

/// The constants the room keeps for a unit's room in a formation (`occupation`): how far its radius counts, and its
/// turning circle (`OccupationRadiusCoefficientSpace`, 1.2, and `WaitOperatorSpeedCoefficient`, 0.2).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Occupation {
    radius: f64,
    turning: f64,
}

impl Occupation {
    pub(crate) fn read(constants: &Object<'_>) -> Self {
        Self {
            radius: number_or(constants, "OccupationRadiusCoefficientSpace", 1.2),
            turning: number_or(constants, "WaitOperatorSpeedCoefficient", 0.2),
        }
    }

    /// The room one takes in a formation (`occupation`): its radius (40 where none) by the coefficient, and its
    /// turning circle (none for a squadron) by the other; half its length where more, which comes with models.
    pub(crate) fn of(self, body: &Body) -> f64 {
        let turning = if !body.squad && body.turn_rate > 0.0 { body.max_speed / body.turn_rate } else { 0.0 };
        let radius = if truthy(body.radius) { body.radius } else { 40.0 };
        js::max(0.0, radius * self.radius + turning * self.turning)
    }

    /// A unit's room in a formation (`occupation`).
    pub(crate) fn of_unit(self, unit: &crate::unit::Unit) -> f64 {
        let turning = if unit.turn_rate > 0.0 { unit.max_speed / unit.turn_rate } else { 0.0 };
        let radius = if truthy(unit.radius) { unit.radius } else { 40.0 };
        js::max(0.0, radius * self.radius + turning * self.turning)
    }
}

/// A sum's mean (`centreOf`), over one at least.
pub(crate) fn centre_of(points: impl Iterator<Item = [f64; 2]>) -> [f64; 2] {
    let (mut x, mut y, mut count) = (0.0, 0.0, 0usize);
    for [px, py] in points {
        (x, y, count) = (x + px, y + py, count + 1);
    }
    let count = js::max(1.0, count as f64);
    [x / count, y / count]
}

/// Where each of a group moved to a point stands (`formationSlots`), one alone at the point itself. The squadrons,
/// and the units of each layer, are placed apart, nearest their own centre first: the first beyond the point by its
/// room along its way from that centre (unless alone), each other stepped out along its own way, by a quarter of its
/// room and 50 at least, until clear of those placed, 30 steps at most, else at the point.
pub(crate) fn formation_slots(bodies: &[Body], [x, y]: [f64; 2], occupation: Occupation) -> Vec<[f64; 2]> {
    if bodies.len() <= 1 {
        return vec![[x, y]];
    }
    let mut slots = vec![[f64::NAN; 2]; bodies.len()];
    let mut layers: Vec<(Option<u32>, Vec<usize>)> = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        let key = (!body.squad).then_some(body.layer);
        match layers.iter_mut().find(|(layer, _)| *layer == key) {
            Some((_, members)) => members.push(index),
            None => layers.push((key, vec![index])),
        }
    }
    for (_, members) in &mut layers {
        let [cx, cy] = centre_of(members.iter().map(|&index| [bodies[index].x, bodies[index].y]));
        let from_centre = |index: &usize| js::hypot(&[bodies[*index].x - cx, bodies[*index].y - cy]);
        js::sort_by(members, |first, second| from_centre(first) - from_centre(second));
        let mut placed: Vec<[f64; 3]> = Vec::new();
        for (rank, &index) in members.iter().enumerate() {
            let body = &bodies[index];
            let room = occupation.of(body);
            let (mut vx, mut vy) = (body.x - cx, body.y - cy);
            let mut length = js::hypot(&[vx, vy]);
            if length < 1e-3 {
                (vx, vy) = (body.x - x, body.y - y);
                length = js::hypot(&[vx, vy]);
            }
            if length < 1e-3 {
                (vx, vy, length) = (1.0, 0.0, 1.0);
            }
            (vx, vy) = (vx / length, vy / length);
            let (mut px, mut py) = (x, y);
            if rank == 0 {
                if members.len() > 1 {
                    (px, py) = (px + vx * room, py + vy * room);
                }
            } else {
                let step = js::max(50.0, room * 0.25);
                let mut clear = false;
                for _ in 0..30 {
                    clear = placed.iter().all(|&[qx, qy, qr]| js::hypot(&[px - qx, py - qy]) >= qr + room);
                    if clear {
                        break;
                    }
                    (px, py) = (px + vx * step, py + vy * step);
                }
                if !clear {
                    (px, py) = (x, y);
                }
            }
            placed.push([px, py, room]);
            slots[index] = [px, py];
        }
    }
    slots
}

/// How long one takes to reach a point (`travelTime`): a squadron at its speed (1 at least); a unit at its top speed
/// (1 at least), and half the turn to face it at its turn rate (0.01 at least).
pub(crate) fn travel_time(body: &Body, [x, y]: [f64; 2]) -> f64 {
    let distance = js::hypot(&[x - body.x, y - body.y]);
    if body.squad {
        return distance / js::max(1.0, body.speed);
    }
    let turn = libm::atan2(y - body.y, x - body.x) - body.heading;
    let turn = libm::fabs(libm::atan2(libm::sin(turn), libm::cos(turn)));
    distance / js::max(1.0, body.max_speed) + (turn * 0.5) / js::max(0.01, body.turn_rate)
}

/// The share of its speed each of a group goes at to reach the point together (`formationSpeeds`): its travel time's
/// share of the longest, the room's idle movement speed (`SpaceIdleMovementSpeed`) at least; all of it for a squadron,
/// one alone, or where none has far to go.
pub(crate) fn formation_speeds(bodies: &[Body], goal: [f64; 2], floor: f64) -> Vec<f64> {
    let times: Vec<f64> = bodies.iter().map(|body| if body.squad { 0.0 } else { travel_time(body, goal) }).collect();
    let longest = times.iter().fold(0.0, |longest, &time| js::max(longest, time));
    bodies
        .iter()
        .zip(&times)
        .map(|(body, &time)| {
            if body.squad || longest <= 0.0 || bodies.len() < 2 {
                1.0
            } else {
                js::max(floor / js::max(1.0, body.max_speed), js::min(1.0, time / longest))
            }
        })
        .collect()
}

/// When each live ship of a layer of a group moved to a point sets off (`staggerStarts`), by layer: the one furthest
/// ahead of its layer's centre towards the point first, then each after another `SpacePathfindFrameDelayDelta`
/// frames (2), the first given of equals first. None for squadrons, nor for ships of no layer.
pub(crate) fn stagger_starts(bodies: &[Body], [gx, gy]: [f64; 2], now: f64, every: f64) -> Vec<Option<f64>> {
    let mut starts = vec![None; bodies.len()];
    for layer in [1, 2, 4, 8] {
        let list: Vec<usize> = (0..bodies.len())
            .filter(|&at| bodies[at].layered && !bodies[at].dead && bodies[at].layer == layer)
            .collect();
        if list.is_empty() {
            continue;
        }
        let [cx, cy] = centre_of(list.iter().map(|&at| [bodies[at].x, bodies[at].y]));
        let (mut dx, mut dy) = (gx - cx, gy - cy);
        let length = js::hypot(&[dx, dy]);
        if length > 0.0 {
            (dx, dy) = (dx / length, dy / length);
        }
        let mut ranked: Vec<(usize, usize, f64)> = list
            .iter()
            .enumerate()
            .map(|(rank, &at)| (at, rank, (bodies[at].x - cx) * dx + (bodies[at].y - cy) * dy))
            .collect();
        js::sort_by(&mut ranked, |first, second| {
            let ahead = second.2 - first.2;
            if ahead != 0.0 && !ahead.is_nan() { ahead } else { first.1 as f64 - second.1 as f64 }
        });
        for (step, &(at, _, _)) in ranked.iter().enumerate() {
            starts[at] = Some(now + step as f64 * every);
        }
    }
    starts
}

impl World {
    /// A unit or squadron by its number, as a group order takes it.
    pub(crate) fn mover(&self, id: u32) -> Option<Mover> {
        self.place_of(id).map(Mover::Unit).or_else(|| self.squad_place(id).map(Mover::Squad))
    }

    /// The units and squadrons of those numbered that a group order moves: squadrons, and units that move.
    fn movers(&self, ids: &[u32]) -> Vec<Mover> {
        ids.iter()
            .filter_map(|&id| self.mover(id))
            .filter(|&mover| match mover {
                Mover::Unit(place) => self.units[place].is_mobile,
                Mover::Squad(_) => true,
            })
            .collect()
    }

    /// What a group order reads of a unit or squadron ([`Body`]).
    pub(crate) fn body(&self, database: &Database, mover: Mover) -> Body {
        match mover {
            Mover::Unit(place) => {
                let unit = &self.units[place];
                Body {
                    squad: false,
                    x: unit.x,
                    y: unit.y,
                    layer: unit.layer,
                    radius: unit.radius,
                    turn_rate: unit.turn_rate,
                    max_speed: unit.max_speed,
                    speed: unit.speed,
                    heading: unit.heading,
                    layered: crate::wings::layered(database, unit),
                    dead: unit.dead,
                }
            }
            Mover::Squad(place) => {
                let squad = &self.squads[place];
                Body {
                    squad: true,
                    x: squad.x,
                    y: squad.y,
                    layer: 0,
                    radius: SQUAD_RADIUS,
                    turn_rate: f64::NAN,
                    max_speed: f64::NAN,
                    speed: squad.speed,
                    heading: squad.heading,
                    layered: false,
                    dead: squad.dead,
                }
            }
        }
    }

    /// A unit's or squadron's order.
    pub(crate) fn order_of(&self, mover: Mover) -> Order {
        match mover {
            Mover::Unit(place) => self.units[place].order,
            Mover::Squad(place) => self.squads[place].order,
        }
    }

    /// Gives a unit or squadron an order (`setOrder`).
    pub(crate) fn give(&mut self, mover: Mover, order: Order, keep_queue: bool) {
        match mover {
            Mover::Unit(place) => self.set_order(place, order, keep_queue),
            Mover::Squad(place) => self.set_squad_order(place, order, keep_queue),
        }
    }

    /// A squadron moved with the ship it guarded goes back to guarding that ship once there (`keepGuard`): the one
    /// its guard order names, or that its last move kept, where that ship lives and is among those moved.
    fn keep_guard(&self, mover: Mover, order: &mut Order, movers: &[Mover]) {
        let Mover::Squad(place) = mover else { return };
        let was = self.squads[place].order;
        let guarded = if was.kind == OrderKind::Guard { was.target } else { was.guard };
        let Some(ship) = guarded.and_then(|id| self.place_of(id)) else { return };
        if !self.units[ship].dead && movers.contains(&Mover::Unit(ship)) {
            order.guard = Some(self.units[ship].id);
        }
    }

    /// Moves the units and squadrons numbered to a point (`orderMove`), those that move: each to its spot of the
    /// formation about the point, at the pace that brings them in together, squadrons travelling in wings and each
    /// layer's ships setting off in turn ([`MoveOptions`] says how). Added after moves under way, it goes to the end
    /// of each one's queue, the formation reckoned from where each will be. How many it moves.
    pub fn order_move(&mut self, database: &Database, ids: &[u32], at: [f64; 2], options: MoveOptions) -> usize {
        let movers = self.movers(ids);
        let constants = database.constants();
        let occupation = Occupation::read(&constants);
        let floor = number_or(&constants, "SpaceIdleMovementSpeed", 0.0);
        let kind = if options.attack_move { OrderKind::AttackMove } else { OrderKind::Move };
        let moving = |world: &Self, mover: Mover| world.order_of(mover).is_move();
        let group = movers.len() as f64;
        let mut bodies: Vec<Body> = movers.iter().map(|&mover| self.body(database, mover)).collect();
        if options.waypoint && movers.iter().any(|&mover| moving(self, mover)) {
            for (body, &mover) in bodies.iter_mut().zip(&movers) {
                let queue = match mover {
                    Mover::Unit(place) => &self.units[place].queue,
                    Mover::Squad(place) => &self.squads[place].queue,
                };
                let last = queue.last().copied().or_else(|| moving(self, mover).then(|| self.order_of(mover)));
                if let Some(last) = last {
                    [body.x, body.y] = last.point.unwrap_or([f64::NAN; 2]);
                }
            }
            let slots = formation_slots(&bodies, at, occupation);
            let paces = if options.rush { vec![1.0; movers.len()] } else { formation_speeds(&bodies, at, floor) };
            for (index, &mover) in movers.iter().enumerate() {
                let point = Some(slots[index]);
                let mut leg =
                    Order { point, pace: Some(paces[index]), group, through: options.through, ..Order::of(kind) };
                self.keep_guard(mover, &mut leg, &movers);
                if moving(self, mover) {
                    match mover {
                        Mover::Unit(place) => self.units[place].queue.push(leg),
                        Mover::Squad(place) => self.squads[place].queue.push(leg),
                    }
                } else {
                    self.give(mover, leg, false);
                }
            }
            return movers.len();
        }
        let mut slots = formation_slots(&bodies, at, occupation);
        if options.safe {
            for (slot, &mover) in slots.iter_mut().zip(&movers) {
                *slot = self.clear_of_mover(mover, *slot, options.through);
            }
        }
        let paces = if options.rush { vec![1.0; movers.len()] } else { formation_speeds(&bodies, at, floor) };
        let wings = if options.rush {
            vec![None; movers.len()]
        } else {
            self.compose_wings(database, &movers, kind, at, None, false)
        };
        let every = number_or(&constants, "SpacePathfindFrameDelayDelta", 2.0) / 30.0;
        let starts = stagger_starts(&bodies, at, self.time, every);
        for (index, &mover) in movers.iter().enumerate() {
            let point = Some(slots[index]);
            let mut order =
                Order { point, pace: Some(paces[index]), group, through: options.through, ..Order::of(kind) };
            order.wing = wings[index];
            self.keep_guard(mover, &mut order, &movers);
            order.start_at = starts[index];
            self.give(mover, order, false);
        }
        movers.len()
    }

    /// Moves units and squadrons each to a point of the player's own (`orderPlaced`), the units facing the way given,
    /// at the pace that brings them in together, squadrons in wings and ships setting off in turn, as a move does,
    /// reckoned from the points' centre. How many it moves.
    pub fn order_placed(
        &mut self,
        database: &Database,
        placed: &[(u32, [f64; 2])],
        face: Option<f64>,
        attack_move: bool,
    ) -> usize {
        let placed: Vec<(Mover, [f64; 2])> =
            placed.iter().filter_map(|&(id, at)| self.mover(id).map(|mover| (mover, at))).collect();
        let movers: Vec<Mover> = placed.iter().map(|&(mover, _)| mover).collect();
        let constants = database.constants();
        let kind = if attack_move { OrderKind::AttackMove } else { OrderKind::Move };
        let centre = centre_of(placed.iter().map(|&(_, at)| at));
        let bodies: Vec<Body> = movers.iter().map(|&mover| self.body(database, mover)).collect();
        let paces = formation_speeds(&bodies, centre, number_or(&constants, "SpaceIdleMovementSpeed", 0.0));
        let wings = self.compose_wings(database, &movers, kind, centre, None, false);
        let every = number_or(&constants, "SpacePathfindFrameDelayDelta", 2.0) / 30.0;
        let starts = stagger_starts(&bodies, centre, self.time, every);
        let group = placed.len() as f64;
        for (index, &(mover, at)) in placed.iter().enumerate() {
            let face = if matches!(mover, Mover::Squad(_)) { None } else { face };
            let mut order = Order { point: Some(at), pace: Some(paces[index]), group, face, ..Order::of(kind) };
            order.wing = wings[index];
            self.keep_guard(mover, &mut order, &movers);
            order.start_at = starts[index];
            self.give(mover, order, false);
        }
        placed.len()
    }

    /// Sets the units and squadrons numbered that move to guard (`orderGuard`): the unit or squadron given, else each
    /// its spot of the formation about the point. How many it sets.
    pub fn order_guard(
        &mut self,
        database: &Database,
        ids: &[u32],
        target: Option<u32>,
        at: [f64; 2],
        through: u32,
    ) -> usize {
        let movers = self.movers(ids);
        if target.is_some() {
            for &mover in &movers {
                self.give(mover, Order { target, through, ..Order::of(OrderKind::Guard) }, false);
            }
            return movers.len();
        }
        let occupation = Occupation::read(&database.constants());
        let bodies: Vec<Body> = movers.iter().map(|&mover| self.body(database, mover)).collect();
        let slots = formation_slots(&bodies, at, occupation);
        for (index, &mover) in movers.iter().enumerate() {
            self.give(mover, Order { point: Some(slots[index]), through, ..Order::of(OrderKind::Guard) }, false);
        }
        movers.len()
    }

    /// Stops the units and squadrons numbered (`orderStop`): those that move idle, and each unit lets its target go.
    pub fn order_stop(&mut self, ids: &[u32]) {
        for &id in ids {
            let Some(mover) = self.mover(id) else { continue };
            match mover {
                Mover::Unit(place) => {
                    if self.units[place].is_mobile {
                        self.set_order(place, Order::of(OrderKind::Idle), false);
                    }
                    self.units[place].target = None;
                }
                Mover::Squad(place) => self.set_squad_order(place, Order::of(OrderKind::Idle), false),
            }
        }
    }
}
