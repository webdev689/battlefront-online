//! How projectiles fly (`projflight.js`): their categories, where to aim to meet a moving target, how far a shot
//! strays, how a homing shot turns, and the swept tests that say when a shot's step meets a body.

use game::Random;
use xml::Object;

/// A point or a direction: x, y and z.
pub type Point = [f64; 3];

/// The room's ticks a second, as a track's positions are a tick apart.
pub(crate) const TICKS_PER_SECOND: f64 = 30.0;

/// A projectile's Projectile_Category; any other is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Default,
    Missile,
    Bomb,
    Grenade,
    Rocket,
    StaticBomb,
    MptlRocket,
    Laser,
    LightSaber,
    ClusterBomb,
}

/// A projectile's category (`categoryOf`).
#[must_use]
pub fn category_of(projectile: &Object<'_>) -> Category {
    match projectile.str("Projectile_Category").to_uppercase().as_str() {
        "MISSILE" => Category::Missile,
        "BOMB" => Category::Bomb,
        "GRENADE" => Category::Grenade,
        "ROCKET" => Category::Rocket,
        "STATIC_BOMB" => Category::StaticBomb,
        "MPTL_ROCKET" => Category::MptlRocket,
        "LASER" => Category::Laser,
        "LIGHT_SABER" => Category::LightSaber,
        "CLUSTER_BOMB" => Category::ClusterBomb,
        _ => Category::Default,
    }
}

/// Whether shots of a category stray from their aim (`aimsOff`).
#[must_use]
pub const fn aims_off(category: Category) -> bool {
    matches!(
        category,
        Category::Default | Category::Grenade | Category::Rocket | Category::MptlRocket | Category::Laser
    )
}

/// A number from `low` up to `high`, drawn from the room's stream (`rand`).
pub(crate) fn between(random: &mut Random, low: f64, high: f64) -> f64 {
    low + (high - low) * random.draw()
}

/// `number > floor`, written so for the reference's `!(number > floor)`, which is true of NaN.
pub(crate) const fn above(number: f64, floor: f64) -> bool {
    number > floor
}

const fn positive(number: f64) -> bool {
    above(number, 0.0)
}

/// Where a shot of a speed from a point meets a target moving straight on (`intercept`); where the target is now
/// when it cannot.
#[must_use]
pub fn intercept(from: Point, target: Point, velocity: Point, speed: f64) -> Point {
    let [x, y, z] = from;
    let [tx, ty, tz] = target;
    let [vx, vy, vz] = velocity;
    let (dx, dy, dz) = (tx - x, ty - y, tz - z);
    let a = vx * vx + vy * vy + vz * vz - speed * speed;
    let b = 2.0 * (dx * vx + dy * vy + dz * vz);
    let constant = dx * dx + dy * dy + dz * dz;
    let mut t = 0.0;
    if a.abs() < 1e-6 {
        t = if b < 0.0 { -constant / b } else { 0.0 };
    } else {
        let discriminant = b * b - 4.0 * a * constant;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            let (first, second) = ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
            let sooner = js::min(first, second);
            t = if sooner > 0.0 { sooner } else { js::max(js::max(first, second), 0.0) };
        }
    }
    [tx + vx * t, ty + vy * t, tz + vz * t]
}

/// How far a shot strays (`inaccuracy`): up to `fixed` along each axis where it is given (not up in a land
/// battle), else up to its deviation in proportion to the distance over the weapon's reach.
pub fn inaccuracy(
    random: &mut Random,
    distance: f64,
    deviation: f64,
    max_attack: f64,
    fixed: f64,
    space: bool,
) -> Point {
    let mut out = [0.0; 3];
    if fixed > 0.0 {
        out[0] = between(random, -fixed, fixed);
        out[1] = between(random, -fixed, fixed);
        if space {
            out[2] = between(random, -fixed, fixed);
        }
        return out;
    }
    if !positive(deviation) || !positive(distance) {
        return out;
    }
    // `maxAttack || dist`: a reach of 0 or not a number is the distance.
    let reach = if max_attack == 0.0 || max_attack.is_nan() { distance } else { max_attack };
    let spread = distance * deviation / js::max(1.0, reach);
    [0, 1, 2].map(|_| between(random, -spread, spread))
}

/// A direction turned from one toward another by at most `max` radians in yaw and in pitch (`turnToward`).
#[must_use]
pub fn turn_toward(direction: Point, toward: Point, max: f64) -> Point {
    let step = |from: f64, to: f64| {
        let turn = libm::atan2(libm::sin(to - from), libm::cos(to - from));
        from + js::max(-max, js::min(max, turn))
    };
    let [dx, dy, dz] = direction;
    let [ux, uy, uz] = toward;
    let yaw = step(libm::atan2(dy, dx), libm::atan2(uy, ux));
    let pitch = step(libm::atan2(dz, js::hypot(&[dx, dy])), libm::atan2(uz, js::hypot(&[ux, uy])));
    let across = libm::cos(pitch);
    [libm::cos(yaw) * across, libm::sin(yaw) * across, libm::sin(pitch)]
}

/// A point turned by a heading about a centre into the body's own axes.
fn local(point: Point, centre: Point, cosine: f64, sine: f64) -> (f64, f64) {
    let (x, y) = (point[0] - centre[0], point[1] - centre[1]);
    (x * cosine + y * sine, -x * sine + y * cosine)
}

/// When a step from one point to another first meets an ellipsoid of a heading and radii (`sweep`): 0 when it
/// starts inside, the fraction of the step otherwise, -1 when it misses.
#[must_use]
pub fn sweep(from: Point, to: Point, centre: Point, heading: f64, radii: Point) -> f64 {
    let (cosine, sine) = (libm::cos(heading), libm::sin(heading));
    let (start, end) = (local(from, centre, cosine, sine), local(to, centre, cosine, sine));
    let (ox, oy, oz) = (start.0 / radii[0], start.1 / radii[1], (from[2] - centre[2]) / radii[2]);
    let (dx, dy, dz) = (end.0 / radii[0] - ox, end.1 / radii[1] - oy, (to[2] - centre[2]) / radii[2] - oz);
    let a = dx * dx + dy * dy + dz * dz;
    let b = 2.0 * (ox * dx + oy * dy + oz * dz);
    let constant = ox * ox + oy * oy + oz * oz - 1.0;
    if constant <= 0.0 {
        return 0.0;
    }
    if a < 1e-12 {
        return -1.0;
    }
    let discriminant = b * b - 4.0 * a * constant;
    if discriminant < 0.0 {
        return -1.0;
    }
    let t = (-b - discriminant.sqrt()) / (2.0 * a);
    if (0.0..=1.0).contains(&t) { t } else { -1.0 }
}

/// Narrows the part of a step inside a box's slab along one axis (`slab`): whether any is left.
fn slab(origin: f64, delta: f64, half: f64, window: &mut [f64; 2]) -> bool {
    if delta.abs() < 1e-9 {
        return origin >= -half && origin <= half;
    }
    let (mut enter, mut leave) = ((-half - origin) / delta, (half - origin) / delta);
    if enter > leave {
        (enter, leave) = (leave, enter);
    }
    if enter > window[0] {
        window[0] = enter;
    }
    if leave < window[1] {
        window[1] = leave;
    }
    window[0] <= window[1]
}

/// When a step first meets a box of a heading and half sizes (`sweepBox`): the fraction of the step, or -1.
#[must_use]
pub fn sweep_box(from: Point, to: Point, centre: Point, heading: f64, half: Point) -> f64 {
    let (cosine, sine) = (libm::cos(heading), libm::sin(heading));
    let (ox, oy) = local(from, centre, cosine, sine);
    let oz = from[2] - centre[2];
    let (ex, ey) = local(to, centre, cosine, sine);
    let (dx, dy, dz) = (ex - ox, ey - oy, to[2] - centre[2] - oz);
    let mut window = [0.0, 1.0];
    let inside =
        slab(ox, dx, half[0], &mut window) && slab(oy, dy, half[1], &mut window) && slab(oz, dz, half[2], &mut window);
    if inside { window[0] } else { -1.0 }
}

/// Where a shot meets a target turning at a rate in radians a second (`leadTurning`), found by halving the time
/// fifteen times; as `intercept` where the turn is slight, slow or too wide, or the shot cannot catch it.
#[must_use]
pub fn lead_turning(from: Point, target: Point, velocity: Point, turn: f64, speed: f64) -> Point {
    let [x, y, z] = from;
    let [tx, ty, tz] = target;
    let [vx, vy, vz] = velocity;
    let ground_speed = js::hypot(&[vx, vy]);
    if !above(turn.abs(), 1e-4) || !above(ground_speed, 1e-3) || ground_speed / turn.abs() > 1000.0 || !positive(speed)
    {
        return intercept(from, target, velocity, speed);
    }
    let radius = ground_speed / turn.abs();
    let side = turn.signum();
    let (cx, cy) = (tx - (vy / ground_speed) * radius * side, ty + (vx / ground_speed) * radius * side);
    let (rx, ry) = (tx - cx, ty - cy);
    let at = |t: f64| -> (Point, f64) {
        let angle = turn * t;
        let (cosine, sine) = (libm::cos(angle), libm::sin(angle));
        let point = [cx + rx * cosine - ry * sine, cy + rx * sine + ry * cosine, tz + vz * t];
        (point, js::hypot(&[point[0] - x, point[1] - y, point[2] - z]) - speed * t)
    };
    let mut low = 0.0;
    let mut high = (js::hypot(&[tx - x, ty - y, tz - z]) + 2.0 * radius + vz.abs() * 10.0) / speed;
    if at(high).1 > 0.0 {
        return intercept(from, target, velocity, speed);
    }
    for _ in 0..15 {
        let middle = (low + high) / 2.0;
        if at(middle).1 > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    at(high).0
}

/// A target's positions now, a tick ago and two ticks ago.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    pub now: Point,
    pub last: Point,
    pub before: Point,
}

/// Where a shot meets a target going on straight at its last tick's velocity, with an offset from its centre
/// (`straightLead`); none when it cannot.
pub(crate) fn straight_lead(shooter: Point, track: &Track, offset: Point, speed: f64) -> Option<Point> {
    let [sx, sy, sz] = shooter;
    let [x, y, z] = track.now;
    let [ox, oy, oz] = offset;
    let velocity = [0, 1, 2].map(|axis| (track.now[axis] - track.last[axis]) * TICKS_PER_SECOND);
    let [vx, vy, vz] = velocity;
    let (dx, dy, dz) = (x + ox - sx, y + oy - sy, z + oz - sz);
    let a = vx * vx + vy * vy + vz * vz - speed * speed;
    let b = 2.0 * (vx * dx + vy * dy + vz * dz);
    let constant = dx * dx + dy * dy + dz * dz;
    let discriminant = b * b - 4.0 * a * constant;
    if discriminant < 0.0 {
        return None;
    }
    let t = if a == 0.0 {
        if b == 0.0 {
            return None;
        }
        let t = -constant / b;
        if t < 0.0 {
            return None;
        }
        t
    } else {
        let root = discriminant.sqrt();
        let (first, second) = ((root - b) / (2.0 * a), (-b - root) / (2.0 * a));
        if first > 0.0 {
            if second > 0.0 { js::min(first, second) } else { first }
        } else if second > 0.0 {
            second
        } else {
            return None;
        }
    };
    Some([x + vx * t + ox, y + vy * t + oy, z + vz * t + oz])
}
