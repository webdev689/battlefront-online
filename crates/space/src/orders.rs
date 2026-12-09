//! A unit's orders (`sim.js`'s `order` and `queue`): how one is given (`setOrder`) and ends (`arrived`), where a
//! guard stands (`guardSpot`), where a formation meets its target (`orders.js`'s `leadPoint`), and the hunt
//! (`updateHunt`), which orders a unit at the nearest enemy it sees, or else to search a point of the map.

use xml::Database;

use crate::numbers::{clamp, or_zero, rand, truthy};
use crate::status::definitions;
use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// How far within the map's edges a move is held (`MAP_EDGE`).
const MAP_EDGE: f64 = 100.0;
/// How near its point a hunt's search move counts as there, and how much nearer a unit must have come in how many
/// seconds for it to go on (`HUNT_ARRIVED`, `HUNT_PROGRESS_MIN`, `HUNT_PROGRESS_SECONDS`).
const HUNT_ARRIVED: f64 = 400.0;
const HUNT_PROGRESS_MIN: f64 = 100.0;
const HUNT_PROGRESS_SECONDS: f64 = 5.0;

/// What an order has a unit do (`kind`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OrderKind {
    #[default]
    Idle,
    Move,
    AttackMove,
    Attack,
    Guard,
}

/// What a unit is ordered to do (`order`). The reference tells its orders apart as objects; the world numbers each
/// it gives (`id`), a unit's first order 0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Order {
    pub id: u64,
    pub kind: OrderKind,
    /// The point a move goes to, or a guard holds (`x`, `y`).
    pub point: Option<[f64; 2]>,
    /// The unit an attack or guard is on, by number.
    pub target: Option<u32>,
    /// The way to face once there, or while idle (`face`).
    pub face: Option<f64>,
    /// When a move or a formation's attack sets off (`startAt`).
    pub start_at: Option<f64>,
    /// The share of its speed the unit goes at (`pace`).
    pub pace: Option<f64>,
    /// How near an attack closes in, 0 where it closes to its weapons' reach (`reach`).
    pub reach: f64,
    /// Where a formation's ship stands off its target, and when the formation meets it (`offset`, `meetAt`).
    pub offset: Option<[f64; 2]>,
    pub meet_at: Option<f64>,
    /// Whether an attack has come within reach (`reached`).
    pub reached: bool,
    /// Whether the hunt gave it (`hunt`), and where the unit was and when, as a hunt's search move last looked at
    /// how near it had come (`checkX`, `checkY`, `checkAt`).
    pub hunt: bool,
    pub check: Option<[f64; 3]>,
    /// The fields it may pass through, as bits, and how many ships it moves (`through`, `group`).
    pub through: u32,
    pub group: f64,
}

impl Order {
    /// An order of a kind, the rest unset.
    #[must_use]
    pub fn of(kind: OrderKind) -> Self {
        Self { kind, ..Self::default() }
    }

    /// Whether it is a move, plain or attacking on the way.
    #[must_use]
    pub fn is_move(&self) -> bool {
        matches!(self.kind, OrderKind::Move | OrderKind::AttackMove)
    }
}

/// The point a target is expected at some seconds on from `now` (`leadPoint`): where it is; else where its course
/// has it then, where it has one; else where it gets to going straight on, where it is mobile and going over 1, at its
/// top speed (else its speed) times its order's pace.
pub(crate) fn lead_point(target: &Unit, course: Option<&paths::Track>, now: f64, seconds: f64) -> [f64; 2] {
    let seconds = js::max(0.0, or_zero(seconds));
    if seconds <= 0.0 {
        return [target.x, target.y];
    }
    if let Some(track) = course {
        return point_along(&track.points, now + seconds);
    }
    let going = (target.is_mobile || target.is_fighter) && target.speed > 1.0;
    let top = if truthy(target.max_speed) { target.max_speed } else { target.speed };
    let pace = target.order.pace.filter(|&pace| truthy(pace)).unwrap_or(1.0);
    let speed = if going { top * pace } else { 0.0 };
    if speed > 0.0 {
        [target.x + libm::cos(target.heading) * speed * seconds, target.y + libm::sin(target.heading) * speed * seconds]
    } else {
        [target.x, target.y]
    }
}

/// Where a course is at a time (`along`): its first point before it starts, its last after it ends.
fn point_along(points: &[paths::TrackPoint], time: f64) -> [f64; 2] {
    if time <= points[0].time {
        return [points[0].x, points[0].y];
    }
    for pair in points.windows(2) {
        let [before, after] = [pair[0], pair[1]];
        if time <= after.time {
            let share = (time - before.time) / js::max(1e-6, after.time - before.time);
            return [before.x + (after.x - before.x) * share, before.y + (after.y - before.y) * share];
        }
    }
    let last = points[points.len() - 1];
    [last.x, last.y]
}

impl World {
    /// Gives a unit an order (`setOrder`): a move's point held 100 within the map's edges, the orders queued after
    /// it dropped unless kept. The world numbers it. Flown craft, units held by a script and the Space Battlefront
    /// director's say over orders come with their slices; so does the hardpoint an attack aims at.
    pub fn set_order(&mut self, place: usize, order: Order, keep_queue: bool) {
        let order = self.numbered(order);
        let unit = &mut self.units[place];
        unit.order = order;
        if !keep_queue {
            unit.queue.clear();
        }
    }

    /// An order as given (`onMap`), a move's point held 100 within the map's edges, numbered by the world.
    pub(crate) fn numbered(&mut self, order: Order) -> Order {
        let mut order = order;
        if order.is_move()
            && let Some([x, y]) = order.point.filter(|[x, y]| x.is_finite() && y.is_finite())
        {
            let held_x = clamp(x, self.min[0] + MAP_EDGE, self.max[0] - MAP_EDGE);
            let held_y = clamp(y, self.min[1] + MAP_EDGE, self.max[1] - MAP_EDGE);
            order.point = Some([held_x, held_y]);
        }
        self.next_order += 1;
        order.id = self.next_order;
        order
    }

    /// A unit's move is over (`arrived`): it takes the next order queued, else idles, facing the way its order did.
    /// Squadrons, which guard once a move ends, come with their slice.
    pub(crate) fn arrived(&mut self, place: usize) {
        let unit = &mut self.units[place];
        if unit.queue.is_empty() {
            let idle = Order { face: unit.order.face, ..Order::of(OrderKind::Idle) };
            self.set_order(place, idle, false);
        } else {
            let next = unit.queue.remove(0);
            self.set_order(place, next, true);
        }
    }

    /// Where a unit guarding stands (`guardSpot`): the order's point where it guards nothing; the point a moving unit
    /// or squadron it guards goes to (a squadron standing where its first fighter does), where that one is within
    /// half the guard's reach (its type's longest attack distance, else its weapons' reach, else 800), 750 at most,
    /// and it follows that one; else where the one it guards stood when it last came out of that reach of where it
    /// stands now.
    pub(crate) fn guard_spot(&mut self, database: &Database, place: usize) -> Option<[f64; 2]> {
        self.units[place].guard_follow = None;
        let order = self.units[place].order;
        let Some(id) = order.target else { return order.point };
        let ([x, y], theirs) = self.stand_of(id)?;
        let unit = &self.units[place];
        let kind = database.types.at(unit.kind)?;
        let longest = or_zero(number_or(&kind, "Targeting_Max_Attack_Distance", 0.0));
        let reach = if longest != 0.0 { longest } else { or_zero(unit.max_range) };
        let reach = js::min(
            if reach != 0.0 { reach } else { 800.0 } / 2.0,
            number_or(&database.constants(), "Space_Guard_Range", 750.0),
        );
        let at = [x, y];
        let distance = |[x, y]: [f64; 2]| (x - at[0]) * (x - at[0]) + (y - at[1]) * (y - at[1]);
        let unit = &mut self.units[place];
        if theirs.is_move()
            && let Some(point) = theirs.point
            && distance([unit.x, unit.y]) <= reach * reach
        {
            unit.guard_follow = Some(id);
            return Some(point);
        }
        if unit.guard_of != Some(id) || unit.guard_at.is_none_or(|spot| distance(spot) > reach * reach) {
            unit.guard_at = Some(at);
            unit.guard_of = Some(id);
        }
        unit.guard_at
    }

    /// A unit's hunt (`updateHunt`): while its hunt is on and it idles, guards or hunts, once a second it orders
    /// itself to attack the nearest enemy it sees (a fighter's squadron), keeping a hunt's attack on one still alive;
    /// else, where its hunt is not already searching and getting nearer its point, to search a point drawn within the
    /// map's middle 85%.
    pub(crate) fn update_hunt(&mut self, database: &Database, place: usize, dt: f64) {
        let unit = &self.units[place];
        let order = unit.order;
        if (!matches!(order.kind, OrderKind::Idle | OrderKind::Guard) && !order.hunt) || !self.hunting(database, place)
        {
            return;
        }
        let unit = &mut self.units[place];
        unit.hunt_timer -= dt;
        if unit.hunt_timer > 0.0 {
            return;
        }
        unit.hunt_timer = 1.0;
        let target_lives = order.target.is_some_and(|id| !self.gone(id));
        if order.hunt && order.kind == OrderKind::Attack && target_lives {
            return;
        }
        if let Some(prey) = self.nearest_hunt_target(place) {
            let prey = &self.units[prey];
            let target = Some(prey.wing.map_or(prey.id, |wing| wing.squad));
            let prey = Some(prey.id);
            self.set_order(place, Order { target, hunt: true, ..Order::of(OrderKind::Attack) }, false);
            self.units[place].target = prey;
        } else if !order.hunt || order.kind != OrderKind::AttackMove || self.hunt_search_over(place) {
            let x = rand(&mut self.random, self.min[0], self.max[0]) * 0.85;
            let y = rand(&mut self.random, self.min[1], self.max[1]) * 0.85;
            let unit = &self.units[place];
            let check = Some([unit.x, unit.y, self.time]);
            let search = Order { point: Some([x, y]), hunt: true, check, ..Order::of(OrderKind::AttackMove) };
            self.set_order(place, search, false);
        }
    }

    /// Whether a unit's hunt is on (`isActive('HUNT')`).
    fn hunting(&self, database: &Database, place: usize) -> bool {
        let unit = &self.units[place];
        if !unit.abilities.iter().any(|state| state.active) {
            return false;
        }
        let definitions = definitions(database, unit);
        let hunt = definitions.iter().position(|definition| definition.kind == "HUNT");
        hunt.and_then(|index| unit.abilities.get(index)).is_some_and(|state| state.active)
    }

    /// The enemy a hunt goes for (`nearestHuntTarget`): of a player of another team, a target, seen by the
    /// hunter's team, nearest on the plane, a structure counted twice as far; the first where two are as near.
    fn nearest_hunt_target(&self, place: usize) -> Option<usize> {
        let hunter = &self.units[place];
        let (team, bit) = self.team_and_bit(hunter.player);
        let mut best = None;
        let mut best_distance = f64::INFINITY;
        for (at, other) in self.units.iter().enumerate() {
            let other_team = self.team_and_bit(other.player).0;
            if other.dead
                || other.player < 0
                || other_team == team
                || !other.targetable_unit
                || other.seen_by & bit == 0
            {
                continue;
            }
            let (dx, dy) = (hunter.x - other.x, hunter.y - other.y);
            let distance = (dx * dx + dy * dy) * if other.is_structure { 4.0 } else { 1.0 };
            if distance < best_distance {
                (best, best_distance) = (Some(at), distance);
            }
        }
        best
    }

    /// Whether a hunt's search move is over (`huntSearchOver`): the unit within 400 of its point, or, 5 seconds on
    /// from when it last looked, not 100 nearer it than then; where it is, it looks again from here and now.
    fn hunt_search_over(&mut self, place: usize) -> bool {
        let time = self.time;
        let unit = &mut self.units[place];
        let order = &mut unit.order;
        let [x, y] = order.point.unwrap_or([f64::NAN; 2]);
        let [check_x, check_y, check_at] = order.check.unwrap_or([f64::NAN; 3]);
        if (unit.x - x) * (unit.x - x) + (unit.y - y) * (unit.y - y) < HUNT_ARRIVED * HUNT_ARRIVED {
            return true;
        }
        if time - check_at < HUNT_PROGRESS_SECONDS {
            return false;
        }
        let before = (check_x - x) * (check_x - x) + (check_y - y) * (check_y - y);
        let now = (unit.x - x) * (unit.x - x) + (unit.y - y) * (unit.y - y);
        if libm::sqrt(before) - libm::sqrt(now) < HUNT_PROGRESS_MIN {
            return true;
        }
        order.check = Some([unit.x, unit.y, time]);
        false
    }
}
