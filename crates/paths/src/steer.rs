//! Where a ship steers next along its route, from the reference's `next`, `stopAhead`, `ahead`, `holdOld` and
//! `stillGood` in `pathfind.js`: the route found again where the goal moves, the structures change or it goes stale,
//! kept where it is still clear, and followed point by point.

use crate::find::Found;
use crate::geometry::wrap;
use crate::pathfinder::{Battle, Pathfinder, Route, Solids};
use crate::scene::{Ship, or};
use crate::sweep::{Leg, MOVING, STILL, Scope};
use libm::{cos, sin};

/// How far a moving goal may go before the route to it is found again (`MOVING_GOAL_REPLAN`).
const MOVING_GOAL_REPLAN: f64 = 150.0;
/// The seconds before a route that found no way is looked at again (`RETRY`).
const RETRY: f64 = 2.0;
/// The searches a step may make (`STEP_SEARCHES`).
const STEP_SEARCHES: f64 = 6.0;

/// The order a ship is under: which it is, as the world tells its orders apart, and how many ships it moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub id: u64,
    pub group: f64,
}

/// The ship asking where to steer (`u`): as the search sees it, and the order it is under, where it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steered {
    pub ship: Ship,
    pub order: Option<Order>,
}

/// Where a ship steers next: a point on the way (`via`), or where it is to stop; and the speed to pass it at, none
/// where the ship's own serves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Waypoint {
    pub x: f64,
    pub y: f64,
    pub via: bool,
    pub speed: Option<f64>,
}

/// Whether two facings differ, as JavaScript's `!==` tells them apart: one not a number differs from every facing.
fn faces_differ(first: Option<f64>, second: Option<f64>) -> bool {
    match (first, second) {
        (Some(first), Some(second)) => first != second,
        (first, second) => first.is_some() != second.is_some(),
    }
}

/// Whether a number counts as true in JavaScript: neither 0 nor not a number.
fn truthy(number: f64) -> bool {
    number != 0.0 && !number.is_nan()
}

fn failed(route: &Route) -> bool {
    route.points.as_ref().is_some_and(Vec::is_empty)
}

impl Pathfinder {
    /// Where a ship steers next on its way to a goal, and how fast, arriving on a facing if given one (`next`). Told to
    /// stop there (`park`), it stops at the free place nearest the goal, looked for again each second or so. None
    /// where it may fly straight at its goal, or has arrived.
    pub fn next<S: Solids + ?Sized>(
        &mut self,
        battle: &Battle<S>,
        steered: &Steered,
        goal: [f64; 2],
        park: bool,
        face: Option<f64>,
        chase: f64,
    ) -> Option<Waypoint> {
        self.see(battle);
        let (ship, time) = (&steered.ship, battle.time);
        if park {
            let parking = self.steering.entry(ship.id).or_default().parking;
            let check = or(parking.check, 0.0);
            let moved = parking.goal.is_none_or(|[x, y]| x != goal[0] || y != goal[1]);
            if time >= check || time < check - 2.0 || moved {
                let slot = self.core.slot(ship, goal);
                let parking = &mut self.steering.entry(ship.id).or_default().parking;
                parking.check = time + 1.0 + (ship.id % 7) as f64 * 0.05;
                parking.goal = Some(goal);
                parking.slot = slot;
            }
            if let Some(end) = self.slot_of(ship.id) {
                let found = self.steer(battle, steered, end, face, chase);
                return Some(found.unwrap_or(Waypoint { x: end[0], y: end[1], via: false, speed: None }));
            }
        }
        self.steer(battle, steered, goal, face, chase)
    }

    /// `next` without parking: the route looked at where it is due, then followed.
    fn steer<S: Solids + ?Sized>(
        &mut self,
        battle: &Battle<S>,
        steered: &Steered,
        goal: [f64; 2],
        face: Option<f64>,
        chase: f64,
    ) -> Option<Waypoint> {
        let (ship, time) = (&steered.ship, battle.time);
        let replan = js::max(MOVING_GOAL_REPLAN, chase);
        let moved = self.route(ship.id).is_some_and(|route| {
            let [x, y] = [route.goal[0] - goal[0], route.goal[1] - goal[1]];
            x * x + y * y > replan * replan || faces_differ(route.face, face)
        });
        let due = self
            .route(ship.id)
            .is_none_or(|route| route.version != self.version || (moved && time >= route.again) || time >= route.check);
        if due && !self.look_again(battle, steered, goal, face, moved) {
            return None;
        }
        self.follow(ship, time)
    }

    /// The route kept where it is still clear, else found again within the step's searches; false where there is no
    /// route and none could be searched this step.
    fn look_again<S: Solids + ?Sized>(
        &mut self,
        battle: &Battle<S>,
        steered: &Steered,
        goal: [f64; 2],
        face: Option<f64>,
        moved: bool,
    ) -> bool {
        let (ship, time) = (&steered.ship, battle.time);
        let keep = self.route(ship.id).is_some_and(|route| {
            route.version == self.version && !moved && !failed(route) && self.still_good(ship, route, goal)
        });
        if self.step_at != time {
            self.step_at = time;
            self.spent = 0.0;
            self.step_states = 0.0;
        }
        if !keep && (self.spent >= STEP_SEARCHES || self.step_states >= self.core.budget) {
            let Some(route) = self.route_mut(ship.id) else { return false };
            route.check = time + 0.05;
            return true;
        }
        let mut held = false;
        if !keep {
            // The search's first try asks for the moving ships' courses.
            self.tracking(battle);
            let searched = self.core.find(ship, goal, face);
            self.spent += 1.0;
            self.step_states += searched.states;
            let (points, partial) = match searched.found {
                Found::Straight => (None, false),
                Found::Route(points) => (Some(points), false),
                Found::Nothing => (Some(Vec::new()), false),
                Found::Detour { route, partial } => (Some(route), partial),
            };
            held = points.as_ref().is_some_and(Vec::is_empty) && self.hold_old(steered, time);
            if !held {
                let order = steered.order.map(|order| order.id);
                let version = self.version;
                let route = Route { goal, face, points, partial, next: 0, version, order, check: 0.0, again: 0.0 };
                self.steering.entry(ship.id).or_default().route = Some(route);
            }
        }
        if !held && let Some(route) = self.route_mut(ship.id) {
            let failed = failed(route);
            route.check = time + if failed { RETRY } else { 1.0 + (ship.id % 7) as f64 * 0.05 };
            route.again = time + if failed { RETRY } else { 0.5 };
        }
        true
    }

    /// The route followed: past each point the ship has reached or turned to, to the next it steers for. None where
    /// the way is straight or the route is done; where a detour stopped short, its end, and once there, a stop.
    fn follow(&mut self, ship: &Ship, time: f64) -> Option<Waypoint> {
        let near = js::max(60.0, js::min(ship.radius * 0.7, 250.0));
        let route = self.route_mut(ship.id)?;
        let points = route.points.as_ref()?;
        if points.is_empty() {
            return Some(self.stop_ahead(ship));
        }
        let last = points.len() - 1;
        let (heading_x, heading_y) = (cos(ship.heading), sin(ship.heading));
        while route.next < last {
            let point = points[route.next];
            let (x, y) = (ship.x - point.x, ship.y - point.y);
            let distance_squared = x * x + y * y;
            let close = or(point.close, near);
            let passed = if point.turn || point.arc {
                wrap(ship.heading - point.heading).abs() < 0.09
            } else {
                distance_squared < close * close
                    || (truthy(point.close)
                        && distance_squared < near * near
                        && (point.x - ship.x) * heading_x + (point.y - ship.y) * heading_y < 0.0)
            };
            if !passed {
                break;
            }
            route.next += 1;
        }
        let point = points[route.next.min(last)];
        if route.next >= last {
            if !route.partial {
                return None;
            }
            let (x, y) = (ship.x - point.x, ship.y - point.y);
            if x * x + y * y > near * near {
                return Some(Waypoint { x: point.x, y: point.y, via: true, speed: None });
            }
            route.points = Some(Vec::new());
            route.partial = false;
            route.check = time + RETRY;
            route.again = route.check;
            return Some(self.stop_ahead(ship));
        }
        if point.turn || point.arc {
            let speed = if point.turn { 0.0 } else { point.speed };
            return Some(Waypoint { speed: Some(speed), ..self.ahead(ship, point.heading) });
        }
        Some(Waypoint { x: point.x, y: point.y, via: true, speed: Some(point.speed) })
    }

    pub(crate) fn route_mut(&mut self, id: u64) -> Option<&mut Route> {
        self.steering.get_mut(&id).and_then(|steering| steering.route.as_mut())
    }

    /// A stop where the ship is, facing as it heads (`stopAhead`).
    fn stop_ahead(&self, ship: &Ship) -> Waypoint {
        Waypoint { speed: Some(0.0), ..self.ahead(ship, ship.heading) }
    }

    /// A point straight ahead along a heading that only gives the way to steer: 1,000 out, but short of the map's
    /// edge, and within the map (`ahead`).
    fn ahead(&self, ship: &Ship, heading: f64) -> Waypoint {
        let [min, max] = [self.core.scene.min, self.core.scene.max];
        let (cosine, sine) = (cos(heading), sin(heading));
        let mut length = 1000.0;
        if cosine > 1e-9 {
            length = js::min(length, (max[0] - ship.x) / cosine);
        } else if cosine < -1e-9 {
            length = js::min(length, (min[0] - ship.x) / cosine);
        }
        if sine > 1e-9 {
            length = js::min(length, (max[1] - ship.y) / sine);
        } else if sine < -1e-9 {
            length = js::min(length, (min[1] - ship.y) / sine);
        }
        length = js::max(1.0, length * 0.999);
        let x = js::min(max[0], js::max(min[0], ship.x + cosine * length));
        let y = js::min(max[1], js::max(min[1], ship.y + sine * length));
        Waypoint { x, y, via: true, speed: None }
    }

    /// Keeps a ship's route where a new search found no way, if it has points to follow and the ship is still under
    /// the order it was found for, or one that moves a group: taken as found among the structures now, and looked at
    /// again after the retry (`holdOld`).
    fn hold_old(&mut self, steered: &Steered, time: f64) -> bool {
        let version = self.version;
        let Some(route) = self.route_mut(steered.ship.id) else { return false };
        let Some(order) = steered.order else { return false };
        if !route.points.as_ref().is_some_and(|points| !points.is_empty())
            || !(route.order == Some(order.id) || order.group > 1.0)
        {
            return false;
        }
        route.version = version;
        route.check = time + RETRY;
        route.again = route.check;
        true
    }

    /// Whether a route is still clear of still ships from where the ship is, but one the ship already stands in at
    /// the first point; a straight way, where it is clear of the fields too, or the ship already stands in something
    /// (`stillGood`).
    fn still_good(&self, ship: &Ship, route: &Route, goal: [f64; 2]) -> bool {
        let speed = js::max(1.0, or(ship.max_speed, 40.0));
        let avoided = self.core.fields_avoided_on(ship, goal);
        let scope = Scope::Plain(Some(&avoided));
        let at = [ship.x, ship.y];
        let here = self.core.sweep(ship, &Leg { from: at, to: at, start: 0.0, end: 0.0 }, true, scope) & !MOVING;
        let Some(points) = &route.points else {
            let end = js::hypot(&[goal[0] - ship.x, goal[1] - ship.y]) / speed;
            let leg = Leg { from: at, to: goal, start: 0.0, end };
            return here != 0 || self.core.sweep(ship, &leg, true, scope) & !MOVING == 0;
        };
        let (mut from, mut start) = (at, 0.0);
        for (index, point) in points.iter().enumerate().skip(route.next) {
            let duration = js::hypot(&[point.x - from[0], point.y - from[1]]) / js::max(1.0, or(point.speed, speed));
            let leg = Leg { from, to: [point.x, point.y], start, end: start + duration };
            let blocked = self.core.sweep(ship, &leg, true, scope) & STILL != 0;
            if blocked && !(index == route.next && here & STILL != 0) {
                return false;
            }
            from = [point.x, point.y];
            start += duration;
        }
        true
    }
}
