//! `Array.prototype.sort` with a comparison as V8 runs it (`ArrayTimSort` in `third_party/v8/builtins/array-sort.tq`):
//! TimSort, followed step for step, gallops and all, so that a comparison that is not consistent, as one meeting NaN
//! is not, orders items as V8 orders them.

use std::mem::take;

/// How many wins in a row set a merge galloping, at first (`kMinGallopWins`).
const MIN_GALLOP_WINS: usize = 7;

/// Sorts with a comparison: below 0 puts the first item before the second, and NaN counts as 0.
pub fn sort_by<T: Copy>(items: &mut [T], mut compare: impl FnMut(&T, &T) -> f64) {
    let length = items.len();
    if length < 2 {
        return;
    }
    // Every order V8 reads is tested against 0, where NaN is taken as 0, so below 0 is all a comparison tells.
    let less = move |first: &T, second: &T| compare(first, second) < 0.0;
    let mut sort = TimSort { items, less, runs: Vec::new(), temporary: Vec::new(), min_gallop: MIN_GALLOP_WINS };
    let shortest = shortest_run(length);
    let (mut low, mut remaining) = (0, length);
    while remaining != 0 {
        let mut run = sort.count_and_make_run(low, low + remaining);
        if run < shortest {
            let forced = shortest.min(remaining);
            sort.binary_insertion_sort(low, low + run, low + forced);
            run = forced;
        }
        sort.runs.push(Run { base: low, length: run });
        sort.merge_collapse();
        low += run;
        remaining -= run;
    }
    sort.merge_force_collapse();
}

/// The length below which a run is lengthened by insertion (`ComputeMinRunLength`).
fn shortest_run(mut length: usize) -> usize {
    let mut shifted_off = 0;
    while length >= 64 {
        shifted_off |= length & 1;
        length >>= 1;
    }
    length + shifted_off
}

#[derive(Clone, Copy)]
struct Run {
    base: usize,
    length: usize,
}

/// Where a merge stops: with what is left of the run held aside to put back, or with the other run's last item.
enum End {
    Succeed,
    CopyOther,
}

struct TimSort<'items, T, Less> {
    items: &'items mut [T],
    less: Less,
    runs: Vec<Run>,
    temporary: Vec<T>,
    min_gallop: usize,
}

impl<T: Copy, Less: FnMut(&T, &T) -> bool> TimSort<'_, T, Less> {
    /// The run starting at `low`, rising or strictly falling, falling ones reversed (`CountAndMakeRun`).
    fn count_and_make_run(&mut self, low: usize, high: usize) -> usize {
        if low + 1 == high {
            return 1;
        }
        let falling = (self.less)(&self.items[low + 1], &self.items[low]);
        let mut run = 2;
        for index in low + 2..high {
            if (self.less)(&self.items[index], &self.items[index - 1]) != falling {
                break;
            }
            run += 1;
        }
        if falling {
            self.items[low..low + run].reverse();
        }
        run
    }

    /// Inserts each item from `start` to `high` after the sorted ones from `low` (`BinaryInsertionSort`).
    fn binary_insertion_sort(&mut self, low: usize, start: usize, high: usize) {
        let first = if low == start { start + 1 } else { start };
        for start in first..high {
            let pivot = self.items[start];
            let (mut left, mut right) = (low, start);
            while left < right {
                let middle = left + (right - left) / 2;
                if (self.less)(&pivot, &self.items[middle]) {
                    right = middle;
                } else {
                    left = middle + 1;
                }
            }
            self.items.copy_within(left..start, left + 1);
            self.items[left] = pivot;
        }
    }

    /// Merges runs until each is longer than the two after it together, and each longer than the next
    /// (`MergeCollapse`).
    fn merge_collapse(&mut self) {
        while self.runs.len() > 1 {
            let mut at = self.runs.len() - 2;
            if !self.invariant_holds(at + 1) || !self.invariant_holds(at) {
                if self.runs[at - 1].length < self.runs[at + 1].length {
                    at -= 1;
                }
                self.merge_at(at);
            } else if self.runs[at].length <= self.runs[at + 1].length {
                self.merge_at(at);
            } else {
                break;
            }
        }
    }

    fn invariant_holds(&self, at: usize) -> bool {
        at < 2 || self.runs[at - 2].length > self.runs[at - 1].length + self.runs[at].length
    }

    /// Merges what runs are left into one (`MergeForceCollapse`).
    fn merge_force_collapse(&mut self) {
        while self.runs.len() > 1 {
            let mut at = self.runs.len() - 2;
            if at > 0 && self.runs[at - 1].length < self.runs[at + 1].length {
                at -= 1;
            }
            self.merge_at(at);
        }
    }

    /// Merges a run with the next, leaving out the first's items already before the second and the second's
    /// already after the first (`MergeAt`).
    fn merge_at(&mut self, at: usize) {
        let (first, second) = (self.runs[at], self.runs[at + 1]);
        self.runs[at].length = first.length + second.length;
        self.runs.remove(at + 1);
        let key = self.items[second.base];
        let skipped = gallop_right(&mut self.less, key, &self.items[first.base..first.base + first.length], 0);
        let (base_a, length_a) = (first.base + skipped, first.length - skipped);
        if length_a == 0 {
            return;
        }
        let key = self.items[base_a + length_a - 1];
        let b_items = &self.items[second.base..second.base + second.length];
        let length_b = gallop_left(&mut self.less, key, b_items, second.length - 1);
        if length_b == 0 {
            return;
        }
        let mut temporary = take(&mut self.temporary);
        if length_a <= length_b {
            self.merge_low(&mut temporary, base_a, length_a, second.base, length_b);
        } else {
            self.merge_high(&mut temporary, base_a, length_a, second.base, length_b);
        }
        self.temporary = temporary;
    }
}

/// Where `key` goes in a sorted run, before any equal to it, searched for from `hint` out (`GallopLeft`).
fn gallop_left<T: Copy>(less: &mut impl FnMut(&T, &T) -> bool, key: T, run: &[T], hint: usize) -> usize {
    let (mut last, mut offset) = (0_isize, 1_isize);
    let hint_at = hint as isize;
    if less(&run[hint], &key) {
        let most = (run.len() - hint) as isize;
        while offset < most && less(&run[hint + offset as usize], &key) {
            (last, offset) = (offset, grow(offset, most));
        }
        (last, offset) = (last + hint_at, offset.min(most) + hint_at);
    } else {
        let most = hint_at + 1;
        while offset < most && !less(&run[hint - offset as usize], &key) {
            (last, offset) = (offset, grow(offset, most));
        }
        (last, offset) = (hint_at - offset.min(most), hint_at - last);
    }
    last += 1;
    while last < offset {
        let middle = last + (offset - last) / 2;
        if less(&run[middle as usize], &key) {
            last = middle + 1;
        } else {
            offset = middle;
        }
    }
    offset as usize
}

/// Where `key` goes in a sorted run, after any equal to it, searched for from `hint` out (`GallopRight`).
fn gallop_right<T: Copy>(less: &mut impl FnMut(&T, &T) -> bool, key: T, run: &[T], hint: usize) -> usize {
    let (mut last, mut offset) = (0_isize, 1_isize);
    let hint_at = hint as isize;
    if less(&key, &run[hint]) {
        let most = hint_at + 1;
        while offset < most && less(&key, &run[hint - offset as usize]) {
            (last, offset) = (offset, grow(offset, most));
        }
        (last, offset) = (hint_at - offset.min(most), hint_at - last);
    } else {
        let most = (run.len() - hint) as isize;
        while offset < most && !less(&key, &run[hint + offset as usize]) {
            (last, offset) = (offset, grow(offset, most));
        }
        (last, offset) = (last + hint_at, offset.min(most) + hint_at);
    }
    last += 1;
    while last < offset {
        let middle = last + (offset - last) / 2;
        if less(&key, &run[middle as usize]) {
            offset = middle;
        } else {
            last = middle + 1;
        }
    }
    offset as usize
}

/// The next offset a gallop tries, or the farthest where doubling would overflow.
fn grow(offset: isize, most: isize) -> isize {
    offset.checked_mul(2).and_then(|doubled| doubled.checked_add(1)).unwrap_or(most)
}

impl<T: Copy, Less: FnMut(&T, &T) -> bool> TimSort<'_, T, Less> {
    /// Merges two runs side by side from the front, the first and shorter held aside, taking one item at a time
    /// until one run wins often enough to gallop (`MergeLow`).
    fn merge_low(&mut self, held: &mut Vec<T>, base_a: usize, mut length_a: usize, base_b: usize, mut length_b: usize) {
        held.clear();
        held.extend_from_slice(&self.items[base_a..base_a + length_a]);
        let (mut to, mut cursor_held, mut cursor_b) = (base_a + 1, 0, base_b + 1);
        self.items[base_a] = self.items[base_b];
        let end = 'merge: {
            length_b -= 1;
            if length_b == 0 {
                break 'merge End::Succeed;
            }
            if length_a == 1 {
                break 'merge End::CopyOther;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut wins_a, mut wins_b) = (0, 0);
                loop {
                    if (self.less)(&self.items[cursor_b], &held[cursor_held]) {
                        self.items[to] = self.items[cursor_b];
                        (to, cursor_b, wins_b, length_b, wins_a) = (to + 1, cursor_b + 1, wins_b + 1, length_b - 1, 0);
                        if length_b == 0 {
                            break 'merge End::Succeed;
                        }
                        if wins_b >= min_gallop {
                            break;
                        }
                    } else {
                        self.items[to] = held[cursor_held];
                        (to, cursor_held, wins_a, length_a, wins_b) =
                            (to + 1, cursor_held + 1, wins_a + 1, length_a - 1, 0);
                        if length_a == 1 {
                            break 'merge End::CopyOther;
                        }
                        if wins_a >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                let mut first = true;
                while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                    first = false;
                    min_gallop = (min_gallop - 1).max(1);
                    self.min_gallop = min_gallop;
                    let key = self.items[cursor_b];
                    wins_a = gallop_right(&mut self.less, key, &held[cursor_held..cursor_held + length_a], 0);
                    if wins_a > 0 {
                        self.items[to..to + wins_a].copy_from_slice(&held[cursor_held..cursor_held + wins_a]);
                        (to, cursor_held, length_a) = (to + wins_a, cursor_held + wins_a, length_a - wins_a);
                        if length_a == 1 {
                            break 'merge End::CopyOther;
                        }
                        // None of the first run left, which only a comparison that is not consistent gives.
                        if length_a == 0 {
                            break 'merge End::Succeed;
                        }
                    }
                    self.items[to] = self.items[cursor_b];
                    (to, cursor_b, length_b) = (to + 1, cursor_b + 1, length_b - 1);
                    if length_b == 0 {
                        break 'merge End::Succeed;
                    }
                    let key = held[cursor_held];
                    wins_b = gallop_left(&mut self.less, key, &self.items[cursor_b..cursor_b + length_b], 0);
                    if wins_b > 0 {
                        self.items.copy_within(cursor_b..cursor_b + wins_b, to);
                        (to, cursor_b, length_b) = (to + wins_b, cursor_b + wins_b, length_b - wins_b);
                        if length_b == 0 {
                            break 'merge End::Succeed;
                        }
                    }
                    self.items[to] = held[cursor_held];
                    (to, cursor_held, length_a) = (to + 1, cursor_held + 1, length_a - 1);
                    if length_a == 1 {
                        break 'merge End::CopyOther;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        match end {
            End::Succeed => self.items[to..to + length_a].copy_from_slice(&held[cursor_held..cursor_held + length_a]),
            End::CopyOther => {
                self.items.copy_within(cursor_b..cursor_b + length_b, to);
                self.items[to + length_b] = held[cursor_held];
            }
        }
    }

    /// Merges two runs side by side from the back, the second and shorter held aside (`MergeHigh`). Cursors may
    /// end one below the start of what they walk, as V8's do.
    fn merge_high(
        &mut self,
        held: &mut Vec<T>,
        base_a: usize,
        mut length_a: usize,
        base_b: usize,
        mut length_b: usize,
    ) {
        held.clear();
        held.extend_from_slice(&self.items[base_b..base_b + length_b]);
        let at = |cursor: isize| cursor as usize;
        let mut to = (base_b + length_b - 1) as isize;
        let mut cursor_held = length_b as isize - 1;
        let mut cursor_a = (base_a + length_a - 1) as isize;
        self.items[at(to)] = self.items[at(cursor_a)];
        (to, cursor_a) = (to - 1, cursor_a - 1);
        let end = 'merge: {
            length_a -= 1;
            if length_a == 0 {
                break 'merge End::Succeed;
            }
            if length_b == 1 {
                break 'merge End::CopyOther;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let (mut wins_a, mut wins_b) = (0, 0);
                loop {
                    if (self.less)(&held[at(cursor_held)], &self.items[at(cursor_a)]) {
                        self.items[at(to)] = self.items[at(cursor_a)];
                        (to, cursor_a, wins_a, length_a, wins_b) = (to - 1, cursor_a - 1, wins_a + 1, length_a - 1, 0);
                        if length_a == 0 {
                            break 'merge End::Succeed;
                        }
                        if wins_a >= min_gallop {
                            break;
                        }
                    } else {
                        self.items[at(to)] = held[at(cursor_held)];
                        (to, cursor_held, wins_b, length_b, wins_a) =
                            (to - 1, cursor_held - 1, wins_b + 1, length_b - 1, 0);
                        if length_b == 1 {
                            break 'merge End::CopyOther;
                        }
                        if wins_b >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                let mut first = true;
                while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                    first = false;
                    min_gallop = (min_gallop - 1).max(1);
                    self.min_gallop = min_gallop;
                    let key = held[at(cursor_held)];
                    let run_a = &self.items[base_a..base_a + length_a];
                    wins_a = length_a - gallop_right(&mut self.less, key, run_a, length_a - 1);
                    if wins_a > 0 {
                        (to, cursor_a) = (to - wins_a as isize, cursor_a - wins_a as isize);
                        self.items.copy_within(at(cursor_a + 1)..at(cursor_a + 1) + wins_a, at(to + 1));
                        length_a -= wins_a;
                        if length_a == 0 {
                            break 'merge End::Succeed;
                        }
                    }
                    self.items[at(to)] = held[at(cursor_held)];
                    (to, cursor_held, length_b) = (to - 1, cursor_held - 1, length_b - 1);
                    if length_b == 1 {
                        break 'merge End::CopyOther;
                    }
                    let key = self.items[at(cursor_a)];
                    wins_b = length_b - gallop_left(&mut self.less, key, &held[..length_b], length_b - 1);
                    if wins_b > 0 {
                        (to, cursor_held) = (to - wins_b as isize, cursor_held - wins_b as isize);
                        let from = at(cursor_held + 1);
                        self.items[at(to + 1)..at(to + 1) + wins_b].copy_from_slice(&held[from..from + wins_b]);
                        length_b -= wins_b;
                        if length_b == 1 {
                            break 'merge End::CopyOther;
                        }
                        // None of the second run left, which only a comparison that is not consistent gives.
                        if length_b == 0 {
                            break 'merge End::Succeed;
                        }
                    }
                    self.items[at(to)] = self.items[at(cursor_a)];
                    (to, cursor_a, length_a) = (to - 1, cursor_a - 1, length_a - 1);
                    if length_a == 0 {
                        break 'merge End::Succeed;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        match end {
            End::Succeed => {
                let from = at(to + 1) - length_b;
                self.items[from..from + length_b].copy_from_slice(&held[..length_b]);
            }
            End::CopyOther => {
                (to, cursor_a) = (to - length_a as isize, cursor_a - length_a as isize);
                self.items.copy_within(at(cursor_a + 1)..at(cursor_a + 1) + length_a, at(to + 1));
                self.items[at(to)] = held[at(cursor_held)];
            }
        }
    }
}
