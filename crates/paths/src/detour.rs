//! The way round where the search finds none, from the reference's `detour` and what it calls in `pathcore.js`:
//! a coarse way over a grid of the map round still ships and harmful fields, pulled straight where it can be, then
//! flown leg by leg, each leg searched where it is not clear.

use crate::find::Found;
use crate::geometry::{length, search_budget};
use crate::path_core::{PathCore, sees};
use crate::route::RoutePoint;
use crate::scene::{Ship, or};
use core::f64::consts::SQRT_2;
use libm::atan2;

/// Cells across the longer side of the map (`DETOUR_CELLS`).
const CELLS: f64 = 128.0;
/// The smallest cell (`DETOUR_MIN_CELL`).
const MIN_CELL: f64 = 100.0;
/// A cell within an obstacle's padding, and one within its reach (`DETOUR_PADDED`, `DETOUR_HARD`).
const PADDED: u8 = 1;
const HARD: u8 = 2;
/// How much dearer a padded cell is to cross (`DETOUR_PADDED_COST`).
const PADDED_COST: f64 = 4.0;

/// Something a detour keeps clear of: where it is, the reach no way may come within, and that reach with the grid's
/// padding.
#[derive(Clone, Copy, Debug)]
struct Obstacle {
    x: f64,
    y: f64,
    hard: f64,
    padded: f64,
}

/// The map in square cells, each free, padded or hard.
struct Grid {
    cell: f64,
    columns: usize,
    rows: usize,
    min: [f64; 2],
    blocked: Vec<u8>,
}

/// A coarse way from the start: its points, and whether it reaches the goal or only the cell nearest it.
struct Way {
    points: Vec<[f64; 2]>,
    reached: bool,
}

/// A detour flown: its route, and whether it falls short of the goal.
pub(crate) struct Detour {
    pub(crate) route: Vec<RoutePoint>,
    pub(crate) partial: bool,
}

/// Whether a point is within a reach of a centre.
fn holds([x, y]: [f64; 2], [centre_x, centre_y]: [f64; 2], reach: f64) -> bool {
    (x - centre_x) * (x - centre_x) + (y - centre_y) * (y - centre_y) < reach * reach
}

/// Whether the straight way between two points keeps out of every obstacle's reach, or, padded, its padding but
/// where either end is already inside it (`detourClear`).
fn clear(obstacles: &[Obstacle], [ax, ay]: [f64; 2], [bx, by]: [f64; 2], padded: bool) -> bool {
    let (vx, vy) = (bx - ax, by - ay);
    let length_squared = vx * vx + vy * vy;
    !obstacles.iter().any(|obstacle| {
        let centre = [obstacle.x, obstacle.y];
        let mut reach = if padded { obstacle.padded } else { obstacle.hard };
        if padded && (holds([ax, ay], centre, reach) || holds([bx, by], centre, reach)) {
            reach = obstacle.hard;
        }
        let (px, py) = (obstacle.x - ax, obstacle.y - ay);
        let along = if length_squared > 1e-9 { (px * vx + py * vy) / length_squared } else { 0.0 };
        let along = along.clamp(0.0, 1.0);
        let (cx, cy) = (px - vx * along, py - vy * along);
        cx * cx + cy * cy < reach * reach
    })
}

/// The way's points, each leg reaching as far along as stays clear of the padding (`pulledWay`).
fn pulled(points: &[[f64; 2]], obstacles: &[Obstacle]) -> Vec<[f64; 2]> {
    let mut pulled = vec![points[0]];
    let mut anchor = 0;
    while anchor < points.len() - 1 {
        let mut reach = anchor + 1;
        while reach + 1 < points.len() && clear(obstacles, points[anchor], points[reach + 1], true) {
            reach += 1;
        }
        pulled.push(points[reach]);
        anchor = reach;
    }
    pulled
}

impl Grid {
    /// The map in cells of at least 100, at most 128 across its longer side, each within an obstacle's reach hard
    /// and within its padding padded; the padding is the cell, or 0.7 of the ship's radius between 60 and 250,
    /// whichever is more (`detourGrid`). None where the map's width or height is not finite.
    fn over(core: &PathCore, ship: &Ship, obstacles: &mut [Obstacle]) -> Option<Grid> {
        let [min, max] = [core.scene.min, core.scene.max];
        let width = js::max(1.0, max[0] - min[0]);
        let height = js::max(1.0, max[1] - min[1]);
        let cell = js::max(MIN_CELL, js::max(width, height) / CELLS);
        let columns = js::max(1.0, (width / cell).ceil());
        let rows = js::max(1.0, (height / cell).ceil());
        if !(columns.is_finite() && rows.is_finite()) {
            return None;
        }
        let pad = js::max(cell, js::min(js::max(60.0, or(ship.radius, 0.0) * 0.7), 250.0));
        let (columns, rows) = (columns as usize, rows as usize);
        let mut blocked = vec![0; columns * rows];
        for obstacle in obstacles.iter_mut() {
            obstacle.padded = obstacle.hard + pad;
            let outer = obstacle.padded;
            let first = |at: f64, low: f64| js::max(0.0, ((at - outer - low) / cell).floor());
            let last =
                |at: f64, low: f64, count: usize| js::min(count as f64 - 1.0, ((at + outer - low) / cell).floor());
            let (column_from, column_to) = (first(obstacle.x, min[0]), last(obstacle.x, min[0], columns));
            let (row_from, row_to) = (first(obstacle.y, min[1]), last(obstacle.y, min[1], rows));
            // Bounds not a number run no loop in the reference, as no comparison with them holds.
            if column_from.is_nan() || column_to.is_nan() || row_from.is_nan() || row_to.is_nan() {
                continue;
            }
            let mut row = row_from;
            while row <= row_to {
                let mut column = column_from;
                while column <= column_to {
                    let dx = min[0] + (column + 0.5) * cell - obstacle.x;
                    let dy = min[1] + (row + 0.5) * cell - obstacle.y;
                    let distance_squared = dx * dx + dy * dy;
                    let index = row as usize * columns + column as usize;
                    if distance_squared < obstacle.hard * obstacle.hard {
                        blocked[index] = HARD;
                    } else if distance_squared < outer * outer && blocked[index] < PADDED {
                        blocked[index] = PADDED;
                    }
                    column += 1.0;
                }
                row += 1.0;
            }
        }
        Some(Grid { cell, columns, rows, min, blocked })
    }

    /// The cell a point is in, held to the grid; none for a point not a number.
    fn cell_of(&self, [x, y]: [f64; 2]) -> Option<usize> {
        let held = |at: f64, low: f64, count: usize| {
            js::min(count as f64 - 1.0, js::max(0.0, ((at - low) / self.cell).floor()))
        };
        let (column, row) = (held(x, self.min[0], self.columns), held(y, self.min[1], self.rows));
        (!column.is_nan() && !row.is_nan()).then_some(row as usize * self.columns + column as usize)
    }

    fn centre(&self, index: usize) -> [f64; 2] {
        let (column, row) = ((index % self.columns) as f64, (index / self.columns) as f64);
        [self.min[0] + (column + 0.5) * self.cell, self.min[1] + (row + 0.5) * self.cell]
    }

    /// The cheapest way over the grid from the start's cell to the goal's, by its eight neighbours, round hard cells
    /// but the start's and the goal's, never cutting a hard corner, a padded cell four times as dear; or, where none
    /// reaches the goal, to the cell found nearest it. The start's place first, the goal's last where reached, the
    /// cells' centres between; none where it ends where it starts (`coarseWay`).
    fn way(&self, start_place: [f64; 2], goal_place: [f64; 2]) -> Option<Way> {
        let (start, goal) = (self.cell_of(start_place)?, self.cell_of(goal_place)?);
        let count = self.columns * self.rows;
        let columns = self.columns;
        let (goal_column, goal_row) = (goal % columns, goal / columns);
        let passable = |index: usize| self.blocked[index] != HARD || index == start || index == goal;
        let octile = |index: usize| {
            let dx = (index % columns).abs_diff(goal_column) as f64;
            let dy = (index / columns).abs_diff(goal_row) as f64;
            js::max(dx, dy) + (SQRT_2 - 1.0) * js::min(dx, dy)
        };
        let mut cost_to = vec![f64::INFINITY; count];
        let mut estimate = vec![0.0; count];
        let mut parent = vec![usize::MAX; count];
        let mut closed = vec![false; count];
        let mut open = Heap { cells: Vec::new(), most: count * 8 + 1 };
        cost_to[start] = 0.0;
        estimate[start] = octile(start);
        open.push(start, &estimate);
        let (mut closest, mut closest_estimate) = (start, octile(start));
        while let Some(index) = open.pop(&estimate) {
            if closed[index] {
                continue;
            }
            closed[index] = true;
            let remaining = octile(index);
            if remaining < closest_estimate {
                (closest, closest_estimate) = (index, remaining);
            }
            if index == goal {
                break;
            }
            let (column, row) = (index % columns, index / columns);
            for dy in [-1, 0, 1] {
                for dx in [-1, 0, 1] {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (Some(next_column), Some(next_row)) =
                        (column.checked_add_signed(dx), row.checked_add_signed(dy))
                    else {
                        continue;
                    };
                    if next_column >= columns || next_row >= self.rows {
                        continue;
                    }
                    let next = next_row * columns + next_column;
                    if closed[next] || !passable(next) {
                        continue;
                    }
                    let diagonal = dx != 0 && dy != 0;
                    if diagonal && (!passable(row * columns + next_column) || !passable(next_row * columns + column)) {
                        continue;
                    }
                    let dearer = if self.blocked[next] == PADDED { PADDED_COST } else { 1.0 };
                    let cost = cost_to[index] + if diagonal { SQRT_2 } else { 1.0 } * dearer;
                    if cost >= cost_to[next] || open.full() {
                        continue;
                    }
                    cost_to[next] = cost;
                    parent[next] = index;
                    estimate[next] = cost + octile(next);
                    open.push(next, &estimate);
                }
            }
        }
        let reached = closed[goal];
        let end = if reached { goal } else { closest };
        if end == start {
            return None;
        }
        let mut points = Vec::new();
        let mut index = end;
        while index != start {
            points.push(self.centre(index));
            index = parent[index];
        }
        points.reverse();
        if reached && let Some(last) = points.last_mut() {
            *last = goal_place;
        }
        points.insert(0, start_place);
        Some(Way { points, reached })
    }
}

/// The open cells, ordered by estimate as the reference's binary heap orders them, ties and all.
struct Heap {
    cells: Vec<usize>,
    most: usize,
}

impl Heap {
    fn full(&self) -> bool {
        self.cells.len() >= self.most
    }

    fn push(&mut self, index: usize, estimate: &[f64]) {
        let value = estimate[index];
        let mut at = self.cells.len();
        self.cells.push(index);
        while at > 0 {
            let up = (at - 1) / 2;
            if estimate[self.cells[up]] <= value {
                break;
            }
            self.cells[at] = self.cells[up];
            at = up;
        }
        self.cells[at] = index;
    }

    fn pop(&mut self, estimate: &[f64]) -> Option<usize> {
        let top = *self.cells.first()?;
        let last = self.cells.pop()?;
        if !self.cells.is_empty() {
            let value = estimate[last];
            let mut at = 0;
            loop {
                let mut child = at * 2 + 1;
                if child >= self.cells.len() {
                    break;
                }
                if child + 1 < self.cells.len() && estimate[self.cells[child + 1]] < estimate[self.cells[child]] {
                    child += 1;
                }
                if estimate[self.cells[child]] >= value {
                    break;
                }
                self.cells[at] = self.cells[child];
                at = child;
            }
            self.cells[at] = last;
        }
        Some(top)
    }
}

impl PathCore {
    /// What a detour keeps clear of: the still ships the ship sees, by their reach and its own against still ships,
    /// but those the ship or goal is within; then the fields that harm it, but every kind, asteroid or ion, of one
    /// the ship or goal touches (`detourObstacles`).
    fn detour_obstacles(&self, ship: &Ship, goal: [f64; 2]) -> Vec<Obstacle> {
        let reach = ship.extent.radius;
        let still_reach = self.still_extent(&ship.extent).radius;
        let here = [ship.x, ship.y];
        let mut obstacles = Vec::new();
        for still in &self.scene.still {
            if !sees(ship, still) {
                continue;
            }
            let hard = or(still.extent.radius, 0.0) + still_reach;
            let centre = [still.x, still.y];
            if holds(here, centre, hard) || holds(goal, centre, hard) {
                continue;
            }
            obstacles.push(Obstacle { x: still.x, y: still.y, hard, padded: 0.0 });
        }
        let hazards = self.hazards_for(ship);
        let kind =
            |index: usize| u8::from(self.scene.fields[index].asteroid) | u8::from(self.scene.fields[index].ion) << 1;
        let touches = |index: usize| {
            let field = &self.scene.fields[index];
            holds(here, [field.x, field.y], field.radius + reach)
                || holds(goal, [field.x, field.y], field.radius + reach)
        };
        let dropped = hazards.iter().filter(|&&index| touches(index)).fold(0, |kinds, &index| kinds | kind(index));
        for &index in &hazards {
            if kind(index) & dropped == 0 {
                let field = &self.scene.fields[index];
                obstacles.push(Obstacle { x: field.x, y: field.y, hard: field.radius + reach, padded: 0.0 });
            }
        }
        obstacles
    }

    /// The way round to a goal, or to the free place nearest it, where the search found none: a coarse way over the
    /// map pulled straight, then flown, with the facing only where it reaches the goal (`detour`). None where no
    /// way leads off the start's cell; the states it spent either way.
    pub(crate) fn detour(&self, ship: &Ship, goal: [f64; 2], face: Option<f64>) -> (Option<Detour>, f64) {
        let goal = self.slot(ship, goal).unwrap_or(goal);
        let mut obstacles = self.detour_obstacles(ship, goal);
        let Some(grid) = Grid::over(self, ship, &mut obstacles) else { return (None, 0.0) };
        let Some(way) = grid.way([ship.x, ship.y], goal) else { return (None, 0.0) };
        let waypoints = pulled(&way.points, &obstacles);
        let face = if way.reached { face } else { None };
        self.fly_detour(ship, &waypoints, &obstacles, face, !way.reached)
    }

    /// The detour's legs flown one after another from where the last ended, within the states of a whole search
    /// and the budget: the first, any onto a facing and any not clear, searched; the rest, and any the search
    /// cannot fly but that is clear, straight at top speed. It stops short at a leg neither (`flyDetour`).
    fn fly_detour(
        &self,
        ship: &Ship,
        waypoints: &[[f64; 2]],
        obstacles: &[Obstacle],
        face: Option<f64>,
        partial: bool,
    ) -> (Option<Detour>, f64) {
        let constants = &self.constants;
        let budget =
            js::min(search_budget(constants.max_expansions, constants.tries, constants.expansion_growth), self.budget);
        let speed = js::max(1.0, or(ship.max_speed, 40.0));
        let now = self.scene.time;
        let mut route: Vec<RoutePoint> = Vec::new();
        let (mut states, mut elapsed, mut complete) = (0.0, 0.0, true);
        let mut flying = *ship;
        for (number, &to) in waypoints.iter().enumerate().skip(1) {
            let leg_face = if number == waypoints.len() - 1 { face } else { None };
            let here = [flying.x, flying.y];
            let mut leg = None;
            if number == 1 || leg_face.is_some() || !clear(obstacles, here, to, false) {
                if states >= budget {
                    complete = false;
                    break;
                }
                let searched = self.find_once_within(&flying, to, 0.0, leg_face, budget - states);
                states += or(searched.states, 0.0);
                match searched.found {
                    Found::Route(points) => leg = Some(points),
                    Found::Nothing if !clear(obstacles, here, to, false) => {
                        complete = false;
                        break;
                    }
                    _ => {}
                }
            }
            if let Some(points) = leg
                && let Some(&last) = points.last()
            {
                route.extend(points.into_iter().map(|point| RoutePoint { time: point.time + elapsed, ..point }));
                elapsed = last.time + elapsed - now;
                flying = Ship { x: last.x, y: last.y, heading: last.heading, speed: last.speed, ..flying };
            } else {
                let heading = atan2(to[1] - flying.y, to[0] - flying.x);
                elapsed += length(to[0] - flying.x, to[1] - flying.y) / speed;
                let time = now + elapsed;
                let close = f64::NAN;
                route.push(RoutePoint { x: to[0], y: to[1], speed, time, heading, turn: false, close, arc: false });
                flying = Ship { x: to[0], y: to[1], heading, speed, ..flying };
            }
        }
        let detour = (!route.is_empty()).then_some(Detour { route, partial: partial || !complete });
        (detour, states)
    }
}
