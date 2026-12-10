//! The units filed by map cell each step (`sim.js`'s unit grid, filed in `updateBegin`), and what is found through it:
//! the units near a point (`near`), the nearest that passes a test (`nearestUnit`), those that pass a test near either
//! of two points (`unitsAround`) and the enemy a homing shot seeks (`seekTarget`). A unit is named by its place among
//! the world's units, as the reference names it by its place when filed (`gridAt`); the port never takes one out.

use std::collections::HashMap;

use xml::Database;

use crate::unit::Unit;
use crate::unit_type::number_or;
use crate::world::World;

/// A cell's side in map units (`UNIT_CELL`), and how far beyond its reach a lookup looks (`UNIT_PAD`): a unit may have
/// moved since the step filed it.
pub const UNIT_CELL: f64 = 1024.0;
pub const UNIT_PAD: f64 = 200.0;

/// The live units at the start of a step, filed by the cell holding their centre.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitGrid {
    cells: HashMap<[u64; 2], Vec<usize>>,
    /// The cells holding anyone, each once, in the order first filed.
    filed: Vec<[f64; 2]>,
    /// The least and most cell of a live unit across, then down, each way on its own: a unit's cell not a number
    /// counts nowhere that way; infinity and its negative where none counts.
    span: [f64; 4],
    /// How many units the world had when filed (`unitGridN`): those made since are looked at one by one.
    pub count: usize,
    /// The largest hit radius of a unit filed (`unitGridHitReach`).
    pub hit_reach: f64,
}

/// A cell's key: its coordinates' bits, -0 as 0.
fn key(cell_x: f64, cell_y: f64) -> [u64; 2] {
    [(cell_x + 0.0).to_bits(), (cell_y + 0.0).to_bits()]
}

/// The cell a coordinate falls in.
#[must_use]
pub fn cell(coordinate: f64) -> f64 {
    (coordinate / UNIT_CELL).floor()
}

impl Default for UnitGrid {
    fn default() -> Self {
        let span = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        Self { cells: HashMap::new(), filed: Vec::new(), span, count: 0, hit_reach: 0.0 }
    }
}

impl UnitGrid {
    /// Files the world's live units by the cells their centres fall in, in their order. A unit whose cell is not finite
    /// is filed nowhere.
    #[must_use]
    pub fn file(units: &[Unit]) -> Self {
        let mut grid = Self { count: units.len(), ..Self::default() };
        for (place, unit) in units.iter().enumerate() {
            if unit.dead {
                continue;
            }
            if unit.hit_radius > grid.hit_reach {
                grid.hit_reach = unit.hit_radius;
            }
            let (cell_x, cell_y) = (cell(unit.x), cell(unit.y));
            let span = &mut grid.span;
            if cell_x < span[0] {
                span[0] = cell_x;
            }
            if cell_x > span[1] {
                span[1] = cell_x;
            }
            if cell_y < span[2] {
                span[2] = cell_y;
            }
            if cell_y > span[3] {
                span[3] = cell_y;
            }
            if !(cell_x.is_finite() && cell_y.is_finite()) {
                continue;
            }
            let list = grid.cells.entry(key(cell_x, cell_y)).or_default();
            if list.is_empty() {
                grid.filed.push([cell_x, cell_y]);
            }
            list.push(place);
        }
        grid
    }

    /// The least and most cell of a live unit, across, then down (`unitGridCells`).
    #[must_use]
    pub fn span(&self) -> [f64; 4] {
        self.span
    }

    /// The units filed in a cell, in their order.
    #[must_use]
    pub fn filed(&self, cell_x: f64, cell_y: f64) -> &[usize] {
        self.cells.get(&key(cell_x, cell_y)).map_or(&[], Vec::as_slice)
    }

    /// The cells within `pad` of a point, held to the span, each once and in no order the result may read. A box with
    /// more cells than are filed walks the filed cells instead, which finds the same.
    #[must_use]
    pub fn cells_near(&self, x: f64, y: f64, pad: f64) -> Vec<[f64; 2]> {
        let [least_x, most_x, least_y, most_y] = self.span;
        let x0 = js::max(least_x, cell(x - pad));
        let x1 = js::min(most_x, cell(x + pad));
        let y0 = js::max(least_y, cell(y - pad));
        let y1 = js::min(most_y, cell(y + pad));
        // NaN or an empty box holds nothing, as the reference's loops run over none.
        if !(x0 <= x1 && y0 <= y1) {
            return Vec::new();
        }
        let inside = |[cell_x, cell_y]: &[f64; 2]| *cell_x >= x0 && *cell_x <= x1 && *cell_y >= y0 && *cell_y <= y1;
        if (x1 - x0 + 1.0) * (y1 - y0 + 1.0) > self.filed.len() as f64 {
            return self.filed.iter().copied().filter(inside).collect();
        }
        let mut cells = Vec::new();
        let mut cell_x = x0;
        while cell_x <= x1 {
            let mut cell_y = y0;
            while cell_y <= y1 {
                if self.cells.contains_key(&key(cell_x, cell_y)) {
                    cells.push([cell_x, cell_y]);
                }
                cell_y += 1.0;
            }
            cell_x += 1.0;
        }
        cells
    }

    /// The filed cells by ring about a cell (the larger of their distances across and down, in cells), nearest first.
    fn rings_about(&self, centre_x: f64, centre_y: f64) -> Vec<(f64, [f64; 2])> {
        let mut rings: Vec<(f64, [f64; 2])> = self
            .filed
            .iter()
            .map(|&[cell_x, cell_y]| (js::max((cell_x - centre_x).abs(), (cell_y - centre_y).abs()), [cell_x, cell_y]))
            .collect();
        rings.sort_by(|a, b| a.0.total_cmp(&b.0));
        rings
    }
}

/// The nearest unit found so far, and how far it is.
struct Nearest {
    best: Option<usize>,
    distance: f64,
}

impl Nearest {
    /// Takes a unit nearer than the best, or as near and earlier. One at no finite distance is never taken: the
    /// reference fails comparing it with none.
    fn consider(&mut self, place: usize, distance: f64) {
        if distance < self.distance || (distance == self.distance && self.best.is_some_and(|best| place < best)) {
            self.best = Some(place);
            self.distance = distance;
        }
    }
}

impl World {
    /// Files the live units by cell for the step (`updateBegin`'s unit grid).
    pub fn file_units(&mut self) {
        self.unit_grid = Some(UnitGrid::file(&self.units));
    }

    /// The units whose centres were filed within a reach of a point and its pad, in their order, then each made since
    /// (`near`); every unit where none is filed yet. The dead among them too: the caller tests what it needs.
    #[must_use]
    pub fn near(&self, x: f64, y: f64, reach: f64) -> Vec<usize> {
        let Some(grid) = &self.unit_grid else { return (0..self.units.len()).collect() };
        let mut found: Vec<usize> = Vec::new();
        for [cell_x, cell_y] in grid.cells_near(x, y, reach + UNIT_PAD) {
            found.extend_from_slice(grid.filed(cell_x, cell_y));
        }
        found.sort_unstable();
        found.extend(grid.count..self.units.len());
        found
    }

    /// The live unit nearest a point by centre on the plane that passes a test, but the one excepted (`nearestUnit`):
    /// of equals, the first. Searched ring by ring about the point's cell, stopping once no unit filed further out can
    /// be nearer, even had it moved its pad; those made since the step filed them are looked at too.
    pub fn nearest_unit(
        &self,
        x: f64,
        y: f64,
        except: Option<usize>,
        mut accept: impl FnMut(&Unit) -> bool,
    ) -> Option<usize> {
        let mut nearest = Nearest { best: None, distance: f64::INFINITY };
        let mut consider = |nearest: &mut Nearest, place: usize| {
            let unit = &self.units[place];
            if Some(place) != except && !unit.dead && accept(unit) {
                nearest.consider(place, js::hypot(&[unit.x - x, unit.y - y]));
            }
        };
        let Some(grid) = &self.unit_grid else {
            (0..self.units.len()).for_each(|place| consider(&mut nearest, place));
            return nearest.best;
        };
        (grid.count..self.units.len()).for_each(|place| consider(&mut nearest, place));
        let (centre_x, centre_y) = (cell(x), cell(y));
        if !(centre_x.is_finite() && centre_y.is_finite()) {
            return nearest.best;
        }
        // Whether to stop is asked as each ring starts, never within one, where a unit moved since it was filed can
        // be nearer than one found before it in the same ring.
        let mut ring_at = None;
        for (ring, [cell_x, cell_y]) in grid.rings_about(centre_x, centre_y) {
            if ring_at != Some(ring) {
                if nearest.best.is_some() && nearest.distance < (ring - 1.0) * UNIT_CELL - UNIT_PAD {
                    break;
                }
                ring_at = Some(ring);
            }
            grid.filed(cell_x, cell_y).iter().for_each(|&place| consider(&mut nearest, place));
        }
        nearest.best
    }

    /// The units that pass a test whose hit circles could reach within a reach of either point, in their order, then
    /// each made since that passes (`unitsAround`); every unit that passes where none is filed yet.
    pub fn units_around(
        &self,
        first: ([f64; 2], f64),
        second: Option<([f64; 2], f64)>,
        mut accept: impl FnMut(&Unit) -> bool,
    ) -> Vec<usize> {
        let Some(grid) = &self.unit_grid else {
            return (0..self.units.len()).filter(|&place| accept(&self.units[place])).collect();
        };
        let pad = grid.hit_reach + UNIT_PAD;
        let mut cells = grid.cells_near(first.0[0], first.0[1], first.1 + pad);
        if let Some(([x, y], reach)) = second {
            for found in grid.cells_near(x, y, reach + pad) {
                if !cells.contains(&found) {
                    cells.push(found);
                }
            }
        }
        let mut found: Vec<usize> = Vec::new();
        for [cell_x, cell_y] in cells {
            found.extend(grid.filed(cell_x, cell_y).iter().copied().filter(|&place| accept(&self.units[place])));
        }
        found.sort_unstable();
        found.extend((grid.count..self.units.len()).filter(|&place| accept(&self.units[place])));
        found
    }

    /// Whether an enemy's sensor jamming still reaches a unit (`jammed`): for Sensor_Jamming_Time (half a second).
    #[must_use]
    pub fn jammed(&self, database: &Database, unit: &Unit) -> bool {
        let span = number_or(&database.constants(), "Sensor_Jamming_Time", 0.5);
        unit.jammed_at >= 0.0 && self.time - unit.jammed_at < span
    }

    /// The enemy nearest a homing shot in three dimensions, within its scan, that it may home on (`seekTarget`): live,
    /// in the battle, a target, not neutral, not of the shot's team and not jammed; of equals, the first.
    #[must_use]
    pub fn seek_target(&self, database: &Database, at: [f64; 3], scan: f64, team: Option<i32>) -> Option<usize> {
        let (mut best, mut best_distance) = (None::<usize>, scan * scan);
        let mut take = |place: usize| {
            let unit = &self.units[place];
            let unit_team = self.player(unit.player).map(|player| player.team);
            if unit.dead
                || unit.in_jump()
                || !unit.targetable_unit
                || unit.player < 0
                || (unit_team.is_some() && unit_team == team)
            {
                return;
            }
            let (dx, dy, dz) = (unit.x - at[0], unit.y - at[1], unit.z - at[2]);
            let distance = dx * dx + dy * dy + dz * dz;
            let nearer = distance < best_distance || (distance == best_distance && best.is_some_and(|b| place < b));
            if nearer && !self.jammed(database, unit) {
                best = Some(place);
                best_distance = distance;
            }
        };
        let Some(grid) = &self.unit_grid else {
            (0..self.units.len()).for_each(take);
            return best;
        };
        for [cell_x, cell_y] in grid.cells_near(at[0], at[1], scan + UNIT_PAD) {
            grid.filed(cell_x, cell_y).iter().for_each(|&place| take(place));
        }
        (grid.count..self.units.len()).for_each(take);
        best
    }
}
