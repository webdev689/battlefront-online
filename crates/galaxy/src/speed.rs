//! The galaxy's game speeds (`galacticspeed.js`): the steps a player picks among, as frames a second against the
//! reference's 30, and the step nearest a speed. Which step a player last picked is the client's to remember.

/// The frames a second of each step (`STRATEGIC_FRAMES`).
pub const STRATEGIC_FRAMES: [f64; 5] = [10.0, 20.0, 30.0, 45.0, 60.0];
/// The step a game starts at (`STRATEGIC_DEFAULT`).
pub const STRATEGIC_DEFAULT: usize = 2;

/// How many times normal speed a step runs at (`strategicMultiplier`); not a number for a step there is not.
#[must_use]
pub fn strategic_multiplier(index: usize) -> f64 {
    STRATEGIC_FRAMES.get(index).map_or(f64::NAN, |frames| frames / 30.0)
}

/// The step nearest a speed, the earlier of two as near (`strategicIndexOf`); the default where none is nearer than
/// it, as for a speed not a number.
#[must_use]
pub fn strategic_index_of(speed: f64) -> usize {
    let mut best = STRATEGIC_DEFAULT;
    for (index, frames) in STRATEGIC_FRAMES.iter().enumerate() {
        if (frames / 30.0 - speed).abs() < (STRATEGIC_FRAMES[best] / 30.0 - speed).abs() {
            best = index;
        }
    }
    best
}
