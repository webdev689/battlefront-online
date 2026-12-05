//! The curving paths of rockets and boomerang shots (`projflight.js`): legs of points scattered about the line, a
//! natural spline through them, and each piece's length, so a shot is placed by the distance it has flown.

use std::f64::consts::PI;

use game::Random;
use xml::Object;

use crate::flight::{Point, between};

/// The most points one leg takes.
const MAX_LEG_KEYS: f64 = 64.0;

/// The ground's height at a point, where a path keeps above it.
pub type Ground<'a> = Option<&'a dyn Fn(f64, f64) -> f64>;

/// A shot's path: each piece's cubic in x, y and z, and its length.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pieces: Vec<[f64; 12]>,
    lengths: Vec<f64>,
    total: f64,
}

/// What a leg adds to a path: how far its points stray, and whether its last lands on the ground.
struct Leg {
    amount: f64,
    last_on_ground: bool,
}

/// A projectile's curve settings, and where the ground is.
struct Curve<'a> {
    spacing: f64,
    offset: f64,
    ground: Ground<'a>,
}

impl Curve<'_> {
    /// Adds a leg's points from one point to another (`addLeg`): one for each 1.1 spacings of its length, every one
    /// but the last scattered about the line by up to its amount of the offset.
    fn leg(&self, keys: &mut Vec<Point>, from: Point, to: Point, leg: &Leg, random: &mut Random) {
        let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
        let distance = js::hypot(&[dx, dy, dz]);
        let count = js::min(MAX_LEG_KEYS, (distance / (1.1 * self.spacing)).ceil());
        if !crate::flight::above(count, 0.0) || !distance.is_finite() {
            return;
        }
        let middle = [0, 1, 2].map(|axis| (from[axis] + to[axis]) / 2.0 + 1.0);
        let back = [from[0] - to[0], from[1] - to[1], from[2] - to[2]];
        let [mx, my, mz] = middle;
        let [fx, fy, fz] = back;
        let mut across = [my * fz - mz * fy, -(mx * fz - fx * mz), mx * fy - fx * my];
        let mut over =
            [across[1] * fz - across[2] * fy, -(across[0] * fz - across[2] * fx), across[0] * fy - across[1] * fx];
        // `Math.hypot(...) || 1`: a length of 0 or not a number is 1.
        let unit = |length: f64| if length == 0.0 || length.is_nan() { 1.0 } else { length };
        let (ul, vl) = (unit(js::hypot(&across)), unit(js::hypot(&over)));
        for axis in 0..3 {
            across[axis] /= ul;
            over[axis] /= vl;
        }
        let mut i = 1.0;
        while i <= count {
            let k = i / count;
            let mut point = [from[0] + dx * k, from[1] + dy * k, from[2] + dz * k];
            if i < count {
                let angle = between(random, 0.0, PI * 2.0);
                let reach = between(random, 0.0, leg.amount * self.offset);
                let (cosine, sine) = (libm::cos(angle), libm::sin(angle));
                for axis in 0..3 {
                    point[axis] += (cosine * across[axis] + sine * over[axis]) * reach;
                }
                if let Some(ground) = self.ground {
                    point[2] = js::max(point[2], ground(point[0], point[1]) + leg.amount * self.offset + 1.0);
                }
            } else if let Some(ground) = self.ground.filter(|_| leg.last_on_ground) {
                point[2] = ground(point[0], point[1]);
            }
            keys.push(point);
            i += 1.0;
        }
    }
}

fn curve<'a>(projectile: &Object<'_>, ground: Ground<'a>) -> Curve<'a> {
    Curve {
        spacing: js::max(1.0, projectile.num("Projectile_Rocket_Curve_Distance").unwrap_or(100.0)),
        offset: projectile.num("Projectile_Rocket_Curve_Offset").unwrap_or(0.0),
        ground,
    }
}

/// A rocket's path from a point along its heading toward its aim (`rocketPath`): straight for up to its straight
/// distance or half the way, then curving to the aim (on the ground where it aims at the ground), then on along
/// its last leg to its greatest flight unless it explodes on reaching its target.
pub fn rocket_path(
    projectile: &Object<'_>,
    start: Point,
    heading: Point,
    mut aim: Point,
    ground: Ground<'_>,
    random: &mut Random,
) -> Path {
    let straight = projectile.num("Projectile_Rocket_Straight_Distance").unwrap_or(0.0);
    let max_flight = projectile.num("Projectile_Max_Flight_Distance").unwrap_or(0.0);
    let on_terrain = projectile.bool("Projectile_Target_Point_On_Terrain").unwrap_or(false);
    let at_target = projectile.bool("Explode_When_Reached_Target_Radius").unwrap_or(false);
    let curve = curve(projectile, ground);
    if let Some(ground) = ground.filter(|_| on_terrain) {
        aim[2] = ground(aim[0], aim[1]);
    }
    let mut keys = vec![start];
    let ahead = js::min(straight, js::hypot(&[aim[0] - start[0], aim[1] - start[1]]) * 0.5);
    let mut turn = start;
    if ahead > 0.0 {
        turn = [0, 1, 2].map(|axis| start[axis] + heading[axis] * ahead);
        curve.leg(&mut keys, start, turn, &Leg { amount: 0.1, last_on_ground: false }, random);
    }
    curve.leg(&mut keys, turn, aim, &Leg { amount: 1.0, last_on_ground: on_terrain }, random);
    if !at_target && max_flight > 0.0 {
        let last = keys[keys.len() - 1];
        let before = if keys.len() >= 2 { keys[keys.len() - 2] } else { keys[0] };
        let flown = keys.windows(2).fold(0.0, |flown, pair| {
            flown + js::hypot(&[pair[1][0] - pair[0][0], pair[1][1] - pair[0][1], pair[1][2] - pair[0][2]])
        });
        let more = max_flight - flown;
        let on = [last[0] - before[0], last[1] - before[1], last[2] - before[2]];
        let length = js::hypot(&on);
        let length = if length == 0.0 || length.is_nan() { 1.0 } else { length };
        if more > 0.0 {
            let end = [0, 1, 2].map(|axis| last[axis] + (on[axis] / length) * more);
            curve.leg(&mut keys, last, end, &Leg { amount: 0.3, last_on_ground: false }, random);
        }
    }
    spline(&keys)
}

/// A boomerang shot's path out to one point and back to another (`boomerangPath`).
pub fn boomerang_path(
    projectile: &Object<'_>,
    start: Point,
    out: Point,
    back: Point,
    ground: Ground<'_>,
    random: &mut Random,
) -> Path {
    let curve = curve(projectile, ground);
    let on_terrain = projectile.bool("Projectile_Target_Point_On_Terrain").unwrap_or(false);
    let mut keys = vec![start];
    curve.leg(&mut keys, start, out, &Leg { amount: 1.0, last_on_ground: on_terrain }, random);
    curve.leg(&mut keys, out, back, &Leg { amount: 0.3, last_on_ground: true }, random);
    spline(&keys)
}

/// The natural cubic spline through a path's points (`spline`), at least three, a middle one added to fewer.
fn spline(keys: &[Point]) -> Path {
    let padded;
    let keys = if keys.len() < 3 {
        let (a, b) = (keys[0], keys[keys.len() - 1]);
        padded = [a, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0], b];
        &padded[..]
    } else {
        keys
    };
    let n = keys.len() - 1;
    let mut pieces = vec![[0.0; 12]; n];
    let (mut gamma, mut delta, mut slope) = (vec![0.0; n + 1], vec![0.0; n + 1], vec![0.0; n + 1]);
    gamma[0] = 0.5;
    for i in 1..n {
        gamma[i] = 1.0 / (4.0 - gamma[i - 1]);
    }
    gamma[n] = 1.0 / (2.0 - gamma[n - 1]);
    for axis in [0, 1, 2] {
        let x = |i: usize| keys[i][axis];
        delta[0] = 3.0 * (x(1) - x(0)) * gamma[0];
        for i in 1..n {
            delta[i] = (3.0 * (x(i + 1) - x(i - 1)) - delta[i - 1]) * gamma[i];
        }
        delta[n] = (3.0 * (x(n) - x(n - 1)) - delta[n - 1]) * gamma[n];
        slope[n] = delta[n];
        for i in (0..n).rev() {
            slope[i] = delta[i] - gamma[i] * slope[i + 1];
        }
        for (i, piece) in pieces.iter_mut().enumerate() {
            let at = axis * 4;
            piece[at] = x(i);
            piece[at + 1] = slope[i];
            piece[at + 2] = 3.0 * (x(i + 1) - x(i)) - 2.0 * slope[i] - slope[i + 1];
            piece[at + 3] = 2.0 * (x(i) - x(i + 1)) + slope[i] + slope[i + 1];
        }
    }
    let lengths: Vec<f64> = pieces.iter().map(|piece| piece_length(piece, 0.0, 1.0, 0)).collect();
    let total = lengths.iter().fold(0.0, |total, length| total + length);
    Path { pieces, lengths, total }
}

/// A piece's point at a fraction of it (`pieceAt`).
fn piece_at(piece: &[f64; 12], t: f64) -> Point {
    [0, 4, 8].map(|at| ((piece[at + 3] * t + piece[at + 2]) * t + piece[at + 1]) * t + piece[at])
}

fn distance(from: Point, to: Point) -> f64 {
    js::hypot(&[to[0] - from[0], to[1] - from[1], to[2] - from[2]])
}

/// A piece's length between two fractions (`pieceLength`): halved until two chords agree with one, at most 16
/// times deep.
fn piece_length(piece: &[f64; 12], from: f64, to: f64, depth: u32) -> f64 {
    let (a, b) = (piece_at(piece, from), piece_at(piece, to));
    let chord = distance(a, b);
    if chord < 1e-6 {
        return chord;
    }
    let half = (from + to) / 2.0;
    let middle = piece_at(piece, half);
    let two = distance(a, middle) + distance(middle, b);
    if (chord / two - 1.0).abs() <= 1e-6 || (chord - two).abs() <= 1e-6 || depth >= 16 {
        return two;
    }
    piece_length(piece, from, half, depth + 1) + piece_length(piece, half, to, depth + 1)
}

impl Path {
    /// Its whole length.
    #[must_use]
    pub const fn total(&self) -> f64 {
        self.total
    }

    /// The point a shot has reached after flying a distance along it, and its direction there (`pathAt`).
    #[must_use]
    pub fn at(&self, flown: f64) -> (Point, Point) {
        let mut i = 0;
        let mut passed = 0.0;
        while i + 1 < self.lengths.len() && flown >= passed + self.lengths[i] {
            passed += self.lengths[i];
            i += 1;
        }
        let length = self.lengths[i];
        let t = if length > 0.0 { js::max(0.0, js::min(1.0, (flown - passed) / length)) } else { 1.0 };
        let piece = &self.pieces[i];
        let tangent = [0, 4, 8].map(|at| (3.0 * piece[at + 3] * t + 2.0 * piece[at + 2]) * t + piece[at + 1]);
        let length = js::hypot(&tangent);
        let length = if length == 0.0 || length.is_nan() { 1.0 } else { length };
        (piece_at(piece, t), tangent.map(|axis| axis / length))
    }
}
