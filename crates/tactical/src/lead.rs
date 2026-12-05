//! Leading a target that flies a circle (`projflight.js`'s `leadCircle`): the circle through its last three
//! positions, and the time a shot meets it there, found by the secant method.

use crate::flight::{Point, TICKS_PER_SECOND, Track, above, straight_lead};

fn cross(first: Point, second: Point) -> Point {
    let (a, b) = (first, second);
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Where a shot meets a target flying on round the circle of its last three positions, with an offset from its
/// centre (`leadCircle`); as one going straight where they lie on a line, the circle is too wide, or the search
/// fails; none when that cannot meet it either.
#[must_use]
pub fn lead_circle(shooter: Point, track: &Track, offset: Point, speed: f64) -> Option<Point> {
    let fallback = || straight_lead(shooter, track, offset, speed);
    let ([cx, cy, cz], [ax, ay, az], [bx, by, bz]) = (track.now, track.last, track.before);
    let older = [ax - bx, ay - by, az - bz];
    let newer = [cx - bx, cy - by, cz - bz];
    let (lu, lv) = (js::hypot(&older), js::hypot(&newer));
    if lu < 0.001 && lv < 0.001 {
        return fallback();
    }
    let dot = if lu > 0.0 && lv > 0.0 {
        (older[0] * newer[0] + older[1] * newer[1] + older[2] * newer[2]) / (lu * lv)
    } else {
        0.0
    };
    if (dot - 1.0).abs() < 0.001 {
        return fallback();
    }
    let normal = cross(older, newer);
    let squared = normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
    if !above(squared, 0.0) {
        return fallback();
    }
    let (u2, v2) = (lu * lu, lv * lv);
    let pull = [u2 * newer[0] - v2 * older[0], u2 * newer[1] - v2 * older[1], u2 * newer[2] - v2 * older[2]];
    let k = 1.0 / (2.0 * squared);
    let centre = [
        bx + (pull[1] * normal[2] - pull[2] * normal[1]) * k,
        by + (pull[2] * normal[0] - pull[0] * normal[2]) * k,
        bz + (pull[0] * normal[1] - pull[1] * normal[0]) * k,
    ];
    let mut out_axis = [cx - centre[0], cy - centre[1], cz - centre[2]];
    let back = [bx - centre[0], by - centre[1], bz - centre[2]];
    let mut up = cross(out_axis, back);
    let mut along = cross(out_axis, up);
    let (lr, lt, ln) = (js::hypot(&out_axis), js::hypot(&along), js::hypot(&up));
    if !above(lr, 0.0) || !above(lt, 0.0) || !above(ln, 0.0) {
        return fallback();
    }
    for axis in 0..3 {
        out_axis[axis] /= lr;
        along[axis] /= lt;
        up[axis] /= ln;
    }
    let radius = js::hypot(&back);
    if radius > 1000.0 {
        return fallback();
    }
    let shooter_from = [shooter[0] - centre[0], shooter[1] - centre[1], shooter[2] - centre[2]];
    let project = |axis: Point| shooter_from[0] * axis[0] + shooter_from[1] * axis[1] + shooter_from[2] * axis[2];
    let angular = js::hypot(&[cx - ax, cy - ay, cz - az]) * TICKS_PER_SECOND / radius;
    let (outward, forward, upward) = (project(out_axis), project(along), project(up));
    let miss = |t: f64| {
        let angle = angular * t;
        let x = radius * libm::cos(angle) - outward;
        let y = radius * libm::sin(angle) - forward;
        (x * x + y * y + upward * upward).sqrt() - speed * t
    };
    // The reference allows fifteen tries, but its fifteenth falls back whatever it finds.
    let (mut x0, mut x1) = (1000.0, 0.1);
    let mut f0 = miss(x0);
    for _ in 0..14 {
        let f1 = miss(x1);
        if f1 - f0 == 0.0 {
            return fallback();
        }
        let next = x1 - ((x1 - x0) * f1) / (f1 - f0);
        (x0, f0, x1) = (x1, f1, next);
        // `!(|next - x0| >= 0.001)`: a step not a number ends the search too.
        if (next - x0).abs().partial_cmp(&0.001).is_none_or(|order| order.is_lt()) {
            let angle = angular * x1;
            let (sine, cosine) = (libm::sin(angle) * radius, libm::cos(angle) * radius);
            return Some(
                [0, 1, 2].map(|axis| centre[axis] + along[axis] * sine + out_axis[axis] * cosine + offset[axis]),
            );
        }
    }
    fallback()
}
