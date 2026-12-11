//! Where a squadron goes as its turn reckons it (`sim.js`): its orders' ends (`arrived` for a squadron), its hunt
//! (`updateHunt`) and guard (`guardSpot`), its chase of a target out of reach (`closing`), its straight route to a
//! point (`squadRoute`), and the cell of the idle grid it keeps about (`idleCell`).

use std::collections::HashSet;

use xml::Database;

use crate::dogfight::odd;
use crate::formation::Mover;
use crate::numbers::{clamp, or_zero, truthy};
use crate::orders::{Hunt, Order, OrderKind};
use crate::squad_plan::{About, Chase, RouteKey, SquadRoute};
use crate::unit_type::number_or;
use crate::world::World;

/// The size of an idle cell (`IDLE_CELL`), and how many cells a squadron looks at for a free one before it keeps
/// where it is.
const IDLE_CELL: f64 = 120.0;
const IDLE_LOOKS: u32 = 64;
/// How near its point a route starts out done (`squadRoute`).
const ROUTE_THERE: f64 = 40.0;

impl World {
    /// Gives a squadron back an order it had (`setOrder` with the same order): the order keeps its number, as the
    /// reference's object stays itself.
    pub(crate) fn resume_squad_order(&mut self, place: usize, order: Order) {
        let squad = &mut self.squads[place];
        squad.order = order;
        squad.target = if order.kind == OrderKind::Attack { order.target } else { None };
        squad.alone = false;
    }

    /// A squadron's move is over (`arrived`): it takes the next order queued; else guards the ship it guards once
    /// there ([`World::guard_after`]); else idles, facing the way its order did, standing as one that has arrived.
    pub(crate) fn squad_arrived(&mut self, place: usize) {
        let squad = &mut self.squads[place];
        if !squad.queue.is_empty() {
            let next = squad.queue.remove(0);
            self.set_squad_order(place, next, true);
        } else if let Some(ship) = self.guard_after(place) {
            self.set_squad_order(place, Order { target: Some(ship), ..Order::of(OrderKind::Guard) }, false);
            self.squads[place].alone = false;
        } else {
            let idle = Order { face: self.squads[place].order.face, ..Order::of(OrderKind::Idle) };
            self.set_squad_order(place, idle, false);
            self.squads[place].alone = true;
        }
    }

    /// A squadron's hunt (`updateHunt`), as a unit's ([`World::hunt_next`]), while its first fighter's hunt is on.
    pub(crate) fn update_squad_hunt(&mut self, database: &Database, place: usize, dt: f64) {
        let squad = &self.squads[place];
        let order = squad.order;
        let Some(first) = squad.fighters.first().and_then(|&id| self.place_of(id)) else { return };
        if (!matches!(order.kind, OrderKind::Idle | OrderKind::Guard) && !order.hunt) || !self.hunting(database, first)
        {
            return;
        }
        let squad = &mut self.squads[place];
        squad.plan.hunt_timer -= dt;
        if squad.plan.hunt_timer > 0.0 {
            return;
        }
        squad.plan.hunt_timer = 1.0;
        let (mut order, at, player) = (squad.order, [squad.x, squad.y], squad.player);
        match self.hunt_next(&mut order, at, player, Mover::Squad(place)) {
            Hunt::Keep => self.squads[place].order = order,
            Hunt::Attack(attack, _) => self.set_squad_order(place, attack, false),
            Hunt::Search(search) => self.set_squad_order(place, search, false),
        }
    }

    /// Where a squadron guarding stands (`guardSpot`), reckoned from its first fighter, `lead`.
    pub(crate) fn squad_guard_spot(&mut self, database: &Database, place: usize, lead: usize) -> Option<[f64; 2]> {
        let squad = &self.squads[place];
        let spot = self.guard_reckoning(database, lead, squad.order, squad.plan.guard);
        let plan = &mut self.squads[place].plan;
        plan.guard_follow = spot.follow;
        plan.guard = spot.kept;
        spot.spot
    }

    /// Whether a squadron chasing a target out of reach goes on along its route to it (`closing`): never where its
    /// first fighter's type keeps moving in battle. A new target is chased where it stands; once a second the
    /// chase looks again, going for where the target is now where that is over half the fighter's reach (its type's
    /// longest attack distance, else its weapons') from the point it goes for.
    pub(crate) fn closing(&mut self, database: &Database, place: usize, lead: usize, target: u32) -> bool {
        let unit = &self.units[lead];
        let Some(kind) = database.types.at(unit.kind) else { return false };
        if kind.bool("Keep_Moving_In_Battle").unwrap_or(false) {
            return false;
        }
        let Some((stand, _)) = self.stand_of(target) else { return false };
        let longest = or_zero(number_or(&kind, "Targeting_Max_Attack_Distance", 0.0));
        let range = if longest != 0.0 { longest } else { or_zero(unit.max_range) };
        let time = self.time;
        let plan = &mut self.squads[place].plan;
        match &mut plan.chase {
            Some(chase) if chase.of == target => {
                if time >= chase.look_at {
                    chase.look_at = time + 1.0;
                    let (dx, dy) = (chase.at[0] - stand[0], chase.at[1] - stand[1]);
                    if dx * dx + dy * dy > (range / 2.0) * (range / 2.0) {
                        chase.at = stand;
                    }
                }
            }
            _ => {
                plan.chases += 1;
                plan.set_chase(Some(Chase { of: target, at: stand, look_at: time + 1.0, number: plan.chases }));
            }
        }
        let chase = plan.chase.expect("a chase was just set");
        self.squad_route(place, lead, chase.at, RouteKey::Chase(chase.number))
    }

    /// Whether a squadron still goes along its straight route to a point (`squadRoute`). A new point, or one set
    /// for another order or chase, starts a route from where its first fighter is, the way to the point (else the
    /// way the fighter heads), done where the fighter is within 40 of it; the route is done once the fighter has
    /// passed the point along it.
    pub fn squad_route(&mut self, place: usize, lead: usize, goal: [f64; 2], key: RouteKey) -> bool {
        let unit = &self.units[lead];
        let plan = &mut self.squads[place].plan;
        let fresh =
            plan.route.is_none_or(|route| route.key != key || route.goal[0] != goal[0] || route.goal[1] != goal[1]);
        if fresh {
            let (dx, dy) = (goal[0] - unit.x, goal[1] - unit.y);
            let distance = js::hypot(&[dx, dy]);
            let way = if truthy(distance) {
                [dx / distance, dy / distance]
            } else {
                [libm::cos(unit.heading), libm::sin(unit.heading)]
            };
            let done = distance < ROUTE_THERE;
            plan.route = Some(SquadRoute { key, goal, from: [unit.x, unit.y], way, done });
        }
        let route = plan.route.as_mut().expect("a route was just set");
        if !route.done && route.way[0] * (unit.x - goal[0]) + route.way[1] * (unit.y - goal[1]) >= -0.001 {
            route.done = true;
        }
        !route.done
    }

    /// The cell of the idle grid a squadron keeps about from a point (`idleCell`): the map's play area in rows of
    /// square cells, each odd row set half a cell over. The point's cell where no other idle squadron keeps about
    /// it; else, ring by ring out from it, the free cell whose middle is nearest the point; the point itself, not a
    /// cell, once 64 cells have been looked at, or where there are none to look at, where the reference looks on
    /// for ever.
    pub fn idle_cell(&self, place: usize, point: [f64; 2]) -> About {
        let [origin_x, origin_y] = self.min;
        let columns = js::max(1.0, ((self.max[0] - origin_x) / IDLE_CELL).floor());
        let rows = js::max(1.0, ((self.max[1] - origin_y) / IDLE_CELL).floor());
        let half = |row: f64| if odd(row) { IDLE_CELL / 2.0 } else { 0.0 };
        let centre = |column: f64, row: f64| {
            [origin_x + column * IDLE_CELL + IDLE_CELL / 2.0 + half(row), origin_y + row * IDLE_CELL + IDLE_CELL / 2.0]
        };
        let key = |number: f64| if number.is_nan() { f64::NAN.to_bits() } else { (number + 0.0).to_bits() };
        let mut taken = HashSet::new();
        for (at, other) in self.squads.iter().enumerate() {
            let Some(about) = other.plan.about.filter(|about| about.cell) else { continue };
            if at == place || other.dead || other.plan.mode != Some(crate::SquadronMode::Idle) {
                continue;
            }
            let row = js::round((about.at[1] - origin_y - IDLE_CELL / 2.0) / IDLE_CELL);
            let column = js::round((about.at[0] - origin_x - IDLE_CELL / 2.0 - half(row)) / IDLE_CELL);
            taken.insert(key(row * columns + column));
        }
        let first_row = ((point[1] - origin_y) / IDLE_CELL).floor();
        let row = clamp(first_row, 0.0, rows - 1.0);
        let shifted = js::max(point[0] - half(first_row), origin_x);
        let column = clamp(((shifted - origin_x) / IDLE_CELL).floor(), 0.0, columns - 1.0);
        if !taken.contains(&key(row * columns + column)) {
            return About { at: centre(column, row), cell: true };
        }
        let mut looked = 0;
        let mut ring = 1.0;
        loop {
            let (top, bottom) = (js::max(0.0, row - ring), js::min(rows - 1.0, row + ring));
            let (left, right) = (js::max(0.0, column - ring), js::min(columns - 1.0, column + ring));
            let (mut best, mut best_distance) = (None, f64::INFINITY);
            let looked_before = looked;
            let mut at_row = top;
            while at_row <= bottom {
                let mut at_column = left;
                while at_column <= right {
                    let inside = at_column != left && at_row != top && at_row != bottom;
                    if inside && !(at_column == column && at_row == row) {
                        at_column = right;
                    }
                    if !taken.contains(&key(at_row * columns + at_column)) {
                        let at = centre(at_column, at_row);
                        let distance =
                            (at[0] - point[0]) * (at[0] - point[0]) + (at[1] - point[1]) * (at[1] - point[1]);
                        if distance < best_distance {
                            (best, best_distance) = (Some(at), distance);
                        }
                    }
                    looked += 1;
                    if looked >= IDLE_LOOKS {
                        return About { at: point, cell: false };
                    }
                    at_column += 1.0;
                }
                at_row += 1.0;
            }
            if let Some(at) = best {
                return About { at, cell: true };
            }
            if looked == looked_before {
                return About { at: point, cell: false };
            }
            ring += 1.0;
        }
    }
}
