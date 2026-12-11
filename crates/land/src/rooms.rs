//! The room units have on the ground (`land.js`'s `rooms`, `maskOf`, `needOf`, `isOpen`, `nearestOpen`): what a need
//! may walk on, and how far each cell of it is from the edge of what it may.
//!
//! A need is a width in its two low bits (1 for a soldier or small vehicle, 2 for a big one) and, above them, the
//! number of a movement class's mask the world has met (`masks`), 0 for the width's own.

use std::collections::BTreeSet;

use js::round;
use maps::CELL;
use xml::terrain;

use crate::world::LandWorld;

/// The width a need asks for.
const fn width(need: u32) -> u8 {
    (need & 3) as u8
}

impl LandWorld {
    fn movement_class(&self, name: &str) -> Option<u32> {
        self.tables.as_ref().and_then(|tables| tables.moves.get(name).copied())
    }

    /// The kinds of ground a need may walk on (`maskOf`): its class's mask, none for a class the world has not met;
    /// else the tracked class's for a wide need and the infantry's for a narrow one, each with a default where the
    /// tables give none.
    #[must_use]
    pub fn mask_of(&self, need: u32) -> Option<u32> {
        let class = (need >> 2) as usize;
        if class != 0 {
            return self.ground.masks.get(class).copied();
        }
        Some(if width(need) > 1 {
            self.movement_class("TRACKED").unwrap_or(terrain::CLEAR | terrain::SHIELD)
        } else {
            self.movement_class("INFANTRY").unwrap_or(terrain::CLEAR | terrain::SHIELD | terrain::INFANTRY_ONLY)
        })
    }

    /// The need of a movement class for a width (`needOf`): the width alone where the class has no mask or the
    /// width's own; else the width and the class's mask's number, the world taking a mask it has not met.
    pub fn need_of(&mut self, movement_class: &str, room: u32) -> u32 {
        let Some(mask) = self.movement_class(&movement_class.to_ascii_uppercase()).filter(|&mask| mask != 0) else {
            return room;
        };
        if Some(mask) == self.mask_of(room) {
            return room;
        }
        let masks = &mut self.ground.masks;
        let found = masks.iter().position(|&known| known == mask).filter(|&at| at >= 1);
        let class = found.unwrap_or_else(|| {
            masks.push(mask);
            masks.len() - 1
        });
        room + class as u32 * 4
    }

    /// Each cell's room for a need (`rooms`): 0 where it may not stand, else 1 at the edge of where it may, 2 a cell
    /// in and 3 beyond. Worked out each time; the reference keeps it until the ground changes.
    #[must_use]
    pub fn rooms(&self, need: u32) -> Vec<u8> {
        // A mask of none keeps every cell out, as one of 0 does.
        let mask = self.mask_of(need).unwrap_or(0);
        let (size, kinds, open) = (self.ground.size, &self.ground.kind, &self.ground.open);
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

    /// The cell of a place, where it is on the grid.
    fn cell_at(&self, x: f64, y: f64) -> Option<usize> {
        let (column, row) = (round(x / CELL), round(y / CELL));
        let size = self.ground.size as f64;
        (column >= 0.0 && row >= 0.0 && column < size && row < size)
            .then(|| row as usize * self.ground.size + column as usize)
    }

    /// Whether a need has room at a place (`isOpen`).
    #[must_use]
    pub fn is_open(&self, x: f64, y: f64, need: u32) -> bool {
        self.cell_at(x, y).is_some_and(|cell| self.rooms(need)[cell] >= width(need))
    }

    /// The nearest cell's corner where a need has room and that is not taken (`nearestOpen`): ring by ring out to 39
    /// cells, each ring row by row; none past that.
    #[must_use]
    pub fn nearest_open(&self, x: f64, y: f64, need: u32, taken: Option<&BTreeSet<i64>>) -> Option<[f64; 2]> {
        let (centre_x, centre_y) = (round(x / CELL), round(y / CELL));
        let size = self.ground.size as f64;
        let room = self.rooms(need);
        let wide = width(need);
        for ring in 0..40i32 {
            for step_y in -ring..=ring {
                let edge = step_y == -ring || step_y == ring;
                let mut step_x = -ring;
                while step_x <= ring {
                    let (column, row) = (centre_x + f64::from(step_x), centre_y + f64::from(step_y));
                    if column >= 0.0 && row >= 0.0 && column < size && row < size {
                        let cell = row as usize * self.ground.size + column as usize;
                        if room[cell] >= wide && !taken.is_some_and(|taken| taken.contains(&(cell as i64))) {
                            return Some([column * CELL, row * CELL]);
                        }
                    }
                    step_x = if edge || step_x == ring { step_x + 1 } else { ring };
                }
            }
        }
        None
    }
}
