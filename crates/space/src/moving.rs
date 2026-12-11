//! A ship's movement in its turn (`sim.js`'s `updateShip`): where its order takes it, by the path finder's way
//! round what stands in it; how it turns, speeds up and slows to stop there, or turns where it stands to bring its
//! weapons to bear (`attackFacing`), and leans into its turns (`bankIntoTurn`).

use core::f64::consts::{FRAC_PI_2, PI};

use xml::Database;

use crate::fighter_flight::wrap_angle;
use crate::numbers::{clamp, or_zero, truthy};
use crate::orders::{Order, OrderKind, lead_point};
use crate::squad::SQUAD_RADIUS;
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// How far off its target's bearing a ship standing to fire may face before it turns (`FACE_SLACK`).
const FACE_SLACK: f64 = 10.0 * PI / 180.0;
/// The hardpoints that fire weapons (`WEAPON_HARDPOINTS`).
const WEAPON_HARDPOINTS: [&str; 5] = [
    "HARD_POINT_WEAPON_LASER",
    "HARD_POINT_WEAPON_MISSILE",
    "HARD_POINT_WEAPON_TORPEDO",
    "HARD_POINT_WEAPON_ION_CANNON",
    "HARD_POINT_WEAPON_MASS_DRIVER",
];

/// Where a ship is to go, and whether that is its order's own point (`goal === ord`).
#[derive(Clone, Copy)]
struct Goal {
    at: [f64; 2],
    ordered: bool,
}

/// What a ship's order has it do this turn: go to a goal, stopping so near it, a moving goal going so far before the
/// way to it is found again; or turn to face a unit, by its place; or hold its speed until it sets off.
#[derive(Clone, Copy)]
struct Plan {
    goal: Option<Goal>,
    stop_at: f64,
    chase: f64,
    face_only: Option<usize>,
    hold: bool,
}

fn distance_squared(from: [f64; 2], to: [f64; 2]) -> f64 {
    (from[0] - to[0]) * (from[0] - to[0]) + (from[1] - to[1]) * (from[1] - to[1])
}

fn at(unit: &Unit) -> [f64; 2] {
    [unit.x, unit.y]
}

/// How much more slowly a ship turns where it stands than on the move, by its layer (`turnSlowdown`): a corvette's,
/// a frigate's or a capital ship's constant, else 1.
fn turn_slowdown(database: &Database, layer: u32) -> f64 {
    let constants = database.constants();
    match layer {
        1 => number_or(&constants, "TurnInPlaceSlowdownCorvette", 2.0),
        2 => number_or(&constants, "TurnInPlaceSlowdownFrigate", 3.0),
        4 | 8 => number_or(&constants, "TurnInPlaceSlowdownCapital", 4.0),
        _ => 1.0,
    }
}

/// A ship leans into a turn (`bankIntoTurn`): its type's bank angle at its full rate of turn, as much of it as the
/// share of that rate it turns at, rolling there at no more than its rate of roll. One that does not bank sits level.
pub(crate) fn bank_into_turn(unit: &mut Unit, turn: f64, turn_rate: f64, dt: f64) {
    let positive = |number: f64| number > 0.0;
    let bank = unit.bank_angle;
    if !positive(dt) {
        return;
    }
    if !positive(bank) || !positive(unit.roll_rate) {
        if !positive(bank) {
            unit.roll = 0.0;
        }
        return;
    }
    let share = if turn_rate > 0.0 { js::min(1.0, turn.abs() / (turn_rate * dt)) } else { 0.0 };
    let want = if turn >= 0.0 { bank } else { -bank } * share;
    let step = unit.roll_rate * dt;
    unit.roll = if unit.roll < want { js::min(want, unit.roll + step) } else { js::max(want, unit.roll - step) };
}

/// How much of a ship's firepower bears ahead, to port, to starboard and astern (`sideFirepower`): its type's AI
/// combat power shared among its weapon hardpoints by their projectiles' own, each standing one that does hitpoint
/// damage counted on each side its fire cone, 180° at most, reaches from the way it fires.
pub fn side_firepower(database: &Database, unit: &Unit) -> [f64; 4] {
    let mut sides = [0.0; 4];
    let Some(kind) = database.types.at(unit.kind) else { return sides };
    let power = number_or(&kind, "AI_Combat_Power", 0.0);
    let weapons = || {
        let firing = unit.hardpoints.iter().filter(|hardpoint| WEAPON_HARDPOINTS.contains(&hardpoint.kind.as_str()));
        firing.filter_map(|hardpoint| Some((hardpoint, database.types.at(hardpoint.projectile?)?)))
    };
    let sum = weapons().fold(0.0, |sum, (_, shot)| sum + number_or(&shot, "AI_Combat_Power", 0.0));
    for (hardpoint, shot) in weapons() {
        if !hardpoint.alive || !shot.bool("Projectile_Does_Hitpoint_Damage").unwrap_or(true) {
            continue;
        }
        let share = power * (number_or(&shot, "AI_Combat_Power", 0.0) / sum);
        let ahead = libm::cos(hardpoint.fire_yaw);
        let across = -libm::sin(hardpoint.fire_yaw);
        let edge = libm::cos(js::min(180.0, hardpoint.cone_width) / 2.0 * (PI / 180.0));
        for (side, reach) in [(0, ahead), (3, -ahead), (2, across), (1, -across)] {
            if reach >= edge {
                sides[side] += share;
            }
        }
    }
    sides
}

impl World {
    /// A ship's movement in its turn (`updateShip`): its hunt takes its turn ([`World::update_hunt`]), its order
    /// gives it a goal, and it steers for it, slowed or hastened as it pursues a retreat. Flown craft and the Space
    /// Battlefront director's height and turning come with their slices.
    pub fn update_ship(&mut self, database: &Database, place: usize, dt: f64) {
        self.update_hunt(database, place, dt);
        let order = self.units[place].order;
        let plan = self.plan(database, place, order);
        self.steer(database, place, order, plan, dt);
    }

    /// Where a ship's order takes it this turn. A move holds its speed until it sets off, then goes to its point, an
    /// attack move halting to face a target of the unit's within 0.8 of its reach. A guard ends where the unit it
    /// guards is dead, else keeps within 120 past the two's radii of its spot (60 for a radius of none), 30 of a
    /// point, facing its target there. An idle ship goes home where it has no target and has strayed 150 from where
    /// its order found it.
    fn plan(&mut self, database: &Database, place: usize, order: Order) -> Plan {
        let mut plan = Plan { goal: None, stop_at: 12.0, chase: 0.0, face_only: None, hold: false };
        let unit = &self.units[place];
        let constants = database.constants();
        let faces_auto =
            unit.hardpoints.is_empty() || constants.bool("Auto_Rotate_For_Space_Targeting").unwrap_or(false);
        let target = unit.target.and_then(|id| self.place_of(id));
        match order.kind {
            OrderKind::Move | OrderKind::AttackMove if order.start_at.is_some_and(|start| start > self.time) => {
                plan.hold = true;
            }
            OrderKind::Move | OrderKind::AttackMove => {
                plan.goal = order.point.map(|point| Goal { at: point, ordered: true });
                let near = |other: &Unit| {
                    distance_squared(at(unit), at(other)) < unit.engage_range * 0.8 * (unit.engage_range * 0.8)
                };
                if order.kind == OrderKind::AttackMove
                    && let Some(target) = target.filter(|&other| !self.units[other].dead && near(&self.units[other]))
                {
                    plan.goal = None;
                    plan.face_only = faces_auto.then_some(target);
                }
            }
            OrderKind::Attack => self.plan_attack(database, place, order, &mut plan),
            OrderKind::Guard => self.plan_guard(database, place, order, target.filter(|_| faces_auto), &mut plan),
            OrderKind::Idle => {
                if let Some(target) = target.filter(|_| unit.has_weapons && !unit.is_structure) {
                    self.plan_chase(database, place, order, target, faces_auto, &mut plan);
                }
            }
        }
        let unit = &mut self.units[place];
        if order.kind == OrderKind::Idle && unit.is_mobile && !unit.is_fighter {
            if unit.home_of != Some(order.id) {
                (unit.home_of, unit.home) = (Some(order.id), at(unit));
            }
            if unit.target.is_none() && plan.goal.is_none() && distance_squared(at(unit), unit.home) > 150.0 * 150.0 {
                (plan.goal, plan.stop_at) = (Some(Goal { at: unit.home, ordered: false }), 40.0);
            }
        }
        plan
    }

    /// An attack's turn. It ends where its target is gone or a friend. One in a formation goes to its place off where
    /// the target will be when the formation meets it, holding until it sets off. Otherwise it closes to its reach
    /// (as ordered, else 0.9 of its weapons' reach past the target's hit radius, no nearer than its least attack
    /// distance), chasing a target that moves half its weapons' reach. Once there it faces its target and has
    /// reached it, as long as it stays between its least attack distance and its weapons' reach past the hit radius.
    fn plan_attack(&mut self, database: &Database, place: usize, order: Order, plan: &mut Plan) {
        let ordered = self.ordered_target(place).map(|(target, _)| target);
        // An attack judges a friend by its target's first fighter, where the scan judges the squadron.
        let Some(target) = ordered.filter(|&target| !self.befriended(place, self.units[target].id)) else {
            self.set_order(place, Order::of(OrderKind::Idle), false);
            return;
        };
        let system = self.ordered_hardpoint_place(place, target);
        let (unit, other) = (&self.units[place], &self.units[target]);
        let Some(kind) = database.types.at(unit.kind) else { return };
        let least = number_or(&kind, "Targeting_Min_Attack_Distance", 0.0);
        let edge = or_zero(other.hit_radius);
        let want = if truthy(order.reach) {
            order.reach + if system.is_some() { 0.0 } else { edge }
        } else {
            js::max(least + edge, 0.9 * (unit.engage_range + edge))
        };
        let aimed = system.unwrap_or(at(other));
        let distance = distance_squared(at(unit), aimed);
        let in_reach = order.reached
            && distance <= (unit.engage_range + edge) * (unit.engage_range + edge)
            && distance > (least + edge) * (least + edge);
        let engage_range = unit.engage_range;
        if !in_reach {
            self.units[place].order.reached = false;
        }
        if in_reach && !truthy(order.reach) {
            plan.face_only = Some(target);
        } else if let Some(offset) = order.offset.filter(|_| !truthy(order.reach)) {
            let now = self.time;
            let seconds = order.meet_at.unwrap_or(now) - now;
            // As `leadPoint` asks for the course only where the meeting is still to come, the path finder's courses
            // are not worked out afresh for a ship that is late.
            let ahead = js::max(0.0, or_zero(seconds)) > 0.0;
            let course = if self.units[target].is_fighter || !ahead { None } else { self.course_of(target) };
            let [x, y] = lead_point(&self.units[target], course.as_ref(), now, seconds);
            let slot = [x + offset[0], y + offset[1]];
            self.paths.set_slot(u64::from(self.units[place].id), slot);
            if order.start_at.is_some_and(|start| start > now) {
                plan.hold = true;
            } else if distance_squared(at(&self.units[place]), slot) > 40.0 * 40.0 {
                (plan.goal, plan.stop_at) = (Some(Goal { at: slot, ordered: false }), 30.0);
            } else {
                plan.face_only = Some(target);
                self.units[place].order.reached = true;
            }
        } else if distance > want * want {
            let goal = Goal { at: aimed, ordered: false };
            (plan.goal, plan.stop_at, plan.chase) = (Some(goal), want, engage_range / 2.0);
        } else {
            plan.face_only = Some(target);
            self.units[place].order.reached = true;
        }
    }

    /// A guard's turn: it ends where the unit it guards is dead or gone; else the ship keeps near its spot
    /// ([`World::guard_spot`]), within 120 past the two's radii (60 for a radius of none), or 30 of a point, and
    /// there faces its target, where it turns to targets by itself.
    fn plan_guard(&mut self, database: &Database, place: usize, order: Order, faced: Option<usize>, plan: &mut Plan) {
        // A unit gone from the battle is dead: the reference keeps the unit itself, which says so.
        if order.target.is_some_and(|id| self.gone(id)) {
            self.set_order(place, Order::of(OrderKind::Idle), false);
            return;
        }
        let spot = self.guard_spot(database, place).unwrap_or([f64::NAN; 2]);
        let unit = &self.units[place];
        let radius = |id| self.unit(id).map_or(SQUAD_RADIUS, |other| or_zero(other.radius));
        let keep = order.target.map_or(30.0, |id| {
            let radius = radius(id);
            (if radius == 0.0 { 60.0 } else { radius }) + unit.radius + 120.0
        });
        if distance_squared(at(unit), spot) > keep * keep {
            (plan.goal, plan.stop_at) = (Some(Goal { at: spot, ordered: false }), keep);
        } else {
            plan.face_only = faced;
        }
    }

    /// An idle armed ship's chase of its target: from where its order found it (its home), it chases a target
    /// beyond 0.8 of its weapons' reach and within that reach past its type's idle chase range of home, the range
    /// stretched where the target is after it, to within 0.7 of its reach, where its type stops for targets on a
    /// move; else it faces its target, where it turns to targets by itself.
    fn plan_chase(
        &mut self,
        database: &Database,
        place: usize,
        order: Order,
        target: usize,
        faces: bool,
        plan: &mut Plan,
    ) {
        let unit = &mut self.units[place];
        if unit.home_of != Some(order.id) {
            (unit.home_of, unit.home) = (Some(order.id), at(unit));
        }
        let (unit, other) = (&self.units[place], &self.units[target]);
        let Some(kind) = database.types.at(unit.kind) else { return };
        let after_it = other.target == Some(unit.id);
        let stretch = if after_it { number_or(&kind, "Autonomous_Move_Extension_Vs_Attacker", 0.0) } else { 0.0 };
        let chase = number_or(&kind, "Idle_Chase_Range", 0.0) + stretch;
        let near = unit.engage_range * 0.8;
        let reach = unit.max_range + chase;
        if chase > 0.0
            && unit.attack_move_stops
            && distance_squared(at(unit), at(other)) > near * near
            && distance_squared(unit.home, at(other)) < reach * reach
        {
            let goal = Goal { at: at(other), ordered: false };
            (plan.goal, plan.stop_at, plan.chase) = (Some(goal), unit.engage_range * 0.7, unit.engage_range / 2.0);
        } else if faces {
            plan.face_only = Some(target);
        }
    }

    /// Where the hardpoint a unit's attack was ordered at stands (`targetHp`'s `worldPos`), while it lives and is of
    /// the target given.
    pub(crate) fn ordered_hardpoint_place(&self, place: usize, target: usize) -> Option<[f64; 2]> {
        let other = &self.units[target];
        let (_, which) = self.units[place].target_hp.filter(|&(id, _)| id == other.id)?;
        let hardpoint = other.hardpoints.get(which).filter(|hardpoint| hardpoint.alive)?;
        let [x, y, _] = crate::hardpoint_aim::hardpoint_place(other, hardpoint);
        Some([x, y])
    }

    /// The way a ship faces to fire on a target (`attackFacing`): at it, or at the hardpoint of it its attack was
    /// ordered at while that lives, turned where its type's own AI does so to bring its strongest broadside to bear
    /// (`facingOffset`).
    pub fn attack_facing(&mut self, database: &Database, place: usize, target: usize) -> f64 {
        let [x, y] =
            self.ordered_hardpoint_place(place, target).unwrap_or([self.units[target].x, self.units[target].y]);
        let unit = &self.units[place];
        let want = libm::atan2(y - unit.y, x - unit.x);
        if !unit.unit_ai {
            return want;
        }
        want + self.facing_offset(database, place, wrap_angle(want - unit.heading))
    }

    /// How far off its target a ship turns to fire (`facingOffset`), by the firepower it worked out the first time
    /// it was asked: none, where most bears ahead; a quarter turn to bring the stronger broadside to bear, to port
    /// where the two are as strong and that is the nearer turn.
    fn facing_offset(&mut self, database: &Database, place: usize, off: f64) -> f64 {
        let unit = &mut self.units[place];
        if unit.hardpoints.is_empty() {
            return 0.0;
        }
        let sides = match unit.sides {
            Some(sides) => sides,
            None => *unit.sides.insert(side_firepower(database, unit)),
        };
        let (mut best, mut turn) = (sides[0], 0.0);
        if sides[2] > best {
            (best, turn) = (sides[2], FRAC_PI_2);
        }
        if sides[1] > best || (sides[1] == best && turn != 0.0 && off.abs() > wrap_angle(FRAC_PI_2 - off).abs()) {
            turn = -FRAC_PI_2;
        }
        turn
    }

    /// A ship steers for its goal: by the path finder's next point on the way, or where it is to stop, at that leg's
    /// speed. Arrived, a move ends ([`World::arrived`]). Short of it, the ship turns at its rate toward it, at full
    /// speed where facing it, slower the further off, 0.3 of it a radian off; stopping to turn where it is near and
    /// 0.6 off, and braking so as to stop there. With no goal, it turns where it stands, at its rate slowed by its
    /// size, to face its target or its idle order's facing. It holds its speed until it sets off; speeds up at its
    /// acceleration and slows at half again; leans into its turn; and goes no further than the map's edges.
    fn steer(&mut self, database: &Database, place: usize, order: Order, plan: Plan, dt: f64) {
        let unit = &self.units[place];
        let engine = if unit.engine_alive() {
            1.0
        } else {
            number_or(&database.constants(), "Engines_Disabled_Speed_Modifier", 1.0)
        };
        let follow = unit.guard_follow.filter(|_| order.kind == OrderKind::Guard);
        let speed_of = |id| self.unit(id).map(|other| other.speed).or_else(|| self.squad(id).map(|squad| squad.speed));
        let cap = follow.and_then(speed_of).map_or(f64::INFINITY, |speed| js::max(2.0 * or_zero(speed), 20.0));
        let pace = order.pace.unwrap_or(1.0);
        let pursuit = self.pursuit(database, place);
        let max_speed = js::min(unit.max_speed * unit.bonus.speed * unit.mods.speed * engine * pace * pursuit, cap);
        let turn_rate = unit.turn_rate;
        self.units[place].cruise = max_speed;
        let (mut want_speed, mut turn, mut done, mut via, mut leg_speed) = (0.0, 0.0, false, false, f64::INFINITY);
        let mut goal = plan.goal.map(|goal| goal.at);
        if let Some(Goal { at: point, ordered }) = plan.goal {
            let moving = order.is_move();
            let face = if moving && ordered { order.face } else { None };
            let top = self.units[place].max_speed;
            let waypoint = self.next_waypoint(database, place, point, plan.stop_at < 60.0 && moving, face, plan.chase);
            let inside =
                |[x, y]: [f64; 2]| x >= self.min[0] && x <= self.max[0] && y >= self.min[1] && y <= self.max[1];
            if let Some(waypoint) = waypoint.filter(|waypoint| inside([waypoint.x, waypoint.y])) {
                (goal, via) = (Some([waypoint.x, waypoint.y]), waypoint.via);
                if let Some(speed) = waypoint.speed.filter(|&speed| speed < top * 0.99) {
                    leg_speed = max_speed * speed / js::max(1.0, top);
                }
            } else if waypoint.is_none()
                && let Some(face) = face
                && let Some(last) = self.last_route_point(place, face)
            {
                let unit = &self.units[place];
                let (ahead, across) = (libm::cos(face), libm::sin(face));
                if (last.x - unit.x) * ahead + (last.y - unit.y) * across <= plan.stop_at {
                    self.arrived(place);
                    goal = None;
                } else {
                    (goal, via) = (Some([unit.x + ahead * 1000.0, unit.y + across * 1000.0]), true);
                    leg_speed = max_speed * last.speed / js::max(1.0, top);
                }
            }
        }
        if let Some([x, y]) = goal {
            let unit = &self.units[place];
            let (dx, dy) = (x - unit.x, y - unit.y);
            let distance = js::hypot(&[dx, dy]);
            if !via && distance <= plan.stop_at {
                done = true;
                if order.is_move() {
                    self.arrived(place);
                }
            } else {
                let off = wrap_angle(libm::atan2(dy, dx) - unit.heading);
                turn = clamp(off, -turn_rate * dt, turn_rate * dt);
                let align = js::max(0.0, libm::cos(off));
                want_speed = js::min(leg_speed, max_speed * if off.abs() > 1.0 { 0.3 } else { align });
                if !via && off.abs() > 0.6 && distance < 2.5 * js::max(unit.speed, max_speed * 0.3) / turn_rate {
                    want_speed = 0.0;
                }
                let brake = unit.speed * unit.speed / (2.0 * unit.acceleration) + plan.stop_at;
                if !via && distance < brake {
                    let share = clamp((distance - plan.stop_at) / js::max(1.0, brake - plan.stop_at), 0.08, 1.0);
                    want_speed = js::min(want_speed, max_speed * share);
                }
            }
        } else if let Some(target) = plan.face_only.filter(|_| self.units[place].size_class != "STRUCTURE") {
            if self.units[place].tip.is_none() {
                let want = self.attack_facing(database, place, target);
                let unit = &mut self.units[place];
                if wrap_angle(want - unit.heading).abs() > FACE_SLACK {
                    unit.tip = Some(want);
                }
            }
        } else if order.kind == OrderKind::Idle
            && let Some(face) = order.face
            && self.units[place].tip.is_none()
            && wrap_angle(face - self.units[place].heading).abs() > 0.01
        {
            self.units[place].tip = Some(face);
        }
        let slowdown = turn_slowdown(database, self.units[place].layer);
        let (min, max) = (self.min, self.max);
        let unit = &mut self.units[place];
        if goal.is_some() {
            unit.tip = None;
        } else if let Some(tip) = unit.tip {
            let most = turn_rate / slowdown * dt;
            let off = wrap_angle(tip - unit.heading);
            turn = clamp(off, -most, most);
            if off.abs() <= most {
                unit.tip = None;
            }
        }
        if plan.hold {
            want_speed = js::min(unit.speed, max_speed);
        }
        unit.going = (goal.is_some() && !done) || (plan.hold && unit.speed > 1.0);
        unit.heading = wrap_angle(unit.heading + turn);
        let gain = unit.acceleration * dt;
        unit.speed += clamp(want_speed - unit.speed, -gain * 1.5, gain);
        bank_into_turn(unit, turn, turn_rate, dt);
        if unit.speed > 0.01 {
            unit.x += libm::cos(unit.heading) * unit.speed * dt;
            unit.y += libm::sin(unit.heading) * unit.speed * dt;
        }
        unit.x = clamp(unit.x, min[0], max[0]);
        unit.y = clamp(unit.y, min[1], max[1]);
    }
}
