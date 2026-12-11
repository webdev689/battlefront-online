//! The land path search (`landpath.js`'s `LandPaths`): a search over the grid's rectangles from one cell to another,
//! crossing between neighbours, held to as many states as the grid has cells twice over and never timed; routes laid
//! out from it, kept roomy, and made smooth.

use std::collections::HashMap;

use crate::land_grid::{CELL, LandGrid, LandPoint, cell_of};
use crate::land_lines::Asking;
use crate::land_smooth::length;

/// The most rectangle pairs a search may look at (`HASH_MOST`).
const MOST_PAIRS: usize = 20_000;

/// Where a rectangle's way crosses into a neighbour: the cell on the neighbour's side of their shared edge nearest a
/// cell (`cross`).
fn cross(grid: &LandGrid, from: [f64; 2], rect: usize, into: usize) -> [f64; 2] {
    let side = |values: &[i64]| values[rect] as f64;
    let other = |values: &[i64]| values[into] as f64;
    let (ax, ay, aw, ah) = (side(&grid.rect_x), side(&grid.rect_y), side(&grid.rect_width), side(&grid.rect_height));
    let (bx, by, bw, bh) =
        (other(&grid.rect_x), other(&grid.rect_y), other(&grid.rect_width), other(&grid.rect_height));
    let keep = |value: f64, low: f64, end: f64| {
        if value < low {
            low
        } else if value > end - 1.0 {
            end - 1.0
        } else {
            value
        }
    };
    if ax == bx + bw || ax + aw == bx {
        let low = js::max(ay, by);
        [if bx <= ax { bx + bw - 1.0 } else { bx }, keep(from[1], low, js::min(ay + ah, by + bh))]
    } else {
        let low = js::max(ax, bx);
        [keep(from[0], low, js::min(ax + aw, bx + bw)), if by <= ay { by + bh - 1.0 } else { by }]
    }
}

/// A cell as the search's typed arrays hold it: a whole number.
fn whole(cell: [f64; 2]) -> [i64; 2] {
    [cell[0] as i64, cell[1] as i64]
}

/// A cell as the search's typed arrays give it back.
fn place(cell: [i64; 2]) -> [f64; 2] {
    [cell[0] as f64, cell[1] as f64]
}

/// The search's states: each node a cell, its rectangle and the node before; each entry a node with its cost so far
/// and its cost with the distance left, as 32-bit floats; and a heap of entries, least first.
struct Search {
    cells: Vec<[i64; 2]>,
    rects: Vec<usize>,
    before: Vec<i64>,
    nodes: Vec<usize>,
    spent: Vec<f32>,
    guessed: Vec<f32>,
    heap: Vec<usize>,
}

impl Search {
    fn push(&mut self, most: usize, entry: usize) {
        if self.heap.len() > most {
            return;
        }
        self.heap.push(entry);
        let mut place = self.heap.len() - 1;
        while place > 1 {
            let parent = self.heap[place >> 1];
            if self.guessed[parent] <= self.guessed[entry] {
                break;
            }
            self.heap[place] = parent;
            place >>= 1;
        }
        self.heap[place] = entry;
    }

    fn pop(&mut self) -> usize {
        let top = self.heap[1];
        let last = self.heap.len() - 1;
        self.heap[1] = self.heap[last];
        self.heap.pop();
        let size = self.heap.len() - 1;
        let mut place = 1;
        loop {
            let mut least = place;
            let key = |at: usize| self.guessed[self.heap[at]];
            if 2 * place <= size && key(2 * place) < key(place) {
                least = 2 * place;
            }
            if 2 * place < size && key(2 * place + 1) < key(least) {
                least = 2 * place + 1;
            }
            if least == place {
                break;
            }
            self.heap.swap(place, least);
            place = least;
        }
        top
    }
}

impl Asking<'_> {
    /// What crossing from a cell to the next costs: the distance, made dearer where the way through the rectangle
    /// leaves less room than asked, for room above 20 (`stepCost`).
    fn step_cost(&self, from: [i64; 2], to: [i64; 2], rect: usize, into: usize) -> f64 {
        let (dx, dy) = ((to[0] - from[0]) as f64, (to[1] - from[1]) as f64);
        let mut cost = (dx * dx + dy * dy).sqrt();
        let clearance = self.clearance;
        if clearance > 20.0 {
            let corner = whole(cross(self.grid, place(to), into, rect));
            let place = |cell: [i64; 2]| LandPoint::new(cell[0] as f64 * CELL, cell[1] as f64 * CELL);
            let (start, turn, end) = (place(from), place(corner), place(to));
            let (first, second) = (self.across(start, turn), self.across(turn, end));
            let least = if second > first { first } else { second };
            if clearance > least {
                cost = cost * (clearance / least + 1.0 + 0.1) + 15.0;
            }
        }
        cost
    }

    /// The search from one place to another (`search`): none where no way is found; with `goal_only`, an empty way as
    /// soon as the goal's rectangle is reached; else the way, made smooth where asked.
    #[allow(clippy::too_many_lines, reason = "the reference's search, kept whole to be read beside it")]
    pub fn search(&self, start: LandPoint, goal: LandPoint, smooth: bool, goal_only: bool) -> Option<Vec<LandPoint>> {
        let grid = self.grid;
        let (start_x, start_y, goal_x, goal_y) = (cell_of(start.x), cell_of(start.y), cell_of(goal.x), cell_of(goal.y));
        let (start_rect, goal_rect) = (grid.rect_of_cell(start_x, start_y), grid.rect_of_cell(goal_x, goal_y));
        if start_rect == goal_rect {
            if goal_only {
                return Some(Vec::new());
            }
            let mut points = Vec::new();
            if start.x != start_x * CELL || start.y != start_y * CELL {
                points.push(start);
            }
            points.push(LandPoint::new(start_x * CELL, start_y * CELL));
            points.push(LandPoint::new(goal_x * CELL, goal_y * CELL));
            if goal.x != goal_x * CELL || goal.y != goal_y * CELL {
                points.push(goal);
            }
            if !smooth {
                return Some(points);
            }
            let mut pulled = self.pull(&points);
            let whole = length(&pulled);
            self.cut(&mut pulled, 0.0, whole);
            return Some(pulled);
        }
        let (Ok(start_rect), Ok(goal_rect)) = (usize::try_from(start_rect), usize::try_from(goal_rect)) else {
            return None;
        };
        let mask = self.mask;
        let open = |rect: usize| grid.rect_bits[rect] & mask == grid.rect_bits[rect];
        if !open(start_rect) {
            return None;
        }
        let most = (2 * grid.size * grid.size) as usize;
        let count = grid.count();
        let first = [start_x as i64, start_y as i64];
        let mut search = Search {
            cells: vec![first],
            rects: vec![start_rect],
            before: vec![-1],
            nodes: vec![0],
            spent: vec![0.0],
            guessed: vec![0.0],
            heap: vec![0],
        };
        search.push(most, 0);
        let mut seen: HashMap<usize, (f64, bool)> = HashMap::new();
        seen.insert(start_rect * count + start_rect, (0.0, false));
        while search.heap.len() > 1 {
            let entry = search.pop();
            let node = search.nodes[entry];
            let current = search.rects[node];
            if current == goal_rect {
                return if goal_only {
                    Some(Vec::new())
                } else {
                    Some(self.way(&search, node, start, goal, [start_x, start_y, goal_x, goal_y], smooth))
                };
            }
            let previous = usize::try_from(search.before[node]).map_or(start_rect, |before| search.rects[before]);
            if let Some(mine) = seen.get_mut(&(previous * count + current)) {
                mine.1 = true;
            }
            let at = search.cells[node];
            for &neighbour in &grid.neighbours[grid.neighbour_start[current]..grid.neighbour_start[current + 1]] {
                let Ok(neighbour) = usize::try_from(neighbour) else { continue };
                if neighbour == start_rect {
                    continue;
                }
                let key = current * count + neighbour;
                let had = seen.get(&key).copied();
                if had.is_some_and(|(_, closed)| closed) || !open(neighbour) {
                    continue;
                }
                let crossing = whole(cross(grid, place(at), current, neighbour));
                let step = self.step_cost(at, crossing, current, neighbour);
                let cost = match self.danger {
                    Some(danger) => {
                        let dearer = js::max(
                            danger.cost(at[0] as f64, at[1] as f64),
                            danger.cost(crossing[0] as f64, crossing[1] as f64),
                        );
                        step * dearer
                    }
                    None => step,
                };
                let spent = f64::from((cost + f64::from(search.spent[entry])) as f32);
                if had.is_some_and(|(before, _)| spent.partial_cmp(&before) != Some(std::cmp::Ordering::Less)) {
                    continue;
                }
                if let Some(pair) = seen.get_mut(&key) {
                    pair.0 = spent;
                }
                if search.cells.len() >= most {
                    return None;
                }
                let made = search.cells.len();
                search.cells.push(crossing);
                search.rects.push(neighbour);
                search.before.push(node as i64);
                let (left_x, left_y) = (crossing[0] as f64 - goal_x, crossing[1] as f64 - goal_y);
                let entry = search.nodes.len();
                search.nodes.push(made);
                search.spent.push(spent as f32);
                search.guessed.push(((left_y * left_y + left_x * left_x).sqrt() + spent) as f32);
                search.push(most, entry);
                if had.is_none() {
                    if seen.len() + 1 >= MOST_PAIRS {
                        return None;
                    }
                    seen.insert(key, (spent, false));
                }
            }
        }
        None
    }

    /// The way through the rectangles the search found (`way`): the cells it crosses at, from the start's cell to
    /// the goal's, with the start and goal themselves where they are off their cells' centres.
    fn way(
        &self,
        search: &Search,
        node: usize,
        start: LandPoint,
        goal: LandPoint,
        ends: [f64; 4],
        smooth: bool,
    ) -> Vec<LandPoint> {
        let mut rects = Vec::new();
        let mut at = node as i64;
        while let Ok(place) = usize::try_from(at) {
            rects.push(search.rects[place]);
            at = search.before[place];
        }
        rects.reverse();
        let [start_x, start_y, goal_x, goal_y] = ends;
        // Plain arrays in the reference: a -0 of the start's cell is kept where a crossing keeps its coordinate.
        let mut cells = vec![[start_x, start_y]];
        for pair in rects.windows(2) {
            let last = cells[cells.len() - 1];
            let into = cross(self.grid, last, pair[0], pair[1]);
            let out = cross(self.grid, into, pair[1], pair[0]);
            if out[0] != last[0] || out[1] != last[1] {
                cells.push(out);
            }
            cells.push(into);
        }
        let end = cells[cells.len() - 1];
        if end[0] != goal_x || end[1] != goal_y {
            cells.push([goal_x, goal_y]);
        }
        let mut points: Vec<LandPoint> =
            cells.iter().map(|cell| LandPoint::new(cell[0] * CELL, cell[1] * CELL)).collect();
        if start.x != points[0].x || start.y != points[0].y {
            points.insert(0, start);
        }
        let last = points[points.len() - 1];
        if goal.x != last.x || goal.y != last.y {
            points.push(goal);
        }
        if smooth { self.finish(points) } else { points }
    }

    /// A way that leaves the room asked (`request`): the way found without it, each stretch too narrow searched
    /// again with it; made smooth where asked.
    pub fn request(&self, start: LandPoint, goal: LandPoint, smooth: bool) -> Option<Vec<LandPoint>> {
        if self.clearance.is_nan() || self.clearance <= 0.0 {
            let plain = Asking { clearance: 0.0, ..*self };
            return plain.search(start, goal, smooth, false);
        }
        let points = Asking { clearance: 0.0, ..*self }.search(start, goal, false, false)?;
        let mut out = Vec::new();
        let count = points.len();
        let (mut narrow, mut from) = (false, 0);
        let mut next = 1;
        while next < count {
            let before = next - 1;
            let (first, second) = (points[before], points[next]);
            next += 1;
            let last = next == count && narrow;
            if self.clearance - 0.1 <= self.across(first, second) || last {
                if narrow {
                    narrow = false;
                    out.extend(self.search(points[from], if last { second } else { first }, false, false)?);
                } else {
                    out.push(first);
                }
            } else if !narrow {
                narrow = true;
                from = before;
            }
        }
        let end = points[count - 1];
        if out.last().is_some_and(|last| last.x != end.x || last.y != end.y) {
            out.push(end);
        }
        Some(if smooth { self.finish(out) } else { out })
    }
}
