//! Diminishing firepower (`diminishing.js`): a normal hit soon after another on the same target does less, by a
//! natural cubic spline through GameConstants' Diminishing_Firepower pairs of seconds since the last such hit and
//! what a hit is worth then.

use std::cmp::Ordering;

use js::{is_space, parse_float, sort_by};
use xml::Object;

/// Seconds taken as long since, for a target never hit before.
const NEVER_HIT: f64 = 999_999.0;

/// The spline: its points by time, and the second derivative at each.
#[derive(Debug, Clone, PartialEq)]
pub struct DiminishingFirepower {
    times: Vec<f64>,
    values: Vec<f64>,
    curvatures: Vec<f64>,
}

impl DiminishingFirepower {
    /// The spline of the constants' pairs, sorted by time, each part not a number read as 0.
    #[must_use]
    pub fn new(constants: &Object<'_>) -> Self {
        let parts =
            constants.str("Diminishing_Firepower").split(|character: char| is_space(character) || character == ',');
        // `parseFloat(s) || 0`: NaN and either zero are 0.
        let numbers: Vec<f64> = parts
            .filter(|part| !part.is_empty())
            .map(parse_float)
            .map(|number| if number.is_nan() || number == 0.0 { 0.0 } else { number })
            .collect();
        let mut points: Vec<[f64; 2]> = numbers.chunks_exact(2).map(|pair| [pair[0], pair[1]]).collect();
        sort_by(&mut points, |first, second| first[0] - second[0]);
        let x: Vec<f64> = points.iter().map(|point| point[0]).collect();
        let y: Vec<f64> = points.iter().map(|point| point[1]).collect();
        let count = x.len();
        let mut curvatures = vec![0.0; count];
        if count >= 2 {
            let mut carried = vec![0.0; count];
            for i in 1..count - 1 {
                let sigma = (x[i] - x[i - 1]) / (x[i + 1] - x[i - 1]);
                let pivot = sigma * curvatures[i - 1] + 2.0;
                curvatures[i] = (sigma - 1.0) / pivot;
                carried[i] = (y[i + 1] - y[i]) / (x[i + 1] - x[i]) - (y[i] - y[i - 1]) / (x[i] - x[i - 1]);
                carried[i] = (carried[i] * 6.0 / (x[i + 1] - x[i - 1]) - sigma * carried[i - 1]) / pivot;
            }
            curvatures[count - 1] = 0.0;
            for k in (1..count - 1).rev() {
                curvatures[k] = curvatures[k + 1] * curvatures[k] + carried[k];
            }
        }
        Self { times: x, values: y, curvatures }
    }

    /// What a hit is worth this many seconds after the last (`diminishingFirepower`): 1 without points, the end
    /// values outside them.
    #[must_use]
    pub fn at(&self, seconds: f64) -> f64 {
        let (x, y, curvatures) = (&self.times, &self.values, &self.curvatures);
        let count = x.len();
        if count == 0 {
            return 1.0;
        }
        let high = x.iter().position(|&time| time.partial_cmp(&seconds) == Some(Ordering::Greater)).unwrap_or(count);
        if high == count {
            return y[count - 1];
        }
        if high == 0 {
            return y[0];
        }
        let low = high - 1;
        let h = x[high] - x[low];
        let (a, b) = ((x[high] - seconds) / h, (seconds - x[low]) / h);
        y[high] * b
            + y[low] * a
            + ((b * b * b - b) * curvatures[high] + (a * a * a - a) * curvatures[low]) * h * h / 6.0
    }

    /// What a normal hit on a target is worth now, its last such hit set to now (`diminishedHit`). A target never hit,
    /// or whose last hit is below 0, was hit long ago.
    pub fn hit(&self, last_normal_hit: &mut Option<f64>, now: f64) -> f64 {
        let since = match last_normal_hit.replace(now) {
            Some(last) if last.is_nan() || last >= 0.0 => now - last,
            _ => NEVER_HIT,
        };
        self.at(since)
    }
}

/// Whether a projectile does normal damage, which diminishes (`normalDamage`): its Internal_Damage_Type is none,
/// `DAMAGE_NORMAL`, or no `DAMAGE_` kind at all. The reference trims it first; every value is trimmed when read.
#[must_use]
pub fn normal_damage(projectile: &Object<'_>) -> bool {
    let kind = projectile.str("Internal_Damage_Type").to_uppercase();
    kind.is_empty() || kind == "DAMAGE_NORMAL" || !kind.starts_with("DAMAGE_")
}
