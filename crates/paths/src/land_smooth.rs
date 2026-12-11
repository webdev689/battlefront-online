//! Land routes made smooth (`landpath.js`'s `finish`, `halve`, `pull` and `cut`): points skipped where a straight way
//! past them is open, and corners cut where a shorter way round them is.

use js::hypot;

use crate::land_grid::LandPoint;
use crate::land_lines::{Asking, unit};

/// A point of a route by its place, the last for any place past the end (`at`).
fn at(points: &[LandPoint], place: usize) -> LandPoint {
    points[place.min(points.len() - 1)]
}

/// A route's length (`length`).
pub(crate) fn length(points: &[LandPoint]) -> f64 {
    points.windows(2).fold(0.0, |length, pair| length + hypot(&[pair[1].x - pair[0].x, pair[1].y - pair[0].y]))
}

/// A place a distance along a route (`along`): the leg it is on, how far along the leg, near its ends taken as them,
/// and where; past the end, on along the last leg.
#[derive(Debug, Clone, Copy)]
struct Along {
    leg: usize,
    share: f64,
    x: f64,
    y: f64,
}

fn along(points: &[LandPoint], distance: f64) -> Along {
    let mut walked = 0.0;
    for (leg, pair) in points.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        let length = hypot(&[from.x - to.x, from.y - to.y]);
        if distance <= length + walked {
            let mut share = 0.0;
            if length > 0.0 {
                let past = (distance - walked) / length;
                if past >= 0.0 {
                    share = if past <= 1.0 { past } else { 1.0 };
                }
            }
            share = if share < 0.0001 {
                0.0
            } else if share > 0.9999 {
                1.0
            } else {
                share
            };
            return Along { leg, share, x: (to.x - from.x) * share + from.x, y: (to.y - from.y) * share + from.y };
        }
        walked += length;
    }
    if points.len() == 1 {
        return Along { leg: 0, share: 0.0, x: points[0].x, y: points[0].y };
    }
    let (last, before) = (points[points.len() - 1], points[points.len() - 2]);
    let direction = unit(last.x - before.x, last.y - before.y);
    let over = distance - walked;
    Along { leg: points.len() - 1, share: 1.0, x: last.x + direction[0] * over, y: last.y + direction[1] * over }
}

/// The points from one place to another taken out, places past the end taken as the last (`erase`).
fn erase(points: &mut Vec<LandPoint>, first: usize, second: usize) {
    let count = points.len();
    if count == 0 {
        return;
    }
    let (first, second) = (first.min(count - 1), second.min(count - 1));
    let (low, high) = (first.min(second), first.max(second));
    if low != high {
        points.drain(low..high);
    }
}

fn insert(points: &mut Vec<LandPoint>, point: LandPoint, place: usize) {
    if place < points.len() {
        points.insert(place, point);
    } else {
        points.push(point);
    }
}

impl Asking<'_> {
    /// A route's points thinned, then its corners cut (`finish`).
    pub fn finish(&self, mut points: Vec<LandPoint>) -> Vec<LandPoint> {
        self.halve(&mut points);
        let whole = length(&points);
        self.cut(&mut points, 0.0, whole);
        points
    }

    /// From each point on, the points up to the farthest found by halving that a straight, roomy line reaches are
    /// taken out (`halve`).
    fn halve(&self, points: &mut Vec<LandPoint>) {
        if points.len() < 2 {
            return;
        }
        let mut place = 0;
        loop {
            let from = points[place];
            let next = place + 1;
            let (mut high, mut low) = (points.len() - 1, place);
            let mut middle = (high + place) / 2;
            let mut best = next;
            if next <= middle {
                loop {
                    if middle >= points.len() {
                        break;
                    }
                    let to = points[middle];
                    if self.line(from, to).0 && self.roomy(from, to) {
                        low = middle + 1;
                        best = middle;
                    } else {
                        if middle == 0 {
                            break;
                        }
                        high = middle - 1;
                    }
                    if high < low {
                        break;
                    }
                    middle = (high + low) / 2;
                    if middle < best {
                        break;
                    }
                }
            }
            if best < points.len() && next < best {
                points.drain(next..best);
            }
            place = next;
            if place + 1 >= points.len() {
                break;
            }
        }
    }

    /// The points kept from each to the farthest after it a wide, roomy line reaches (`pull`).
    pub fn pull(&self, points: &[LandPoint]) -> Vec<LandPoint> {
        let mut kept = Vec::new();
        let count = points.len();
        let mut place = 0;
        while place < count {
            kept.push(points[place]);
            let hop = (place + 1..count)
                .rev()
                .find(|&far| self.wide(points[place], points[far]) && self.roomy(points[place], points[far]));
            if let Some(hop) = hop {
                place = hop;
                continue;
            }
            if place == count - 1 {
                break;
            }
            place += 1;
        }
        kept
    }

    /// The stretch of a route between two distances along it made straight where a line across it is open and roomy
    /// and its ends are not too near a corner; else each of two overlapping parts of it, tried in turn (`cut`).
    pub fn cut(&self, points: &mut Vec<LandPoint>, start: f64, end: f64) {
        if !matches!(start.partial_cmp(&(end - 15.0)), Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)) {
            return;
        }
        let (first, last) = (along(points, start), along(points, end));
        if first.leg == last.leg {
            return;
        }
        let (before, after) = (at(points, first.leg), at(points, last.leg + 1));
        if first.leg + 1 == last.leg {
            let into = unit(first.x - before.x, first.y - before.y);
            let across = unit(last.x - first.x, last.y - first.y);
            let out = unit(after.x - last.x, after.y - last.y);
            if into[0] * across[0] + into[1] * across[1] > 0.9 && across[0] * out[0] + across[1] * out[1] > 0.9 {
                return;
            }
        }
        let to_first = hypot(&[first.x - before.x, first.y - before.y]);
        let from_last = hypot(&[after.x - last.x, after.y - last.y]);
        if !((to_first >= 20.0 || to_first <= 0.0) && (from_last >= 20.0 || from_last <= 0.0)) {
            return;
        }
        let (from, to) = (LandPoint::new(first.x, first.y), LandPoint::new(last.x, last.y));
        let open = (if start == 0.0 { self.line(from, to).0 } else { self.wide(from, to) }) && self.roomy(from, to);
        if !open {
            let whole = length(points);
            self.cut(points, start, (end - start) * 0.66 + start);
            let now = length(points);
            let (end, start) = ((end / whole) * now, (start / whole) * now);
            self.cut(points, (end - start) * 0.33 + start, end);
            return;
        }
        if last.share <= 0.0 {
            erase(points, first.leg + 1, last.leg);
        } else {
            erase(points, first.leg + 1, last.leg + 1);
            if last.share < 1.0 {
                insert(points, to, first.leg + 1);
            }
        }
        if first.share > 0.0 {
            insert(points, from, first.leg + 1);
        }
    }
}
