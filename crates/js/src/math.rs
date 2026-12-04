//! JavaScript's `Math.min`, `Math.max` and `Array.prototype.sort`, as V8 runs them.

/// `Math.min` of two numbers: NaN when either is, and -0 below +0.
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.max` of two numbers: NaN when either is, and +0 above -0.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Array.prototype.sort` with a comparison: below 0 puts the first item before the second, NaN counts as 0.
///
/// Below 64 items V8 takes the run the list starts with, reversing it when it falls, then inserts each item after it
/// by binary search. That is followed step for step, so even a comparison that is not consistent (NaN against
/// numbers) orders as V8 orders. Longer lists V8 merges as any stable sort would order them when the comparison is
/// consistent, which a stable merge here gives; its merges for an inconsistent comparison are not ported.
pub fn sort_by<T: Copy>(items: &mut [T], mut compare: impl FnMut(&T, &T) -> f64) {
    if items.len() < 2 {
        return;
    }
    if items.len() >= 64 {
        merge(items, &mut compare);
        return;
    }
    let falling = compare(&items[1], &items[0]) < 0.0;
    let mut run = 2;
    while run < items.len() {
        // NaN does not fall, as 0 does not.
        if (compare(&items[run], &items[run - 1]) < 0.0) != falling {
            break;
        }
        run += 1;
    }
    if falling {
        items[..run].reverse();
    }
    for start in run..items.len() {
        let item = items[start];
        let (mut low, mut high) = (0, start);
        while low < high {
            let middle = low + (high - low) / 2;
            if compare(&item, &items[middle]) < 0.0 {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        items.copy_within(low..start, low + 1);
        items[low] = item;
    }
}

/// A stable merge sort, taking from the right half only when its item comes strictly first.
fn merge<T: Copy>(items: &mut [T], compare: &mut impl FnMut(&T, &T) -> f64) {
    let mut from = items.to_vec();
    let mut width = 1;
    while width < items.len() {
        from.copy_from_slice(items);
        for start in (0..items.len()).step_by(width * 2) {
            let middle = (start + width).min(items.len());
            let end = (start + width * 2).min(items.len());
            let (mut left, mut right) = (start, middle);
            for slot in &mut items[start..end] {
                let take_right = right < end && (left >= middle || compare(&from[right], &from[left]) < 0.0);
                *slot = if take_right { from[right] } else { from[left] };
                if take_right {
                    right += 1;
                } else {
                    left += 1;
                }
            }
        }
        width *= 2;
    }
}
