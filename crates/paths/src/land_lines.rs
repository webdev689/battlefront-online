//! Lines across the land grid (`landpath.js`'s `line`, `seg`, `cells`, `wide`, `roomy`, `across` and `side`): whether a
//! unit of a mask may walk straight from one place to another, how far it gets, and how much room it has beside.

use js::{hypot, max, min};

use crate::land_grid::{CELL, HALF, LandGrid, LandPoint, cell_of};

/// The danger a route keeps away from: its level at a place, the level it starts to count from, and its weight.
#[derive(Clone, Copy)]
pub struct Danger<'danger> {
    pub at: &'danger dyn Fn(f64, f64) -> f64,
    pub threshold: f64,
    pub weight: f64,
}

impl std::fmt::Debug for Danger<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Danger").field("threshold", &self.threshold).field("weight", &self.weight).finish()
    }
}

impl Danger<'_> {
    /// What a cell costs to cross, 1 where the danger is below its threshold (`cost`).
    pub(crate) fn cost(&self, cell_x: f64, cell_y: f64) -> f64 {
        let level = (self.at)(cell_x * CELL, cell_y * CELL);
        if level < self.threshold { 1.0 } else { max(1.0, level * self.weight + 1.0) }
    }
}

/// The direction from the origin to a place, of length 1 where it has a length (`unit`).
pub(crate) fn unit(x: f64, y: f64) -> [f64; 2] {
    let length = hypot(&[x, y]);
    if length > 0.0 { [x / length, y / length] } else { [x, y] }
}

/// What a search or a line is asked with: the grid, the kinds of ground the unit may enter, the room it needs beside
/// its way, and the danger it keeps away from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asking<'asked> {
    pub grid: &'asked LandGrid,
    pub mask: i32,
    pub clearance: f64,
    pub danger: Option<Danger<'asked>>,
}

impl Asking<'_> {
    /// Whether the way straight from one place to another is open, and how far along it is (`line`); with a danger,
    /// no cell on it may cost more than half again the dearer of its ends.
    pub fn line(&self, from: LandPoint, to: LandPoint) -> (bool, f64) {
        let distance = hypot(&[from.x - to.x, from.y - to.y]);
        if !distance.is_finite() {
            return (false, 0.0);
        }
        if let Some(danger) = self.danger {
            let ends = max(danger.cost(cell_of(from.x), cell_of(from.y)), danger.cost(cell_of(to.x), cell_of(to.y)));
            return self.cells(from, to, ends * 1.5);
        }
        self.segment(from, self.grid.rect_of(from.x, from.y), to, self.grid.rect_of(to.x, to.y), distance)
    }

    /// A line within one rectangle open to the mask is open; else it is halved until the halves are short enough to
    /// walk cell by cell (`seg`).
    fn segment(&self, from: LandPoint, from_rect: i32, to: LandPoint, to_rect: i32, distance: f64) -> (bool, f64) {
        if distance == 0.0 {
            return (true, 0.0);
        }
        let Some(open) = self.grid.open_to(self.mask, cell_of(from.x), cell_of(from.y)) else { return (false, 0.0) };
        if !open || from_rect != to_rect {
            if distance < 40.0 {
                return self.cells(from, to, 0.0);
            }
            let half = distance * 0.5;
            let middle = LandPoint::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
            let middle_rect = self.grid.rect_of(middle.x, middle.y);
            let (first, reached) = self.segment(from, from_rect, middle, middle_rect, half);
            if !first {
                return (false, reached);
            }
            let (second, reached) = self.segment(middle, middle_rect, to, to_rect, half);
            return (second, reached + half);
        }
        (true, distance)
    }

    /// The line walked cell by cell, each cell it passes through open to the mask and, with a danger, costing no more
    /// than the limit; where one is not, how far the line got (`cells`).
    fn cells(&self, from: LandPoint, to: LandPoint, limit: f64) -> (bool, f64) {
        if from.x == to.x && from.y == to.y {
            return (true, 0.0);
        }
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let sign = |delta: f64| {
            if delta < 0.0 {
                -1.0
            } else if delta > 0.0 {
                1.0
            } else {
                0.0
            }
        };
        let (step_x, step_y) = (sign(dx), sign(dy));
        let (end_x, end_y) = ((HALF + to.x) / CELL, (HALF + to.y) / CELL);
        let (start_x, start_y) = ((HALF + from.x) / CELL, (HALF + from.y) / CELL);
        let (span_x, span_y) = (end_x - start_x, end_y - start_y);
        let (mut next_x, mut next_y) = (start_x.trunc(), start_y.trunc());
        if step_x < 0.0 {
            if start_x - next_x == 0.0 {
                next_x -= 1.0;
            }
        } else if step_x > 0.0 {
            next_x += 1.0;
        }
        if step_y < 0.0 {
            if start_y - next_y == 0.0 {
                next_y -= 1.0;
            }
        } else if step_y > 0.0 {
            next_y += 1.0;
        }
        let (mut along_x, mut along_y) = (0.0, 0.0);
        let (mut at_x, mut at_y) = (start_x, start_y);
        let open = |cell_x: f64, cell_y: f64| {
            self.grid.open_to(self.mask, cell_x, cell_y).unwrap_or(false)
                && !self.danger.is_some_and(|danger| danger.cost(cell_x, cell_y) > limit)
        };
        let failed = |at_x: f64, at_y: f64| (false, hypot(&[at_x * CELL - HALF - from.x, at_y * CELL - HALF - from.y]));
        while along_x <= 1.0 || along_y <= 1.0 {
            along_x = if span_x != 0.0 { (next_x - start_x) * (1.0 / span_x) } else { 1.1 };
            along_y = if span_y != 0.0 { (next_y - start_y) * (1.0 / span_y) } else { 1.1 };
            if along_x >= 1.0 && along_y >= 1.0 {
                break;
            }
            let (to_x, to_y);
            if (along_x - along_y).abs() >= 1e-7 {
                if along_y <= along_x {
                    if along_x <= along_y {
                        return (false, 0.0);
                    }
                    to_x = along_y * span_x + start_x;
                    to_y = next_y;
                    next_y += step_y;
                } else {
                    to_x = next_x;
                    to_y = along_x * span_y + start_y;
                    next_x += step_x;
                }
            } else {
                to_x = next_x;
                next_x += step_x;
                to_y = next_y;
                next_y += step_y;
            }
            if at_x != to_x || at_y != to_y {
                if !open(((at_x + to_x) * 0.5).trunc(), ((at_y + to_y) * 0.5).trunc()) {
                    return failed(at_x, at_y);
                }
                at_x = to_x;
                at_y = to_y;
            }
        }
        if (at_x != end_x || at_y != end_y) && !open(((at_x + end_x) * 0.5).trunc(), ((at_y + end_y) * 0.5).trunc()) {
            return failed(at_x, at_y);
        }
        (true, hypot(&[from.x - to.x, from.y - to.y]))
    }

    /// Whether the lines from each corner of a cell's square at one place to the same corner at another are open,
    /// on the sides it moves along (`wide`).
    pub fn wide(&self, from: LandPoint, to: LandPoint) -> bool {
        let shifted = |offset_x: f64, offset_y: f64| {
            self.line(
                LandPoint::new(from.x + offset_x, from.y + offset_y),
                LandPoint::new(to.x + offset_x, to.y + offset_y),
            )
            .0
        };
        if to.x - from.x != 0.0 {
            let offset_x = if to.x - from.x > 0.0 { HALF } else { -HALF };
            if !(shifted(offset_x, -HALF) && shifted(offset_x, HALF)) {
                return false;
            }
        }
        if to.y - from.y != 0.0 {
            let offset_y = if to.y - from.y > 0.0 { HALF } else { -HALF };
            if !(shifted(-HALF, offset_y) && shifted(HALF, offset_y)) {
                return false;
            }
        }
        true
    }

    /// Whether a way from one place to another leaves the room asked: where both ends have it beside them, the whole
    /// way must (`roomy`).
    pub fn roomy(&self, from: LandPoint, to: LandPoint) -> bool {
        let clearance = self.clearance;
        if clearance == 0.0 {
            return true;
        }
        let direction = unit(to.x - from.x, to.y - from.y);
        if clearance <= self.side(from, direction) && clearance <= self.side(to, direction) {
            return clearance <= self.across(from, to);
        }
        true
    }

    /// The least room beside a way, every 20 along it, the room asked at most (`across`).
    pub fn across(&self, from: LandPoint, to: LandPoint) -> f64 {
        let length = hypot(&[to.x - from.x, to.y - from.y]);
        let direction = unit(to.x - from.x, to.y - from.y);
        let mut least = self.clearance;
        let mut along = 0.0;
        while along < length {
            let at = LandPoint::new(from.x + direction[0] * along, from.y + direction[1] * along);
            least = min(self.side(at, direction), least);
            along += 20.0;
        }
        least
    }

    /// The room at a place across a direction: how far open lines run out to either side, up to twice the room asked
    /// each way (`side`).
    pub fn side(&self, at: LandPoint, direction: [f64; 2]) -> f64 {
        let reach = self.clearance * 2.0;
        let one = self.line(at, LandPoint::new(-direction[1] * reach + at.x, direction[0] * reach + at.y)).1;
        let other = self.line(at, LandPoint::new(at.x - -direction[1] * reach, at.y - direction[0] * reach)).1;
        one + other
    }
}
