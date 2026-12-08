//! What a search gathers before it looks, from the start of the reference's `findOnce`, with its `index` and
//! `samples`: the moving ships it could meet, their places every half second, filed by map cell and time, and the
//! still ships and fields it steers round.

use crate::geometry::{Extent, length};
use crate::path_core::{PathCore, sees};
use crate::scene::{Ship, or};
use core::cell::Cell;

/// Moving ships' places are sampled this often (`TS`), filed in time buckets this long (`TB`) and map cells this
/// wide (`TCELL`).
pub(crate) const SAMPLE_TIME: f64 = 0.5;
pub(crate) const BUCKET_TIME: f64 = 4.0;
pub(crate) const MOVING_CELL: f64 = 800.0;
/// An index of more cells than this is not made, and the search sees no moving ship; the reference makes it however
/// large, or fails.
const MOST_INDEX_CELLS: f64 = 16_777_216.0;

/// A still ship or an avoided field, as a search steers round it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Candidate {
    pub(crate) field: bool,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) facing: [f64; 2],
    pub(crate) extent: Extent,
}

/// What a search for one ship gathered: the still ships and fields, then the tracks it could meet with their places
/// as 32-bit numbers, sample by sample, filed by time bucket, row and column of the map with a cell's margin round it.
#[derive(Clone, Debug, Default)]
pub struct Gathered {
    pub(crate) ship: u64,
    pub(crate) still: Vec<Candidate>,
    pub(crate) tracks: Vec<usize>,
    pub(crate) samples: usize,
    pub(crate) x: Vec<f32>,
    pub(crate) y: Vec<f32>,
    pub(crate) facing_x: Vec<f32>,
    pub(crate) facing_y: Vec<f32>,
    pub(crate) columns: f64,
    pub(crate) rows: f64,
    pub(crate) buckets: f64,
    pub(crate) head: Vec<usize>,
    pub(crate) list: Vec<usize>,
    pub(crate) stamps: Vec<Cell<u64>>,
    pub(crate) run: Cell<u64>,
}

/// A cell bound as the reference keeps it in 32 bits: not a number, and the infinities, as 0. Bounds beyond 32 bits
/// are kept whole, where the reference's wrap round.
fn bound(cell: f64) -> i64 {
    if cell.is_finite() { cell as i64 } else { 0 }
}

impl PathCore {
    /// Gathers for a ship's search toward a goal, with the fields it avoids: the still ships it sees but those it or
    /// the goal is inside, the start's reach widened by `loose`; then the tracks of moving ships in all its layers,
    /// indexed for as long as it might take, from 30 seconds up to the tracking horizon.
    pub fn gather(&self, ship: &Ship, goal: [f64; 2], loose: f64, avoided: &[usize]) -> Gathered {
        let speed = js::max(1.0, or(ship.max_speed, 40.0));
        let distance = length(goal[0] - ship.x, goal[1] - ship.y);
        let tracks: Vec<usize> = (0..self.scene.tracks.len())
            .filter(|&index| {
                let track = &self.scene.tracks[index];
                track.id != ship.id && track.layer & ship.layer == ship.layer
            })
            .collect();
        let horizon = js::min(self.constants.horizon, js::max(30.0, (4.0 * distance) / speed));
        let mut gathered = self.index(tracks, horizon);
        gathered.ship = ship.id;
        let reach = ship.extent.radius;
        let inside = |x: f64, y: f64, extent: &Extent| {
            let around = or(extent.radius, 0.0) + reach;
            let from_start = (x - ship.x) * (x - ship.x) + (y - ship.y) * (y - ship.y);
            from_start < (around + loose) * (around + loose)
                || (x - goal[0]) * (x - goal[0]) + (y - goal[1]) * (y - goal[1]) < around * around
        };
        for still in &self.scene.still {
            if sees(ship, still) && !inside(still.x, still.y, &still.extent) {
                let candidate =
                    Candidate { field: false, x: still.x, y: still.y, facing: still.facing, extent: still.extent };
                gathered.still.push(candidate);
            }
        }
        for &index in avoided {
            let field = &self.scene.fields[index];
            let extent = Extent { long: field.radius, wide: field.radius, radius: field.radius };
            // A field is round, so its facing never matters; the reference sweeps it facing along x.
            gathered.still.push(Candidate { field: true, x: field.x, y: field.y, facing: [1.0, 0.0], extent });
        }
        gathered
    }

    /// The tracks' places over `horizon` seconds, and each track filed, bucket by bucket, in the cells its places
    /// and reach cover (`index`).
    fn index(&self, tracks: Vec<usize>, horizon: f64) -> Gathered {
        let samples = (horizon / SAMPLE_TIME).ceil() + 1.0;
        let [min, max] = [self.scene.min, self.scene.max];
        let columns = js::max(1.0, ((max[0] - min[0]) / MOVING_CELL).ceil() + 2.0);
        let rows = js::max(1.0, ((max[1] - min[1]) / MOVING_CELL).ceil() + 2.0);
        let buckets = (horizon / BUCKET_TIME).ceil() + 1.0;
        let cells = columns * rows * buckets;
        let stamps = tracks.iter().map(|_| Cell::new(0)).collect();
        let mut gathered = Gathered { tracks, stamps, ..Gathered::default() };
        if !(samples >= 1.0 && (1.0..=MOST_INDEX_CELLS).contains(&cells)) {
            return gathered;
        }
        let count = samples as usize;
        let now = self.scene.time;
        for &index in &gathered.tracks {
            let track = &self.scene.tracks[index];
            for sample in 0..count {
                let place = track.place_at(now + sample as f64 * SAMPLE_TIME);
                gathered.x.push(place.x as f32);
                gathered.y.push(place.y as f32);
                gathered.facing_x.push(place.facing[0] as f32);
                gathered.facing_y.push(place.facing[1] as f32);
            }
        }
        let per_bucket = js::round(BUCKET_TIME / SAMPLE_TIME) as usize;
        let mut spans = Vec::new();
        for (candidate, &index) in gathered.tracks.iter().enumerate() {
            let reach = self.scene.tracks[index].extent.radius;
            for bucket in 0..buckets as usize {
                let (mut low_x, mut low_y, mut high_x, mut high_y) =
                    (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
                for sample in bucket * per_bucket..=(count - 1).min((bucket + 1) * per_bucket) {
                    let x = f64::from(gathered.x[candidate * count + sample]);
                    let y = f64::from(gathered.y[candidate * count + sample]);
                    low_x = if x < low_x { x } else { low_x };
                    high_x = if x > high_x { x } else { high_x };
                    low_y = if y < low_y { y } else { low_y };
                    high_y = if y > high_y { y } else { high_y };
                }
                let column = |coordinate: f64| ((coordinate - min[0]) / MOVING_CELL).floor() + 1.0;
                let row = |coordinate: f64| ((coordinate - min[1]) / MOVING_CELL).floor() + 1.0;
                spans.push([
                    bound(js::max(0.0, column(low_x - reach))),
                    bound(js::min(columns - 1.0, column(high_x + reach))),
                    bound(js::max(0.0, row(low_y - reach))),
                    bound(js::min(rows - 1.0, row(high_y + reach))),
                ]);
            }
        }
        let (width, height, depth) = (columns as i64, rows as i64, buckets as usize);
        let cell_of = |bucket: usize, row: i64, column: i64| ((bucket as i64 * height + row) * width + column) as usize;
        let mut head = vec![0_usize; cells as usize + 1];
        for (at, span) in spans.iter().enumerate() {
            for row in span[2]..=span[3] {
                for column in span[0]..=span[1] {
                    head[cell_of(at % depth, row, column) + 1] += 1;
                }
            }
        }
        for cell in 0..cells as usize {
            head[cell + 1] += head[cell];
        }
        let mut fill = head.clone();
        let mut list = vec![0; head[cells as usize]];
        for (at, span) in spans.iter().enumerate() {
            for row in span[2]..=span[3] {
                for column in span[0]..=span[1] {
                    let cell = cell_of(at % depth, row, column);
                    list[fill[cell]] = at / depth;
                    fill[cell] += 1;
                }
            }
        }
        Gathered { samples: count, columns, rows, buckets, head, list, ..gathered }
    }
}
