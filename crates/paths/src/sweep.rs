//! What a ship's step runs into, from the reference's `sweep` and `sweepIndexed` in `pathcore.js`: still ships,
//! hazardous fields and moving ships, as bits.

use crate::gather::{BUCKET_TIME, Gathered, MOVING_CELL, SAMPLE_TIME};
use crate::geometry::{Extent, Sweep, length, touch};
use crate::path_core::{PathCore, sees};
use crate::scene::{Ship, Span, cell_count, span_of};
use libm::{cos, sin};

/// A moving ship, a still ship or structure, and a hazardous field, as the bits of what a step runs into.
pub const MOVING: u8 = 1;
pub const STILL: u8 = 2;
pub const FIELD: u8 = 4;
/// A step whose box covers more still cells than this looks at each still ship's own cells instead.
const MOST_QUERY_CELLS: f64 = 1024.0;

/// A ship's step: from where to where, and from when to when, in seconds from the scene's time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leg {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub start: f64,
    pub end: f64,
}

/// What a step is checked against. Outside a search, the still ships by their cells, the fields given (every hazard
/// to the ship where none are) and every moving ship's track; inside one, what it gathered for that ship.
#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    Plain(Option<&'a [usize]>),
    Gathered(&'a Gathered),
}

/// A share of a step held between 0 and 1, as the reference holds it: not a number stays one, and -0 stays -0.
fn clamp_share(share: f64) -> f64 {
    share.clamp(0.0, 1.0)
}

fn overlaps(first: Span, second: Span) -> bool {
    first[0] <= first[1]
        && first[2] <= first[3]
        && second[0] <= second[1]
        && second[2] <= second[3]
        && first[0] <= second[1]
        && second[0] <= first[1]
        && first[2] <= second[3]
        && second[2] <= first[3]
}

/// Where a still thing stands, as an outline that does not move.
fn standing(extent: Extent, facing: [f64; 2], x: f64, y: f64) -> Sweep {
    Sweep { extent, facing, from: [x, y], to: [x, y] }
}

impl PathCore {
    /// What a ship's step runs into, as bits of `MOVING`, `STILL` and `FIELD`; with `still_only`, no moving ship is
    /// looked at (`sweep`). The ship's outline faces along the step, or the way it heads where the step is too short.
    pub fn sweep(&self, ship: &Ship, leg: &Leg, still_only: bool, scope: Scope) -> u8 {
        let [ax, ay] = leg.from;
        let [bx, by] = leg.to;
        let step_length = length(bx - ax, by - ay);
        let facing = if step_length > 1e-3 {
            [(bx - ax) / step_length, (by - ay) / step_length]
        } else {
            [cos(ship.heading), sin(ship.heading)]
        };
        let mover = Sweep { extent: ship.extent, facing, from: leg.from, to: leg.to };
        let still_mover = Sweep { extent: self.still_extent(&ship.extent), ..mover };
        let pad = js::max(mover.extent.radius, still_mover.extent.radius);
        let low = [js::min(ax, bx) - pad, js::min(ay, by) - pad];
        let high = [js::max(ax, bx) + pad, js::max(ay, by) + pad];
        if let Scope::Gathered(gathered) = scope
            && gathered.ship == ship.id
        {
            let bits = Self::gathered_still(gathered, &mover, &still_mover);
            return if still_only { bits } else { bits | self.sweep_indexed(gathered, &mover, leg, low, high) };
        }
        let avoided = match scope {
            Scope::Plain(avoided) => avoided,
            Scope::Gathered(_) => None,
        };
        let mut bits = 0;
        if span_of(low, high).is_some_and(|span| self.still_touched(ship, &still_mover, span)) {
            bits |= STILL;
        }
        if self.field_touched(ship, &mover, avoided) {
            bits |= FIELD;
        }
        if still_only {
            return bits;
        }
        bits | self.track_touched(ship, &mover, leg, low, high)
    }

    /// The gathered still ships, then fields, each first by the gap between centres; a still ship ends the look.
    fn gathered_still(gathered: &Gathered, mover: &Sweep, still_mover: &Sweep) -> u8 {
        let mut bits = 0;
        let [ax, ay] = mover.from;
        let [bx, by] = mover.to;
        for candidate in &gathered.still {
            let (sweep, bit) = if candidate.field { (mover, FIELD) } else { (still_mover, STILL) };
            let around = sweep.extent.radius + candidate.extent.radius;
            let (from_x, from_y, way_x, way_y) = (ax - candidate.x, ay - candidate.y, bx - ax, by - ay);
            let way_squared = way_x * way_x + way_y * way_y;
            let share =
                clamp_share(if way_squared > 1e-9 { -(from_x * way_x + from_y * way_y) / way_squared } else { 0.0 });
            let (near_x, near_y) = (from_x + way_x * share, from_y + way_y * share);
            if near_x * near_x + near_y * near_y > around * around {
                continue;
            }
            if touch(sweep, &standing(candidate.extent, candidate.facing, candidate.x, candidate.y)) {
                bits |= bit;
            }
            if bits & STILL != 0 {
                break;
            }
        }
        bits
    }

    /// Whether a still ship the ship sees, filed in a cell of the step's box, meets its outline.
    fn still_touched(&self, ship: &Ship, still_mover: &Sweep, span: Span) -> bool {
        let touches = |index: usize| {
            let still = &self.scene.still[index];
            sees(ship, still) && touch(still_mover, &standing(still.extent, still.facing, still.x, still.y))
        };
        if cell_count(span) > MOST_QUERY_CELLS {
            return self.scene.still.iter().enumerate().any(|(index, still)| {
                let reach = still.extent.radius;
                span_of([still.x - reach, still.y - reach], [still.x + reach, still.y + reach])
                    .is_some_and(|own| overlaps(own, span) && touches(index))
            });
        }
        for column in span[0]..=span[1] {
            for row in span[2]..=span[3] {
                if self.cells.filed(column, row).iter().any(|&index| touches(index)) {
                    return true;
                }
            }
        }
        self.cells.apart.iter().any(|&(index, own)| overlaps(own, span) && touches(index))
    }

    /// Whether a field the ship avoids meets its outline, each first by its centre's distance from the step.
    fn field_touched(&self, ship: &Ship, mover: &Sweep, avoided: Option<&[usize]>) -> bool {
        let hazards;
        let fields = match avoided {
            Some(avoided) => avoided,
            None => {
                hazards = self.hazards_for(ship);
                &hazards
            }
        };
        let [ax, ay] = mover.from;
        let (way_x, way_y) = (mover.to[0] - ax, mover.to[1] - ay);
        let way_squared = way_x * way_x + way_y * way_y;
        let ship_reach = js::max(mover.extent.long, mover.extent.wide);
        fields.iter().any(|&index| {
            let field = &self.scene.fields[index];
            let (to_x, to_y) = (field.x - ax, field.y - ay);
            let along = clamp_share(if way_squared > 1e-9 { (to_x * way_x + to_y * way_y) / way_squared } else { 0.0 });
            let (off_x, off_y) = (to_x - way_x * along, to_y - way_y * along);
            let clear = field.radius + ship_reach + 1e-6;
            if off_x * off_x + off_y * off_y > clear * clear {
                return false;
            }
            let extent = Extent { long: field.radius, wide: field.radius, radius: field.radius };
            touch(mover, &standing(extent, [1.0, 0.0], field.x, field.y))
        })
    }

    /// Whether a moving ship in every layer the ship is in, whose track's box meets the step's, meets its outline
    /// over the step, each first by the least gap between their centres.
    fn track_touched(&self, ship: &Ship, mover: &Sweep, leg: &Leg, low: [f64; 2], high: [f64; 2]) -> u8 {
        let now = self.scene.time;
        let [ax, ay] = mover.from;
        let [bx, by] = mover.to;
        for track in &self.scene.tracks {
            if track.id == ship.id || track.layer & ship.layer != ship.layer {
                continue;
            }
            if track.high[0] < low[0] || track.low[0] > high[0] || track.high[1] < low[1] || track.low[1] > high[1] {
                continue;
            }
            let start = track.place_at(now + leg.start);
            let end = track.place_at(now + leg.end);
            let (from_x, from_y) = (ax - start.x, ay - start.y);
            let (way_x, way_y) = (bx - end.x - from_x, by - end.y - from_y);
            let way_squared = way_x * way_x + way_y * way_y;
            let share =
                clamp_share(if way_squared > 1e-9 { -(from_x * way_x + from_y * way_y) / way_squared } else { 0.0 });
            let (near_x, near_y) = (from_x + way_x * share, from_y + way_y * share);
            let around = mover.extent.radius + track.extent.radius;
            if near_x * near_x + near_y * near_y > around * around {
                continue;
            }
            let other =
                Sweep { extent: track.extent, facing: end.facing, from: [start.x, start.y], to: [end.x, end.y] };
            if touch(mover, &other) {
                return MOVING;
            }
        }
        0
    }

    /// Whether a gathered moving ship meets the ship's outline over the step: those filed in the step's time buckets
    /// and cells, each once, at its places between samples (`sweepIndexed`).
    fn sweep_indexed(&self, gathered: &Gathered, mover: &Sweep, leg: &Leg, low: [f64; 2], high: [f64; 2]) -> u8 {
        let run = gathered.run.get() + 1;
        gathered.run.set(run);
        let [min_x, min_y] = self.scene.min;
        let first_bucket = js::max(0.0, (leg.start / BUCKET_TIME).floor());
        let last_bucket = js::min(gathered.buckets - 1.0, (leg.end / BUCKET_TIME).floor());
        let first_column = js::max(0.0, ((low[0] - min_x) / MOVING_CELL).floor() + 1.0);
        let last_column = js::min(gathered.columns - 1.0, ((high[0] - min_x) / MOVING_CELL).floor() + 1.0);
        let first_row = js::max(0.0, ((low[1] - min_y) / MOVING_CELL).floor() + 1.0);
        let last_row = js::min(gathered.rows - 1.0, ((high[1] - min_y) / MOVING_CELL).floor() + 1.0);
        if !(first_bucket <= last_bucket && first_column <= last_column && first_row <= last_row) {
            return 0;
        }
        let samples = gathered.samples as f64;
        let start_sample = js::min(samples - 1.0, leg.start / SAMPLE_TIME);
        let end_sample = js::min(samples - 1.0, leg.end / SAMPLE_TIME);
        let (start_whole, end_whole) = (start_sample.floor(), end_sample.floor());
        let (start_share, end_share) = (start_sample - start_whole, end_sample - end_whole);
        let read = |values: &[f32], at: f64| {
            if at >= 0.0 && at < values.len() as f64 { f64::from(values[at as usize]) } else { f64::NAN }
        };
        let between = |values: &[f32], first: f64, whole: f64, share: f64| {
            let next = if whole < samples - 1.0 { first + 1.0 } else { first };
            read(values, first) + (read(values, next) - read(values, first)) * share
        };
        let [ax, ay] = mover.from;
        let [bx, by] = mover.to;
        let (width, height) = (gathered.columns as usize, gathered.rows as usize);
        for bucket in first_bucket as usize..=last_bucket as usize {
            for row in first_row as usize..=last_row as usize {
                for column in first_column as usize..=last_column as usize {
                    let cell = (bucket * height + row) * width + column;
                    for &candidate in &gathered.list[gathered.head[cell]..gathered.head[cell + 1]] {
                        if gathered.stamps[candidate].get() == run {
                            continue;
                        }
                        gathered.stamps[candidate].set(run);
                        let base = (candidate * gathered.samples) as f64;
                        let (first, last) = (base + start_whole, base + end_whole);
                        let start_x = between(&gathered.x, first, start_whole, start_share);
                        let start_y = between(&gathered.y, first, start_whole, start_share);
                        let end_x = between(&gathered.x, last, end_whole, end_share);
                        let end_y = between(&gathered.y, last, end_whole, end_share);
                        let (from_x, from_y) = (ax - start_x, ay - start_y);
                        let (way_x, way_y) = (bx - end_x - from_x, by - end_y - from_y);
                        let way_squared = way_x * way_x + way_y * way_y;
                        let share = clamp_share(if way_squared > 1e-9 {
                            -(from_x * way_x + from_y * way_y) / way_squared
                        } else {
                            0.0
                        });
                        let track = &self.scene.tracks[gathered.tracks[candidate]];
                        let around = mover.extent.radius + track.extent.radius;
                        let (near_x, near_y) = (from_x + way_x * share, from_y + way_y * share);
                        if near_x * near_x + near_y * near_y > around * around {
                            continue;
                        }
                        let facing = [read(&gathered.facing_x, last), read(&gathered.facing_y, last)];
                        let other =
                            Sweep { extent: track.extent, facing, from: [start_x, start_y], to: [end_x, end_y] };
                        if touch(mover, &other) {
                            return MOVING;
                        }
                    }
                }
            }
        }
        0
    }
}
