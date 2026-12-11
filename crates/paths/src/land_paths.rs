//! The land map's paths as the world asks for them (`landpath.js`'s `LandPaths`): routes between places, whether
//! there is one, the nearest place a unit may stand, a goal brought into the zone a unit can reach, and the lines,
//! rectangles and zones the world reads itself.

use crate::land_grid::{CELL, LandGrid, LandGround, LandPoint, ZoneMaps, cell_of};
use crate::land_lines::{Asking, Danger};

/// The land map's paths: its grid of rectangles, made again when the ground's count changes, and the zones each
/// mask has.
#[derive(Debug, Clone, Default)]
pub struct LandPaths {
    version: Option<u64>,
    grid: LandGrid,
    zones: ZoneMaps,
}

/// Each cell of the ring `ring` cells out from a cell, row by row, in the order the reference walks it.
fn ring(centre: [f64; 2], ring: i32) -> impl Iterator<Item = [f64; 2]> {
    (-ring..=ring).flat_map(move |dy| {
        let edge = dy == -ring || dy == ring;
        let row: Vec<i32> = if edge { (-ring..=ring).collect() } else { vec![-ring, ring] };
        let row = if ring == 0 { vec![0] } else { row };
        row.into_iter().map(move |dx| [centre[0] + f64::from(dx), centre[1] + f64::from(dy)])
    })
}

impl LandPaths {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The grid made again where the ground's count has changed (`sync`).
    pub fn sync(&mut self, ground: &LandGround) {
        if self.version == Some(ground.version) {
            return;
        }
        self.version = Some(ground.version);
        self.zones.clear();
        self.grid = LandGrid::new(ground);
    }

    fn asking<'asked>(&'asked self, mask: i32, clearance: f64, danger: Option<Danger<'asked>>) -> Asking<'asked> {
        Asking { grid: &self.grid, mask, clearance, danger }
    }

    /// The rectangle a place is in, -1 for none (`rectOf`).
    #[must_use]
    pub fn rect_of(&self, x: f64, y: f64) -> i32 {
        self.grid.rect_of(x, y)
    }

    /// Each rectangle's zone for a mask, -1 where it may not stand (`zones`).
    pub fn zones(&mut self, mask: i32) -> &[i32] {
        self.zones.of(&self.grid, mask)
    }

    /// The zone of a cell for a mask, -1 for none (`zoneAt`).
    pub fn zone_at(&mut self, cell_x: f64, cell_y: f64, mask: i32) -> i32 {
        let rect = self.grid.rect_of_cell(cell_x, cell_y);
        usize::try_from(rect).map_or(-1, |rect| self.zones.of(&self.grid, mask)[rect])
    }

    /// Whether a unit of a mask may walk straight from one place to another (`line`).
    #[must_use]
    pub fn line(&self, mask: i32, from: LandPoint, to: LandPoint) -> bool {
        self.asking(mask, 0.0, None).line(from, to).0
    }

    /// The way between two places on the grid, with the room asked beside it, made smooth where asked (`request`).
    #[must_use]
    pub fn request(
        &self,
        mask: i32,
        start: LandPoint,
        goal: LandPoint,
        clearance: f64,
        smooth: bool,
    ) -> Option<Vec<LandPoint>> {
        self.asking(mask, clearance, None).request(start, goal, smooth)
    }

    /// The nearest cell's centre a unit of a mask may stand on, in rings out to 39 cells (`nearestCell`).
    #[must_use]
    pub fn nearest_cell(&self, mask: i32, x: f64, y: f64) -> Option<LandPoint> {
        let centre = [cell_of(x), cell_of(y)];
        (0..40).flat_map(|distance| ring(centre, distance)).find_map(|[cell_x, cell_y]| {
            (self.grid.enters(mask, cell_x, cell_y) && self.grid.rect_of_cell(cell_x, cell_y) >= 0)
                .then(|| LandPoint::new(cell_x * CELL, cell_y * CELL))
        })
    }

    /// A route's ends: each place itself where a unit may stand there, else the nearest cell it may.
    fn ends(&self, mask: i32, start: LandPoint, goal: LandPoint) -> Option<(LandPoint, LandPoint)> {
        let end = |place: LandPoint| {
            if self.grid.enters(mask, cell_of(place.x), cell_of(place.y)) && self.grid.rect_of(place.x, place.y) >= 0 {
                Some(place)
            } else {
                self.nearest_cell(mask, place.x, place.y)
            }
        };
        Some((end(start)?, end(goal)?))
    }

    /// Whether two places are in one zone, the first in one at all.
    fn joined(&mut self, mask: i32, start: LandPoint, goal: LandPoint) -> bool {
        let zone = self.zone_at(cell_of(start.x), cell_of(start.y), mask);
        zone >= 0 && zone == self.zone_at(cell_of(goal.x), cell_of(goal.y), mask)
    }

    /// The route from one place to another for a unit of a mask (`route`): from the nearest cells it may stand on
    /// where it may not stand at either, none where they are not in one zone; with the room asked and kept from
    /// danger; without its first point, but where the start was moved; the goal alone where nothing is left.
    pub fn route(
        &mut self,
        ground: &LandGround,
        mask: i32,
        start: LandPoint,
        goal: LandPoint,
        clearance: f64,
        danger: Option<Danger>,
    ) -> Option<Vec<LandPoint>> {
        self.sync(ground);
        let (from, to) = self.ends(mask, start, goal)?;
        if !self.joined(mask, from, to) {
            return None;
        }
        let mut way = self.asking(mask, clearance, danger).request(from, to, true)?;
        if !way.is_empty() {
            way.remove(0);
        }
        if from.x != start.x || from.y != start.y {
            way.insert(0, from);
        }
        Some(if way.is_empty() { vec![to] } else { way })
    }

    /// Whether `route` would find a way, its search stopped at the goal's rectangle (`reaches`).
    pub fn reaches(
        &mut self,
        ground: &LandGround,
        mask: i32,
        start: LandPoint,
        goal: LandPoint,
        danger: Option<Danger>,
    ) -> bool {
        self.sync(ground);
        let Some((from, to)) = self.ends(mask, start, goal) else { return false };
        self.joined(mask, from, to) && self.asking(mask, 0.0, danger).search(from, to, true, true).is_some()
    }

    /// A goal a unit at a place can reach (`zoneGoal`): the goal itself where it is in the unit's zone, else the
    /// nearest cell's centre to the unit that is, in rings out to 29 cells round the goal.
    pub fn zone_goal(&mut self, ground: &LandGround, mask: i32, from: LandPoint, goal: LandPoint) -> Option<LandPoint> {
        self.sync(ground);
        let mut zone = self.zone_at(cell_of(from.x), cell_of(from.y), mask);
        if zone < 0 {
            let nearest = self.nearest_cell(mask, from.x, from.y)?;
            zone = self.zone_at(cell_of(nearest.x), cell_of(nearest.y), mask);
            if zone < 0 {
                return None;
            }
        }
        let centre = [cell_of(goal.x), cell_of(goal.y)];
        if self.zone_at(centre[0], centre[1], mask) == zone {
            return Some(goal);
        }
        for distance in 1..30 {
            let mut best: Option<LandPoint> = None;
            let mut farthest = f64::INFINITY;
            for [cell_x, cell_y] in ring(centre, distance) {
                if self.zone_at(cell_x, cell_y, mask) != zone {
                    continue;
                }
                let (dx, dy) = (cell_x * CELL - from.x, cell_y * CELL - from.y);
                let squared = dx * dx + dy * dy;
                if squared < farthest {
                    farthest = squared;
                    best = Some(LandPoint::new(cell_x * CELL, cell_y * CELL));
                }
            }
            if best.is_some() {
                return best;
            }
        }
        None
    }
}
