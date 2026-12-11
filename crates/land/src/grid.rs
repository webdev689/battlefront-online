//! The ground's grid as it changes (`land.js`'s `occupy`, `vacate`, `reKind`, `shieldCover`, `groundChanged`), and
//! what is worked out from it and kept until it changes: each mask's rooms (`rooms`), how far each cell is from the
//! edge of its room (`openness`), and whether a need may walk straight between two places (`clear`).
//!
//! The reference mends what it keeps round the cells that changed (`mendGround`); the port works it out again, which
//! gives the same, as the comparison checks.

use std::cell::RefCell;
use std::collections::BTreeMap;

use js::{hypot, max, min, round};
use maps::CELL;
use xml::terrain;

use crate::rooms::width;
use crate::types::pass_bits;
use crate::world::{Ground, LandWorld};

/// The most cells of openness counted (`OPEN_CAP`).
pub const OPEN_CAP: u8 = 24;

/// What the ground's grid gives, kept until it changes: rooms by mask, openness by mask and width.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    rooms: BTreeMap<u32, Vec<u8>>,
    openness: BTreeMap<(u32, u8), Vec<u8>>,
}

/// What a shield's dome covers of the ground (`dome`'s `r` and `cover`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dome {
    pub radius: f64,
    /// The cells it covers while it is up, by the number its owner holds them by.
    pub cover: Option<(u32, Vec<usize>)>,
}

/// Each cell's room for a mask, worked out whole.
fn work_out_rooms(size: usize, kinds: &[u16], open: &[u8], mask: u32) -> Vec<u8> {
    let mut room: Vec<u8> = (0..size * size)
        .map(|cell| {
            let kind = u32::from(kinds[cell]);
            if open[cell] != 0 && kind != 0 && kind & !mask == 0 { 3 } else { 0 }
        })
        .collect();
    for level in 1..=2u8 {
        for y in 0..size {
            for x in 0..size {
                if room[y * size + x] != 3 {
                    continue;
                }
                let near = (y.saturating_sub(1)..=(y + 1).min(size - 1)).any(|near_y| {
                    (x.saturating_sub(1)..=(x + 1).min(size - 1))
                        .any(|near_x| room[near_y * size + near_x] == level - 1)
                });
                if near {
                    room[y * size + x] = level;
                }
            }
        }
    }
    room
}

/// How many cells each cell is from the nearest without room for a width, by its eight neighbours, `OPEN_CAP` at
/// most and 0 where it has none (`openness`): a pass down and one back up. The map's edge counts as without room.
fn work_out_openness(size: usize, room: &[u8], wide: u8) -> Vec<u8> {
    let mut far = vec![0u8; size * size];
    let at = |far: &[u8], x: usize, y: usize| far[y * size + x];
    for y in 0..size {
        for x in 0..size {
            if room[y * size + x] < wide {
                continue;
            }
            let mut least = if x > 0 { at(&far, x - 1, y) } else { 0 };
            if y > 0 {
                let before = if x > 0 { at(&far, x - 1, y - 1) } else { 0 };
                let after = if x < size - 1 { at(&far, x + 1, y - 1) } else { 0 };
                least = least.min(before).min(at(&far, x, y - 1)).min(after);
            } else {
                least = 0;
            }
            far[y * size + x] = (least + 1).min(OPEN_CAP);
        }
    }
    for y in (0..size).rev() {
        for x in (0..size).rev() {
            if far[y * size + x] == 0 {
                continue;
            }
            let mut least = if x < size - 1 { at(&far, x + 1, y) } else { 0 };
            if y < size - 1 {
                let before = if x > 0 { at(&far, x - 1, y + 1) } else { 0 };
                let after = if x < size - 1 { at(&far, x + 1, y + 1) } else { 0 };
                least = least.min(before).min(at(&far, x, y + 1)).min(after);
            } else {
                least = 0;
            }
            if least + 1 < far[y * size + x] {
                far[y * size + x] = least + 1;
            }
        }
    }
    far
}

impl Ground {
    /// Reads a mask's rooms, working them out where the ground changed since.
    pub(crate) fn with_rooms<R>(&self, mask: u32, read: impl FnOnce(&[u8]) -> R) -> R {
        let mut kept = self.kept.borrow_mut();
        let room = kept.rooms.entry(mask).or_insert_with(|| work_out_rooms(self.size, &self.kind, &self.open, mask));
        read(room)
    }

    /// Reads a mask's openness for a width.
    pub(crate) fn with_openness<R>(&self, mask: u32, wide: u8, read: impl FnOnce(&[u8], &[u8]) -> R) -> R {
        let mut kept = self.kept.borrow_mut();
        let Kept { rooms, openness } = &mut *kept;
        let room = rooms.entry(mask).or_insert_with(|| work_out_rooms(self.size, &self.kind, &self.open, mask));
        let far = openness.entry((mask, wide)).or_insert_with(|| work_out_openness(self.size, room, wide));
        read(room, far)
    }

    /// A cell's kinds of ground again, from the map's and what occupies it, clear dropped where it has others
    /// (`reKind`).
    fn re_kind(&mut self, cell: usize) {
        let mut kind = self.base_kind[cell];
        for &(_, bits) in self.occupied.get(&cell).map_or(&[][..], Vec::as_slice) {
            kind |= bits;
        }
        let others = kind & !(terrain::CLEAR as u16);
        self.kind[cell] = if others != 0 { others } else { kind };
    }

    /// The ground changed: what was worked out from it is worked out again (`groundChanged`).
    pub fn changed(&mut self) {
        self.version += 1;
        self.kept = RefCell::new(Kept::default());
    }

    /// Cells occupied by an owner, with kinds of ground (`occupy`).
    pub fn occupy(&mut self, owner: u32, cells: &[usize], bits: u16) {
        for &cell in cells {
            self.occupied.entry(cell).or_default().push((owner, bits));
            self.re_kind(cell);
        }
    }

    /// An owner's cells left, the ground changed (`vacate`).
    pub fn vacate(&mut self, owner: u32, cells: &[usize]) {
        if cells.is_empty() {
            return;
        }
        for &cell in cells {
            let Some(list) = self.occupied.get_mut(&cell) else { continue };
            list.retain(|&(holder, _)| holder != owner);
            if list.is_empty() {
                self.occupied.remove(&cell);
            }
            self.re_kind(cell);
        }
        self.changed();
    }
}

impl LandWorld {
    /// How far each cell is from the edge of a need's room for its width (`openness`).
    #[must_use]
    pub fn openness(&self, need: u32, wide: u8) -> Vec<u8> {
        self.ground.with_openness(self.mask_of(need).unwrap_or(0), wide, |_, far| far.to_vec())
    }

    /// Whether a need may walk straight from one place to another (`clear`): every cell on the line, by half cells,
    /// has room, no step cuts a corner without room, and where a cell is far from any edge the line skips ahead.
    #[must_use]
    pub fn clear(&self, from: [f64; 2], to: [f64; 2], need: u32) -> bool {
        let [ax, ay] = from;
        let [bx, by] = to;
        let distance = hypot(&[bx - ax, by - ay]);
        let steps = (distance / (CELL * 0.5)).ceil();
        let (size, wide) = (self.ground.size, width(need));
        let per = if steps != 0.0 { distance / steps } else { 0.0 };
        self.ground.with_openness(self.mask_of(need).unwrap_or(0), wide, |room, far| {
            let on_grid =
                |column: f64, row: f64| column >= 0.0 && row >= 0.0 && column < size as f64 && row < size as f64;
            let cell = |column: f64, row: f64| row as usize * size + column as usize;
            let (mut last_x, mut last_y) = (-1.0, -1.0);
            let mut step = 0.0;
            while step <= steps {
                let share = if steps != 0.0 { step / steps } else { 0.0 };
                let column = round((ax + (bx - ax) * share) / CELL);
                let row = round((ay + (by - ay) * share) / CELL);
                if !(on_grid(column, row) && room[cell(column, row)] >= wide) {
                    return false;
                }
                if last_x >= 0.0
                    && column != last_x
                    && row != last_y
                    && (room[cell(column, last_y)] < wide || room[cell(last_x, row)] < wide)
                {
                    return false;
                }
                let reach = far[cell(column, row)];
                let skip =
                    if reach > 2 && per > 0.0 { (((f64::from(reach) - 2.01) * CELL) / per).floor() } else { 0.0 };
                if skip > 1.0 {
                    step += skip;
                    last_x = -1.0;
                } else {
                    step += 1.0;
                    (last_x, last_y) = (column, row);
                }
            }
            true
        })
    }

    /// A shield's dome put up or taken down over the ground (`shieldCover`): up, it occupies the cells whose corners
    /// are within its radius with the kinds of ground its type's secondary passability names, by its owner's number.
    pub fn shield_cover(&mut self, dome: &mut Dome, owner: u32, centre: [f64; 2], passability: &str, on: bool) {
        if dome.cover.is_some() == on {
            return;
        }
        if !on {
            if let Some((owner, cells)) = dome.cover.take() {
                self.ground.vacate(owner, &cells);
            }
            return;
        }
        let bits = pass_bits(passability);
        let mut cells = Vec::new();
        if bits != 0 {
            let (size, radius) = (self.ground.size as f64, dome.radius);
            let [x, y] = centre;
            let first_x = max(0.0, ((x - radius) / CELL).ceil());
            let last_x = min(size - 1.0, ((x + radius) / CELL).floor());
            let first_y = max(0.0, ((y - radius) / CELL).ceil());
            let last_y = min(size - 1.0, ((y + radius) / CELL).floor());
            let mut row = first_y;
            while row <= last_y {
                let mut column = first_x;
                while column <= last_x {
                    let (across, along) = (column * CELL - x, row * CELL - y);
                    if across * across + along * along <= radius * radius {
                        cells.push(row as usize * self.ground.size + column as usize);
                    }
                    column += 1.0;
                }
                row += 1.0;
            }
            self.ground.occupy(owner, &cells, bits as u16);
            if !cells.is_empty() {
                self.ground.changed();
            }
        }
        dome.cover = Some((owner, cells));
    }
}
