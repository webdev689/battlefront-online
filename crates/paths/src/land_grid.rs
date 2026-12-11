//! The land grid as `landpath.js`'s `LandPaths` files it (`sync`): each cell's kinds of ground, closed outside the
//! play area and where the world has it shut, cut into rectangles of cells alike, each with its neighbours; and the
//! zones each mask of kinds of ground can walk between.

use std::collections::BTreeMap;

use xml::terrain::{CLEAR, OBSTACLE};

/// The distance between two cells' centres, and half of it.
pub(crate) const CELL: f64 = 20.0;
pub(crate) const HALF: f64 = CELL / 2.0;

/// A place on the land map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LandPoint {
    pub x: f64,
    pub y: f64,
}

impl LandPoint {
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// The world's ground as the paths read it: its cells a side, a count that changes with it (`groundVer`), each
/// cell's kinds of ground (`kind`, [`xml::terrain`]) and whether it is open, and the play area's corners, the whole
/// map where the map gives none.
#[derive(Debug, Clone, Copy)]
pub struct LandGround<'ground> {
    pub size: usize,
    pub version: u64,
    pub kinds: &'ground [u16],
    pub open: &'ground [u8],
    pub play_min: Option<[f64; 2]>,
    pub play_max: Option<[f64; 2]>,
}

/// The cell a coordinate is in, cells centred on multiples of [`CELL`] (`cellOf`).
pub(crate) fn cell_of(coordinate: f64) -> f64 {
    ((HALF + coordinate) / CELL).trunc()
}

/// The grid of rectangles, made again each time the ground changes.
#[derive(Debug, Clone, Default)]
pub(crate) struct LandGrid {
    /// Cells a side, and each cell's kinds of ground with the play area's and the world's closed cells.
    pub size: i64,
    pub bits: Vec<i32>,
    /// The rectangles' grid: where it starts among the cells, its cells across and down, and the cells a row of
    /// it holds, one more than across.
    pub origin: [i64; 2],
    pub across: i64,
    pub down: i64,
    pub row: i64,
    /// Each cell's rectangle, -1 in the border.
    pub ids: Vec<i32>,
    /// Each rectangle's first cell among the map's, size and kinds of ground.
    pub rect_x: Vec<i64>,
    pub rect_y: Vec<i64>,
    pub rect_width: Vec<i64>,
    pub rect_height: Vec<i64>,
    pub rect_bits: Vec<i32>,
    /// Each rectangle's neighbours: those of rectangle `k` from `neighbour_start[k]` to `neighbour_start[k + 1]`.
    pub neighbour_start: Vec<usize>,
    pub neighbours: Vec<i32>,
}

/// A grid's value at a place, none off it, as a typed array reads undefined.
fn value(list: &[i32], place: i64) -> Option<i32> {
    usize::try_from(place).ok().and_then(|place| list.get(place)).copied()
}

impl LandGrid {
    pub fn new(ground: &LandGround) -> Self {
        let size = ground.size as i64;
        let side = (ground.size as f64 - 1.0) * CELL;
        let low = ground.play_min.unwrap_or([0.0, 0.0]);
        let high = ground.play_max.unwrap_or([side, side]);
        let mut bits = vec![0; ground.size * ground.size];
        for y in 0..ground.size {
            for x in 0..ground.size {
                let cell = y * ground.size + x;
                let (at_x, at_y) = (x as f64 * CELL, y as f64 * CELL);
                let mut kinds = i32::from(ground.kinds.get(cell).copied().unwrap_or(0));
                if at_x <= low[0] || at_x >= high[0] || at_y <= low[1] || at_y >= high[1] {
                    kinds |= OBSTACLE as i32;
                }
                if ground.open.get(cell).copied().unwrap_or(0) == 0 {
                    kinds |= OBSTACLE as i32;
                }
                let others = kinds & !(CLEAR as i32);
                bits[cell] = if others != 0 { others } else { kinds };
            }
        }
        let origin = [((low[0] + 5.0) / 20.0).trunc() as i64, ((low[1] + 5.0) / 20.0).trunc() as i64];
        let across = (((high[0] - low[0] + 5.0) / 20.0).trunc() as i64).max(0);
        let down = (((high[1] - low[1] + 5.0) / 20.0).trunc() as i64).max(0);
        let mut grid = Self { size, bits, origin, across, down, row: across + 1, ..Self::default() };
        grid.cut(down + 1);
        grid.find_neighbours();
        grid
    }

    /// The cells' kinds of ground on the rectangles' grid, -1 in its last row and column and off the map.
    fn kinds_on_grid(&self, rows: i64) -> Vec<i32> {
        let mut kinds = vec![-1; (self.row * rows) as usize];
        for row in 0..rows {
            for column in 0..self.row {
                let (x, y) = (column + self.origin[0], row + self.origin[1]);
                let border = column == self.row - 1 || row == rows - 1;
                if !border && x >= 0 && y >= 0 && x < self.size && y < self.size {
                    kinds[(row * self.row + column) as usize] = self.bits[(y * self.size + x) as usize];
                }
            }
        }
        kinds
    }

    /// Each cell of the grid but its border given to a rectangle grown from the first cell of none, row by row.
    fn cut(&mut self, rows: i64) {
        let kinds = self.kinds_on_grid(rows);
        let mut ids = vec![-1; kinds.len()];
        for y in 0..rows - 1 {
            let mut x = 0;
            while x + 1 < self.row {
                let place = y * self.row + x;
                let have = ids[place as usize];
                if have != -1 {
                    x += self.rect_width[have as usize];
                    continue;
                }
                let (width, height) =
                    grow(&kinds, &ids, self.row, place, self.row - x - 1, rows - y - 1, x != 0, y != 0);
                let id = self.rect_x.len() as i32;
                for down in 0..height {
                    let start = (place + down * self.row) as usize;
                    let end = (start + width as usize).min(ids.len());
                    ids[start.min(end)..end].fill(id);
                }
                self.rect_x.push(x);
                self.rect_y.push(y);
                self.rect_width.push(width);
                self.rect_height.push(height);
                self.rect_bits.push(kinds[place as usize]);
                x += width;
            }
        }
        self.ids = ids;
    }

    /// Each rectangle's neighbours: right, left, below and above, each run of one rectangle listed once; then the
    /// rectangles placed among the map's cells.
    fn find_neighbours(&mut self) {
        let rows = self.down + 1;
        let mut start = Vec::with_capacity(self.rect_x.len() + 1);
        let mut list = Vec::new();
        for rect in 0..self.rect_x.len() {
            start.push(list.len());
            let (x, y, width, height) =
                (self.rect_x[rect], self.rect_y[rect], self.rect_width[rect], self.rect_height[rect]);
            let mut last = -1;
            let mut add = |place: i64, skip_border: bool| {
                let id = self.ids[place as usize];
                if id != last && !(skip_border && id == -1) {
                    list.push(id);
                    last = id;
                }
            };
            if x + width + 1 < self.row {
                (0..height).for_each(|down| add((y + down) * self.row + x + width, false));
            }
            if x != 0 {
                (0..height).for_each(|down| add((y + down) * self.row + x - 1, false));
            }
            if y + height + 1 < rows {
                (0..width).for_each(|along| add((y + height) * self.row + x + along, true));
            }
            if y != 0 {
                (0..width).for_each(|along| add((y - 1) * self.row + x + along, true));
            }
        }
        start.push(list.len());
        self.neighbour_start = start;
        self.neighbours = list;
        for x in &mut self.rect_x {
            *x += self.origin[0];
        }
        for y in &mut self.rect_y {
            *y += self.origin[1];
        }
    }

    pub fn count(&self) -> usize {
        self.rect_x.len()
    }

    /// The rectangle a cell is in, -1 off the grid (`rectOfCell`).
    pub fn rect_of_cell(&self, cell_x: f64, cell_y: f64) -> i32 {
        let (x, y) = (cell_x - self.origin[0] as f64, cell_y - self.origin[1] as f64);
        if x >= 0.0 && x < self.across as f64 && y >= 0.0 && y < self.down as f64 {
            self.ids[(y as i64 * self.row + x as i64) as usize]
        } else {
            -1
        }
    }

    /// The rectangle a place is in (`rectOf`).
    pub fn rect_of(&self, x: f64, y: f64) -> i32 {
        self.rect_of_cell(cell_of(x), cell_of(y))
    }

    /// Whether a unit of a mask may stand in a cell (`enters`).
    pub fn enters(&self, mask: i32, cell_x: f64, cell_y: f64) -> bool {
        let size = self.size as f64;
        if !(cell_x >= 0.0 && cell_y >= 0.0 && cell_x < size && cell_y < size) {
            return false;
        }
        let kinds = self.bits[(cell_y as i64 * self.size + cell_x as i64) as usize];
        kinds & mask == kinds
    }

    /// Whether the cell at a place of the map's grid is open to a mask, as a typed array reads it: none off it.
    pub fn open_to(&self, mask: i32, cell_x: f64, cell_y: f64) -> Option<bool> {
        let size = self.size as f64;
        (cell_x >= 0.0 && cell_x < size && cell_y >= 0.0 && cell_y < size).then(|| {
            let kinds = self.bits[(cell_y as i64 * self.size + cell_x as i64) as usize];
            kinds & mask == kinds
        })
    }

    /// Each rectangle's zone for a mask: rectangles it may stand in joined through neighbours it may stand in, -1 for
    /// the rest (`zones`).
    pub fn zones(&self, mask: i32) -> Vec<i32> {
        let mut zones = vec![-1; self.count()];
        let mut stack = Vec::new();
        let mut id = 0;
        for rect in 0..self.count() {
            let kinds = self.rect_bits[rect];
            if zones[rect] != -1 || kinds & mask != kinds {
                continue;
            }
            zones[rect] = id;
            stack.push(rect);
            while let Some(current) = stack.pop() {
                for &neighbour in &self.neighbours[self.neighbour_start[current]..self.neighbour_start[current + 1]] {
                    let Ok(neighbour) = usize::try_from(neighbour) else { continue };
                    let kinds = self.rect_bits[neighbour];
                    if zones[neighbour] == -1 && kinds & mask == kinds {
                        zones[neighbour] = id;
                        stack.push(neighbour);
                    }
                }
            }
            id += 1;
        }
        zones
    }
}

/// The zones of each mask asked, kept until the ground changes.
#[derive(Debug, Clone, Default)]
pub(crate) struct ZoneMaps(BTreeMap<i32, Vec<i32>>);

impl ZoneMaps {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn of(&mut self, grid: &LandGrid, mask: i32) -> &[i32] {
        self.0.entry(mask).or_insert_with(|| grid.zones(mask))
    }
}

/// How far a rectangle grows from a cell of none (`grow`): across and down while the cells are alike and free, then
/// on along the side that held, kept from growing past twice as long as it is wide; two cells of a kind are one.
#[allow(clippy::too_many_arguments, reason = "the reference's own arguments, each read once")]
fn grow(
    kinds: &[i32],
    ids: &[i32],
    row: i64,
    place: i64,
    most_across: i64,
    most_down: i64,
    left: bool,
    up: bool,
) -> (i64, i64) {
    let alike = kinds[place as usize];
    let same = |at: i64| value(kinds, at) == Some(alike) && value(ids, at) == Some(-1);
    let mut most_down = most_down;
    let (mut across, mut down) = (1, 1);
    let (mut column_blocked, mut row_blocked, mut corner_blocked) = (false, false, false);
    let (mut width, mut height, mode);
    let settled = |across: i64, down: i64, most_down: i64, column: bool, row_held: bool, corner: bool| {
        let mode = if row_held {
            if column { 0 } else { 1 }
        } else if column || corner {
            2
        } else {
            0
        };
        (across.min(most_across), down.min(most_down), mode)
    };
    if most_across == 0 {
        (width, height, mode) = settled(across, down, most_down, column_blocked, row_blocked, corner_blocked);
    } else {
        loop {
            if most_down < down {
                (width, height, mode) = settled(across, down, most_down, column_blocked, row_blocked, corner_blocked);
                break;
            }
            if (0..down).any(|step| !same(place + step * row + across)) {
                column_blocked = true;
            }
            let mut column = 0;
            while column < across {
                if !same(place + down * row + column) {
                    row_blocked = true;
                    break;
                }
                column += 1;
            }
            if !same(place + down * row + column) {
                corner_blocked = true;
            }
            if column_blocked || corner_blocked {
                if row_blocked {
                    (width, height, mode) =
                        settled(across, down, most_down, column_blocked, row_blocked, corner_blocked);
                    break;
                }
                (width, height, mode) = (across.min(most_across), (down + 1).min(most_down), 2);
                break;
            }
            across += 1;
            if row_blocked {
                (width, height, mode) = (across.min(most_across), down.min(most_down), 1);
                break;
            }
            down += 1;
            if across > most_across {
                most_down = most_down.min(down);
                (width, height, mode) = (most_across, most_down, 0);
                break;
            }
        }
    }
    if mode == 1 {
        let mut failed = false;
        while width < height * 2 && width <= most_across && !failed {
            let at = place + width;
            if up && value(ids, at - row) != value(ids, at - row + 1) {
                break;
            }
            failed = (0..height).any(|step| !same(at + step * row));
            if !failed {
                width += 1;
            }
        }
        width = width.min(most_across);
    } else if mode == 2 {
        let mut failed = false;
        while height < width * 2 && height <= most_down && !failed {
            let at = place + height * row;
            let left_differs = left && value(ids, at - 1) != value(ids, at - 1 - row);
            if left_differs || value(ids, at + width) != value(ids, at + width - row) {
                break;
            }
            failed = (0..width).any(|step| !same(at + step));
            if !failed {
                height += 1;
            }
        }
        height = height.min(most_down);
    }
    if (width, height) == (2, 1) || (width, height) == (1, 2) { (1, 1) } else { (width, height) }
}
