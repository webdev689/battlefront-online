//! Routes over the land world's ground (`land.js`'s `route`, `reaches`, `moveGoal`, `moveStart`, `sameZone`), and
//! units moved off ground that closed and sent round what changed (`reroute`, `repath`, `repathSome`, `areaOf`,
//! `inArea`, `crossesArea`).
//!
//! The AI's danger to keep routes from (`routeDanger`) comes with the AI; squads' boxes, which `reroute` and
//! `repath` also send round, with formations; a unit holding its team's slot (`slotPt`) with teams.

use js::hypot;
use maps::CELL;
use paths::{LandGround, LandPaths, LandPoint};
use xml::Database;

use crate::unload::{Axis, hard_extent};
use crate::world::LandWorld;

/// How many units are sent round a change each step (`REPATH_PER_STEP`).
pub const REPATH_PER_STEP: usize = 4;

/// The box round cells that changed, a cell wider each way (`areaOf`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub least: [f64; 2],
    pub most: [f64; 2],
}

impl Area {
    /// The box round cells of a grid of a size (`areaOf`).
    #[must_use]
    pub fn of(cells: &[usize], size: usize) -> Self {
        let (mut least, mut most) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for &cell in cells {
            let at = [(cell % size) as f64 * CELL, (cell / size) as f64 * CELL];
            for axis in 0..2 {
                if at[axis] < least[axis] {
                    least[axis] = at[axis];
                }
                if at[axis] > most[axis] {
                    most[axis] = at[axis];
                }
            }
        }
        Self { least: least.map(|value| value - CELL), most: most.map(|value| value + CELL) }
    }

    /// Whether a place is in it, given room each way (`inArea`).
    #[must_use]
    pub fn holds(&self, x: f64, y: f64, margin: f64) -> bool {
        x >= self.least[0] - margin
            && x <= self.most[0] + margin
            && y >= self.least[1] - margin
            && y <= self.most[1] + margin
    }

    /// Whether a way from a place crosses it, leg by leg (`crossesArea`).
    #[must_use]
    pub fn crossed(&self, x: f64, y: f64, way: &[LandPoint]) -> bool {
        let mut from = [x, y];
        for point in way {
            let along = [point.x - from[0], point.y - from[1]];
            let (mut first, mut last) = (0.0, 1.0);
            let mut crosses = true;
            for axis in 0..2 {
                let (step, low, high, start) = (along[axis], self.least[axis], self.most[axis], from[axis]);
                if step.abs() < 1e-9 {
                    if start < low || start > high {
                        crosses = false;
                        break;
                    }
                    continue;
                }
                let (mut enter, mut leave) = ((low - start) / step, (high - start) / step);
                if enter > leave {
                    (enter, leave) = (leave, enter);
                }
                if enter > first {
                    first = enter;
                }
                if leave < last {
                    last = leave;
                }
                if first > last {
                    crosses = false;
                    break;
                }
            }
            if crosses {
                return true;
            }
            from = [point.x, point.y];
        }
        false
    }
}

const fn point(x: f64, y: f64) -> LandPoint {
    LandPoint { x, y }
}

/// The cell a place's coordinate falls in, as the paths count cells.
fn cell(value: f64) -> f64 {
    ((value + CELL / 2.0) / CELL).trunc()
}

impl LandWorld {
    /// The ground as the paths read it, and the paths, apart.
    fn paths_and_ground(&mut self) -> (&mut LandPaths, LandGround<'_>) {
        let ground = &mut self.ground;
        let view = LandGround {
            size: ground.size,
            version: ground.version,
            kinds: &ground.kind,
            open: &ground.open,
            play_min: ground.play_min,
            play_max: ground.play_max,
        };
        (&mut ground.paths, view)
    }

    fn path_mask(&self, need: u32) -> i32 {
        self.mask_of(need).unwrap_or(0) as i32
    }

    /// The route for a need from one place to another, with room beside it (`route`).
    pub fn route(&mut self, from: [f64; 2], to: [f64; 2], need: u32, clearance: f64) -> Option<Vec<LandPoint>> {
        let mask = self.path_mask(need);
        let (paths, ground) = self.paths_and_ground();
        paths.route(&ground, mask, point(from[0], from[1]), point(to[0], to[1]), clearance, None)
    }

    /// Whether a need has a route from one place to another (`reaches`).
    pub fn reaches(&mut self, from: [f64; 2], to: [f64; 2], need: u32) -> bool {
        let mask = self.path_mask(need);
        let (paths, ground) = self.paths_and_ground();
        paths.reaches(&ground, mask, point(from[0], from[1]), point(to[0], to[1]), None)
    }

    /// Where a unit at a place moving toward a goal can go in its zone (`moveGoal`).
    pub fn move_goal(&mut self, from: [f64; 2], to: [f64; 2], need: u32) -> Option<[f64; 2]> {
        let mask = self.path_mask(need);
        let (paths, ground) = self.paths_and_ground();
        paths.zone_goal(&ground, mask, point(from[0], from[1]), point(to[0], to[1])).map(|goal| [goal.x, goal.y])
    }

    /// Whether two places are in one zone for a need (`sameZone`).
    pub fn same_zone(&mut self, from: [f64; 2], to: [f64; 2], need: u32) -> bool {
        let mask = self.path_mask(need);
        let (paths, ground) = self.paths_and_ground();
        paths.sync(&ground);
        let zone = paths.zone_at(cell(from[0]), cell(from[1]), mask);
        zone >= 0 && paths.zone_at(cell(to[0]), cell(to[1]), mask) == zone
    }

    /// Where a group's move starts from (`moveStart`): its centre where the lead may walk there straight, or by a way
    /// less than 1.9 times as long as the line, in its own zone; else where the lead stands.
    pub fn move_start(&mut self, lead: [f64; 2], centre: [f64; 2], need: u32, radius: f64) -> [f64; 2] {
        let mask = self.path_mask(need);
        let (paths, ground) = self.paths_and_ground();
        paths.sync(&ground);
        let zone = paths.zone_at(cell(lead[0]), cell(lead[1]), mask);
        if zone < 0 || paths.zone_at(cell(centre[0]), cell(centre[1]), mask) != zone {
            return lead;
        }
        if paths.line(mask, point(lead[0], lead[1]), point(centre[0], centre[1])) {
            return centre;
        }
        let Some(way) = self.route(lead, centre, need, radius) else { return lead };
        let (mut length, mut from) = (0.0, lead);
        for step in &way {
            length += hypot(&[step.x - from[0], step.y - from[1]]);
            from = [step.x, step.y];
        }
        if length <= hypot(&[centre[0] - lead[0], centre[1] - lead[1]]) * 1.9 { centre } else { lead }
    }

    /// A unit's way found again to where it was going, or to the nearest open cell to that (`repath`).
    pub fn repath(&mut self, id: u32) {
        let Some(unit) = self.unit(id) else { return };
        let Some(goal) = unit.path.last().copied().filter(|_| !unit.dead) else { return };
        let (from, need) = ([unit.x, unit.y], unit.need);
        let target = if self.is_open(goal.x, goal.y, 1) {
            Some([goal.x, goal.y])
        } else {
            self.nearest_open(goal.x, goal.y, 1, None)
        };
        let way = target.and_then(|target| self.route(from, target, need, 0.0)).unwrap_or_default();
        if let Some(unit) = self.unit_mut(id) {
            unit.path = way;
        }
    }

    /// After the ground changed round cells, or anywhere: units left without room moved to free cells, and those
    /// whose ways cross what changed sent round it, at once where the change was anywhere, else a few each step
    /// (`reroute`).
    pub fn reroute(&mut self, database: &Database, cells: Option<&[usize]>) {
        let area = cells.filter(|cells| !cells.is_empty()).map(|cells| Area::of(cells, self.ground.size));
        let ids: Vec<u32> = self.units.iter().filter(|unit| !unit.dead && !unit.flies).map(|unit| unit.id).collect();
        for id in ids {
            let Some(unit) = self.unit(id) else { continue };
            let size = area.map_or(0.0, |_| {
                hypot(&[hard_extent(database, unit, Axis::Along), hard_extent(database, unit, Axis::Across)])
            });
            let need = unit.need.max(1);
            let inside = area.is_none_or(|area| area.holds(unit.x, unit.y, size));
            if inside
                && !self.is_open(unit.x, unit.y, need)
                && let Some([x, y]) = self.nearest_free(unit, need)
                && let Some(unit) = self.unit_mut(id)
            {
                (unit.x, unit.y) = (x, y);
            }
            let Some(unit) = self.unit(id) else { continue };
            if unit.path.is_empty() || !area.is_none_or(|area| area.crossed(unit.x, unit.y, &unit.path)) {
                continue;
            }
            if area.is_some() {
                if !self.to_repath.contains(&id) {
                    self.to_repath.push(id);
                }
            } else {
                self.repath(id);
            }
        }
    }

    /// A few of the units waiting to be sent round a change, in the order they began waiting (`repathSome`).
    pub fn repath_some(&mut self) {
        let count = self.to_repath.len().min(REPATH_PER_STEP);
        for id in self.to_repath.drain(..count).collect::<Vec<_>>() {
            self.repath(id);
        }
    }
}
