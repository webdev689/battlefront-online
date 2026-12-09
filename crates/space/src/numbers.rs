//! Numbers as the reference's JavaScript works them, for the parts of space that share them.

use game::Random;

/// The steps in a second the speeds and turns count in (`LOGIC_FPS`).
pub(crate) const STEPS_PER_SECOND: f64 = 30.0;

/// JavaScript's `||` on a number: 0 where it is 0, -0 or NaN.
pub(crate) fn or_zero(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() { 0.0 } else { value }
}

/// Whether JavaScript counts a number as true: not 0, -0 or NaN.
pub(crate) fn truthy(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

/// The reference's `clamp`: a value not a number stays so.
pub(crate) fn clamp(value: f64, least: f64, most: f64) -> f64 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

/// `Math.sign`: 0, -0 and NaN are their own.
pub(crate) fn sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        value
    }
}

/// A number drawn between two others from the battle's stream (`rand`), worked as the reference works it.
pub(crate) fn rand(random: &mut Random, low: f64, high: f64) -> f64 {
    low + random.draw() * (high - low)
}
