//! JavaScript's `Math.min`, `Math.max`, `Math.hypot` and `Math.round`, as V8 runs them.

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

/// `Math.hypot` of numbers as V8 works it out (`MathHypot`): infinity if any is, else NaN if any is, else each
/// divided by the largest, their squares summed with Kahan's compensation, and the root scaled back. Its last bit
/// can differ from C's `hypot`, which the rules must not take in its place.
pub fn hypot(values: &[f64]) -> f64 {
    let largest =
        values.iter().fold(0.0, |largest: f64, value| if value.abs() > largest { value.abs() } else { largest });
    if largest == f64::INFINITY {
        return f64::INFINITY;
    }
    if values.iter().any(|value| value.is_nan()) {
        return f64::NAN;
    }
    if largest == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0_f64, 0.0_f64);
    for value in values {
        let scaled = value.abs() / largest;
        let summand = scaled * scaled - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * largest
}

/// `Math.round`: the nearest whole number, halves toward +infinity, keeping -0 for -0.5 up to 0; Rust's `round` takes
/// halves away from zero. NaN, the infinities and the zeros are themselves.
pub fn round(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    if (-0.5..0.0).contains(&value) {
        return -0.0;
    }
    let whole = value.floor();
    if value - whole >= 0.5 { whole + 1.0 } else { whole }
}
