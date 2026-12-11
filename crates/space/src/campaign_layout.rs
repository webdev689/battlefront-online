//! Where a campaign's battle stands each of a side's ships about its anchor (`campaignbattle.js`'s `arrange`): supers
//! on the anchor, the first group of capital ships, else of corvettes and frigates, else of small craft, in rows; the
//! next group screening it in an arc; small craft leading farther out; and transports in rows behind.

use js::{hypot, max};
use xml::Database;

use crate::campaign_fleet::{group_size, ship_class, small_craft_order};

/// Rows of a grid of so many (`gridRows`).
fn grid_rows(count: usize) -> usize {
    match count {
        0..3 => 1,
        3..7 => 2,
        7..10 => 3,
        10..17 => 4,
        17..=25 => 5,
        _ => 6,
    }
}

/// The rows a grid's extra ships go to, by its rows and the extra (`EXTRA`).
fn extra_rows(rows: usize, extra: usize) -> Vec<usize> {
    let given: &[usize] = match (rows, extra) {
        (3, 1) => &[1],
        (3, 2) | (4, 2) => &[0, 2],
        (4, 1) | (5, 1) | (6, 1) => &[0],
        (4, 3) => &[0, 1, 2],
        (5, 2) => &[1, 3],
        (5, 3) => &[0, 2, 4],
        (5, 4) => &[0, 1, 2, 3],
        (6, 2) => &[2, 3],
        (6, 3) => &[1, 3, 5],
        (6, 4) => &[1, 2, 3, 4],
        (6, 5) => &[0, 1, 2, 3, 4],
        _ => return (0..extra).collect(),
    };
    given.to_vec()
}

/// An arc of rings (`ring`'s): where its first ship stands, the span it covers, how far each ring stands past the
/// last, by the group's size, and whether it answers the radius it counted to or the one it placed at.
struct Arc {
    first: f64,
    span: f64,
    spacing: f64,
    counted: bool,
}

struct Layout<'a> {
    database: &'a Database,
    kinds: &'a [usize],
    at: [f64; 2],
    facing: [f64; 2],
    out: Vec<(usize, f64, f64)>,
}

impl Layout<'_> {
    fn put(&mut self, unit: usize, along: f64, left: f64) {
        let ([x, y], [fx, fy]) = (self.at, self.facing);
        self.out.push((unit, x + fx * along - fy * left, y + fy * along + fx * left));
    }

    fn size(&self, list: &[usize]) -> [f64; 3] {
        let kinds: Vec<usize> = list.iter().map(|&unit| self.kinds[unit]).collect();
        group_size(self.database, &kinds)
    }

    /// Rows across the heading, the first ahead, each row of the same count as the last shifted half a place
    /// (`grid`); answers the grid's half width each way.
    fn grid(&mut self, list: &[usize], size: [f64; 3]) -> [f64; 3] {
        if list.is_empty() {
            return size;
        }
        let rows = grid_rows(list.len());
        let mut counts = vec![list.len() / rows; rows];
        let extra = list.len() - rows * counts[0];
        if extra > 0 {
            for row in if rows < 3 { (0..extra).collect() } else { extra_rows(rows, extra) } {
                counts[row] += 1;
            }
        }
        let mut y = rows as f64 * size[1] * 0.5 - size[1] * 0.5;
        let (mut next, mut previous, mut shifted) = (0, 0, false);
        for &count in &counts {
            let mut x0 = size[0] * 0.5 - (count as f64 * size[0]) / 2.0;
            if previous != 0 {
                if previous == count {
                    shifted = !shifted;
                    if shifted {
                        x0 += size[0];
                    }
                } else if shifted {
                    x0 -= size[0];
                    shifted = false;
                }
            }
            for column in 0..count {
                self.put(list[next], y, -(size[0] * column as f64 + x0));
                next += 1;
            }
            previous = count;
            y -= size[1];
        }
        let last = counts.iter().copied().max().unwrap_or(0) - 1;
        let half = if last == 0 { size[0] * 0.5 } else { last as f64 * 0.5 * size[0] };
        [half, half, size[2]]
    }

    /// Rings of an arc from a radius out (`ring`), each holding as many as its rule allows of the rest.
    fn ring(&mut self, list: &[usize], start: f64, arc: &Arc, per_ring: impl Fn(f64, f64) -> f64) -> f64 {
        let length = hypot(&self.size(list));
        let mut radius = start + length * 0.5;
        let first_radius = radius;
        let (mut left, mut counts) = (list.len() as f64, Vec::new());
        while left > 0.0 {
            let count = js::min(left, per_ring(length, radius));
            counts.push(count);
            left -= count;
            radius += length * arc.spacing;
        }
        let (mut next, mut placed) = (0, first_radius);
        for count in counts {
            let (first, step) = if count == 1.0 { (90.0, 90.0) } else { (arc.first, arc.span / (count - 1.0)) };
            let mut index = 0.0;
            while index < count {
                let angle = ((first + index * step + 270.0) * std::f64::consts::PI) / 180.0;
                self.put(list[next], libm::cos(angle) * placed, libm::sin(angle) * placed);
                (next, index) = (next + 1, index + 1.0);
            }
            placed += length;
        }
        if arc.counted { radius } else { placed }
    }
}

/// Where each ship of a side stands (`arrange`), by its place among the kinds given, about the anchor and facing
/// the heading given, in the order they are placed.
#[must_use]
pub fn arrange(database: &Database, kinds: &[usize], at: [f64; 2], facing: f64) -> Vec<(usize, f64, f64)> {
    let mut layout = Layout { database, kinds, at, facing: [libm::cos(facing), libm::sin(facing)], out: Vec::new() };
    let class = |unit: usize| database.types.at(kinds[unit]).map_or(4, |kind| ship_class(database, &kind));
    let of = |wanted: &[u8]| (0..kinds.len()).filter(|&unit| wanted.contains(&class(unit))).collect::<Vec<usize>>();
    let small = of(&[0, 1]);
    let small_classes: Vec<u8> = small.iter().map(|&unit| class(unit)).collect();
    let groups =
        [of(&[5]), of(&[3, 4]), Vec::new(), small_craft_order(&small_classes).iter().map(|&at| small[at]).collect()];
    let transports = of(&[2]);
    layout.grid(&of(&[6]), [0.0; 3]);
    let Some(first) = groups.iter().position(|group| !group.is_empty()) else {
        let size = layout.size(&transports);
        layout.grid(&transports, size);
        return layout.out;
    };
    let size = layout.size(&groups[first]);
    let base = layout.grid(&groups[first], size);
    let mut radius = hypot(&base);
    if first + 1 < 4 {
        if !groups[first + 1].is_empty() {
            let screen = Arc { first: 337.5, span: 225.0, spacing: 0.5, counted: true };
            radius = layout.ring(&groups[first + 1], radius, &screen, |length, radius| {
                (max(length * 3.0, radius * 3.926_991) / (length * 0.5)).trunc()
            });
        }
        for group in &groups[first + 2..] {
            if !group.is_empty() {
                let lead = Arc { first: 25.0, span: 130.0, spacing: 1.0, counted: false };
                radius = layout.ring(group, radius, &lead, |length, radius| {
                    (max(length * 2.0, radius * 2.0) / length).trunc() + 1.0
                });
            }
        }
    }
    if !transports.is_empty() {
        let size = layout.size(&transports);
        let per = max(2.0, ((transports.len() as f64).sqrt() + 0.99).trunc());
        let (mut y, mut next) = (-base[1] - 200.0, 0);
        while next < transports.len() {
            let count = js::min(per, (transports.len() - next) as f64);
            let x0 = size[0] * 0.5 - (count * size[0] + (count - 1.0) * 20.0) / 2.0;
            let mut column = 0.0;
            while column < count {
                layout.put(transports[next], y, -(column * (size[0] + 20.0) + x0));
                (next, column) = (next + 1, column + 1.0);
            }
            y -= size[1] + 20.0;
        }
    }
    layout.out
}
