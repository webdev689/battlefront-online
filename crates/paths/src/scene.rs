//! The scene a space search looks through, as the reference's route thread is sent it (`pathfind.js`'s `snapshot`,
//! filed as `pathworker.js`'s `world` files it), the search's constants (`pathfind.js`'s `K`), and where a moving ship
//! is at a time (`pathcore.js`'s `at`).

use crate::geometry::{Extent, length};
use std::collections::HashMap;

/// Still ships are filed in square cells of this side (`SCELL`).
pub const STILL_CELL: f64 = 512.0;
/// A still ship filed over more cells than this is kept apart, and looked at wherever its cells would be.
const MOST_CELLS: f64 = 4096.0;

/// The space search's constants, as `pathfind.js` reads them from the game's (its `K`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Constants {
    pub max_expansions: f64,
    pub coefficient: f64,
    pub min_obstacle: f64,
    pub expansion_distance: f64,
    pub rotations: f64,
    pub tries: f64,
    pub expansion_growth: f64,
    pub rotation_increment: f64,
    pub forward_increment: f64,
    pub occupation: f64,
    pub static_bonus: f64,
    pub wait_cost: f64,
    pub wait_distance: f64,
    pub slow: f64,
    pub cutoff: f64,
    pub off_map: f64,
    pub horizon: f64,
    pub align: f64,
    pub match_face: f64,
    pub penalty_180: f64,
}

/// An asteroid, ion or nebula field: a hazard to ships it can harm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Field {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub asteroid: bool,
    pub ion: bool,
    pub nebula: bool,
}

/// A structure, or a ship all but standing: where it is, the way it faces as a unit vector, its extent, its space
/// layers and whether it is a structure, which every ship steers round whatever its layer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Still {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub facing: [f64; 2],
    pub extent: Extent,
    pub layer: u32,
    pub structure: bool,
}

/// A point a moving ship is expected at, and when.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackPoint {
    pub time: f64,
    pub x: f64,
    pub y: f64,
}

/// A moving ship's expected course: from where it is now through its route's points, the box its course and extent
/// cover, and the way it heads now as a unit vector.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub id: u64,
    pub extent: Extent,
    pub layer: u32,
    pub points: Vec<TrackPoint>,
    pub low: [f64; 2],
    pub high: [f64; 2],
    pub heading: [f64; 2],
}

/// Where a moving ship is at a time, and the way it faces as a unit vector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub facing: [f64; 2],
}

/// The ship a search is for: whether asteroids harm it and it has shields, and the kinds of field its order lets it
/// fly through (`through`: 4 asteroids, 8 ion storms, 16 nebulae), as the battle thread reads them (`hazardous`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ship {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub speed: f64,
    pub max_speed: f64,
    pub turn_rate: f64,
    pub acceleration: f64,
    pub radius: f64,
    pub layer: u32,
    pub extent: Extent,
    pub asteroid_damage: bool,
    pub shielded: bool,
    pub through: u32,
}

/// The battle as the search sees it: its time, the map's corners, the fields, the still ships and the moving ships.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub time: f64,
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub fields: Vec<Field>,
    pub still: Vec<Still>,
    pub tracks: Vec<Track>,
}

/// The cells a still ship is filed over: first and last column, first and last row.
pub(crate) type Span = [i64; 4];

/// Still ships by the cells their extent covers. Each is filed in every cell, or, over too many, kept apart with its
/// span; a span not finite files it nowhere.
#[derive(Clone, Debug, Default)]
pub(crate) struct StillCells {
    cells: HashMap<[i64; 2], Vec<usize>>,
    pub(crate) apart: Vec<(usize, Span)>,
}

/// The cells a stretch from `low` to `high` covers, or none where it is not finite.
pub(crate) fn span_of(low: [f64; 2], high: [f64; 2]) -> Option<Span> {
    let cells = [low[0], high[0], low[1], high[1]].map(|coordinate| (coordinate / STILL_CELL).floor());
    cells.iter().all(|cell| cell.is_finite()).then(|| cells.map(|cell| cell as i64))
}

/// How many cells a span covers, counted as a float: a span's ends, held to `i64` from cells too far out for it, can
/// be as far apart as `i64` reaches.
pub(crate) fn cell_count(span: Span) -> f64 {
    let across = |low: i64, high: i64| js::max(0.0, high as f64 - low as f64 + 1.0);
    across(span[0], span[1]) * across(span[2], span[3])
}

impl StillCells {
    pub(crate) fn file(still: &[Still]) -> Self {
        let mut filed = Self::default();
        for (index, entry) in still.iter().enumerate() {
            let reach = entry.extent.radius;
            let Some(span) = span_of([entry.x - reach, entry.y - reach], [entry.x + reach, entry.y + reach]) else {
                continue;
            };
            if cell_count(span) > MOST_CELLS {
                filed.apart.push((index, span));
                continue;
            }
            for column in span[0]..=span[1] {
                for row in span[2]..=span[3] {
                    filed.cells.entry([column, row]).or_default().push(index);
                }
            }
        }
        filed
    }

    pub(crate) fn filed(&self, column: i64, row: i64) -> &[usize] {
        self.cells.get(&[column, row]).map_or(&[], Vec::as_slice)
    }
}

/// The reference's `value || fallback` for a number: the fallback where the value is 0 or not a number.
pub(crate) fn or(value: f64, fallback: f64) -> f64 {
    if value == 0.0 || value.is_nan() { fallback } else { value }
}

impl Track {
    /// Where the ship is at `time`, along its course between the points either side, or at its last; it faces along
    /// the stretch it is on where that is longer than 1, else the way it heads now (`at`).
    pub fn place_at(&self, time: f64) -> Place {
        let points = &self.points;
        let mut index = 0;
        if points.len() > 2 {
            while index < points.len() - 1 && points[index + 1].time < time {
                index += 1;
            }
        } else if points.len() == 2 && points[1].time < time {
            index = 1;
        }
        if index + 1 >= points.len() {
            let Some(last) = points.last() else {
                return Place { x: f64::NAN, y: f64::NAN, facing: self.heading };
            };
            let mut place = Place { x: last.x, y: last.y, facing: self.heading };
            if let [.., before, last] = points.as_slice() {
                let way_x = last.x - before.x;
                let way_y = last.y - before.y;
                let distance = length(way_x, way_y);
                if distance > 1.0 {
                    place.facing = [way_x / distance, way_y / distance];
                }
            }
            return place;
        }
        let [from, to] = [points[index], points[index + 1]];
        let share = js::max(0.0, js::min(1.0, (time - from.time) / js::max(1e-6, to.time - from.time)));
        let way_x = to.x - from.x;
        let way_y = to.y - from.y;
        let distance = length(way_x, way_y);
        let facing = if distance > 1.0 { [way_x / distance, way_y / distance] } else { self.heading };
        Place { x: from.x + way_x * share, y: from.y + way_y * share, facing }
    }
}
