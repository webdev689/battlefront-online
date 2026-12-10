//! The units a shot can hit, filed by map cell (`hitgrid.js`'s `HitGrid`). Every step files the units, and each shot
//! looks only at those filed in the cells its step crosses. Over the play area the cells are one block: for each cell
//! and list, where its run of units starts in one long array. A unit is named by its place in the caller's list, and
//! a cell's units come in that order.

use std::ops::RangeInclusive;

/// The most runs (cells times lists) the block over the play area holds. Past it every unit is kept by its span alone,
/// as off the area, which finds the same units more slowly.
const MOST_RUNS: usize = 1 << 22;
/// The most places one unit takes in the block. A unit reaching further is kept by its span alone.
const MOST_PLACES: usize = 1 << 14;

/// A unit to file: its centre, how far it reaches, and the list it stays out of, if any (its own team's: a team's
/// list holds what that team's shots can hit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hitter {
    pub x: f64,
    pub y: f64,
    pub reach: f64,
    pub own: Option<usize>,
}

/// The cells a unit's reach touches, first to last on each axis, as whole numbers, and whether the unit is filed in
/// the block.
#[derive(Debug, Clone, Copy)]
struct Span {
    first_x: f64,
    last_x: f64,
    first_y: f64,
    last_y: f64,
    own: Option<usize>,
    in_block: bool,
}

impl Span {
    /// Whether it touches any cell: not where its first cell passes its last, nor where either is not a number.
    fn touches_any(&self) -> bool {
        self.first_x <= self.last_x && self.first_y <= self.last_y
    }

    fn covers(&self, cell_x: f64, cell_y: f64, list: usize) -> bool {
        self.own != Some(list)
            && self.first_x <= cell_x
            && cell_x <= self.last_x
            && self.first_y <= cell_y
            && cell_y <= self.last_y
    }
}

/// The block over the play area: its first cell on each axis, and how many cells it is across and down. Without a
/// block both are 0, and every cell is off it.
#[derive(Debug, Clone, Copy, Default)]
struct Block {
    min_x: f64,
    min_y: f64,
    width: usize,
    height: usize,
}

impl Block {
    fn over(from: [f64; 2], to: [f64; 2], cell_size: f64, lists: usize) -> Self {
        let (min_x, min_y) = ((from[0] / cell_size).floor(), (from[1] / cell_size).floor());
        let width = (to[0] / cell_size).floor() - min_x + 1.0;
        let height = (to[1] / cell_size).floor() - min_y + 1.0;
        // Not where the area is not a number, or so large the block would not fit.
        if width >= 1.0 && height >= 1.0 && width * height * lists.max(1) as f64 <= MOST_RUNS as f64 {
            Self { min_x, min_y, width: width as usize, height: height as usize }
        } else {
            Self::default()
        }
    }

    /// The cell's place in the block, where it is in it.
    fn place(&self, cell_x: f64, cell_y: f64) -> Option<usize> {
        let (column, row) = (cell_x - self.min_x, cell_y - self.min_y);
        let inside = column >= 0.0 && column < self.width as f64 && row >= 0.0 && row < self.height as f64;
        inside.then(|| column as usize * self.height + row as usize)
    }

    /// The block's columns and rows a span covers, where it covers any.
    fn part(&self, span: &Span) -> Option<(RangeInclusive<usize>, RangeInclusive<usize>)> {
        let along = |first: f64, last: f64, min: f64, count: usize| {
            // A place not a number is held to the block's edge, as the platform's `max` and `min` hold it.
            let (from, to, top) = (first - min, last - min, count as f64 - 1.0);
            let (from, to) = (if from > 0.0 { from } else { 0.0 }, if to < top { to } else { top });
            (from <= to).then_some(from as usize..=to as usize)
        };
        let columns = along(span.first_x, span.last_x, self.min_x, self.width)?;
        Some((columns, along(span.first_y, span.last_y, self.min_y, self.height)?))
    }

    /// How many places a span takes in the block: a place for each cell it covers and each list but its own.
    fn places(&self, span: &Span, lists: usize) -> usize {
        let own = usize::from(span.own.is_some_and(|own| own < lists));
        let count = |range: RangeInclusive<usize>| range.end() - range.start() + 1;
        self.part(span).map_or(0, |(columns, rows)| count(columns) * count(rows) * (lists - own))
    }

    /// Whether a span reaches past the block's edge, as every span does where there is no block.
    fn passed_by(&self, span: &Span) -> bool {
        span.first_x < self.min_x
            || span.last_x > self.min_x + (self.width as f64 - 1.0)
            || span.first_y < self.min_y
            || span.last_y > self.min_y + (self.height as f64 - 1.0)
    }

    /// The runs a span files its unit in: each cell of the block it covers, column by column, for each list but its
    /// own.
    fn runs(self, span: Span, lists: usize) -> impl Iterator<Item = usize> {
        self.part(&span).into_iter().flat_map(move |(columns, rows)| {
            columns.flat_map(move |column| {
                rows.clone().flat_map(move |row| {
                    (0..lists)
                        .filter(move |&list| span.own != Some(list))
                        .map(move |list| (column * self.height + row) * lists + list)
                })
            })
        })
    }
}

/// The units a shot can hit, by map cell (`HitGrid`).
#[derive(Debug, Clone)]
pub struct HitGrid {
    cell_size: f64,
    lists: usize,
    block: Block,
    /// Where each run's units start in `items`; the last, where the last run's end.
    starts: Vec<usize>,
    /// Where the next unit goes in each run, while filing.
    cursors: Vec<usize>,
    items: Vec<u32>,
    spans: Vec<Span>,
    /// The units reaching past the block, which cells off it hold.
    outside: Vec<u32>,
    /// The units in the block not filed in it, as they reach too far.
    wide: Vec<u32>,
}

impl HitGrid {
    /// A grid of square cells of this size in map units, with nothing filed.
    #[must_use]
    pub fn new(cell_size: f64) -> Self {
        Self {
            cell_size,
            lists: 0,
            block: Block::default(),
            starts: Vec::new(),
            cursors: Vec::new(),
            items: Vec::new(),
            spans: Vec::new(),
            outside: Vec::new(),
            wide: Vec::new(),
        }
    }

    /// The cell a coordinate falls in, on either axis.
    #[must_use]
    pub fn cell(&self, coordinate: f64) -> f64 {
        (coordinate / self.cell_size).floor()
    }

    /// Files the units (`build`), each over the cells its reach touches, in every list but its own; the units filed
    /// before go. The play area's cells run from the one holding `from` to the one holding `to`.
    pub fn build(&mut self, hitters: impl IntoIterator<Item = Hitter>, lists: usize, from: [f64; 2], to: [f64; 2]) {
        let size = self.cell_size;
        let block = Block::over(from, to, size, lists);
        let runs = block.width * block.height * lists;
        self.lists = lists;
        self.block = block;
        self.spans.clear();
        self.outside.clear();
        self.wide.clear();
        self.starts.clear();
        self.starts.resize(runs + 1, 0);
        for (unit, hitter) in (0u32..).zip(hitters) {
            let mut span = Span {
                first_x: ((hitter.x - hitter.reach) / size).floor(),
                last_x: ((hitter.x + hitter.reach) / size).floor(),
                first_y: ((hitter.y - hitter.reach) / size).floor(),
                last_y: ((hitter.y + hitter.reach) / size).floor(),
                own: hitter.own,
                in_block: false,
            };
            if span.touches_any() {
                if block.passed_by(&span) {
                    self.outside.push(unit);
                }
                if block.places(&span, lists) > MOST_PLACES {
                    self.wide.push(unit);
                } else {
                    span.in_block = true;
                    for run in block.runs(span, lists) {
                        self.starts[run + 1] += 1;
                    }
                }
            }
            self.spans.push(span);
        }
        for run in 0..runs {
            self.starts[run + 1] += self.starts[run];
        }
        self.items.clear();
        self.items.resize(self.starts[runs], 0);
        self.cursors.clone_from(&self.starts);
        for (unit, span) in (0u32..).zip(&self.spans) {
            if !span.in_block {
                continue;
            }
            for run in block.runs(*span, lists) {
                self.items[self.cursors[run]] = unit;
                self.cursors[run] += 1;
            }
        }
    }

    /// The units of one cell's list (`find`), in the order they were filed; a cell is a whole number, as
    /// [`HitGrid::cell`] gives.
    #[must_use]
    pub fn find(&self, cell_x: f64, cell_y: f64, list: usize) -> Found<'_> {
        let mut found = Found { filed: &[], spanned: &[], spans: &self.spans, cell_x, cell_y, list };
        if list < self.lists {
            match self.block.place(cell_x, cell_y) {
                Some(cell) => {
                    let run = cell * self.lists + list;
                    found.filed = &self.items[self.starts[run]..self.starts[run + 1]];
                    found.spanned = &self.wide;
                }
                None => found.spanned = &self.outside,
            }
        }
        found
    }
}

/// The units [`HitGrid::find`] found, in the caller's order: those filed in the cell's run, with those kept by their
/// spans alone that cover the cell.
#[derive(Debug, Clone)]
pub struct Found<'a> {
    filed: &'a [u32],
    spanned: &'a [u32],
    spans: &'a [Span],
    cell_x: f64,
    cell_y: f64,
    list: usize,
}

impl Iterator for Found<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while let Some((&unit, rest)) = self.spanned.split_first() {
            if self.spans[unit as usize].covers(self.cell_x, self.cell_y, self.list) {
                break;
            }
            self.spanned = rest;
        }
        // The two hold different units, each in order: the lower comes first.
        let unit = match (self.filed.split_first(), self.spanned.split_first()) {
            (Some((&filed, rest)), Some((&spanned, _))) if filed < spanned => {
                self.filed = rest;
                filed
            }
            (Some((&filed, rest)), None) => {
                self.filed = rest;
                filed
            }
            (_, Some((&spanned, rest))) => {
                self.spanned = rest;
                spanned
            }
            (None, None) => return None,
        };
        Some(unit as usize)
    }
}
