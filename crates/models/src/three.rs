//! The maths of three.js (r169) the reference poses models with: `Matrix4`'s `compose`, `decompose`,
//! `multiplyMatrices` and `determinant`, and `Quaternion`'s `normalize`, `slerp` and `setFromRotationMatrix`.
//!
//! Each is worked in the same steps and order as three.js works it, in 64 bits, so a pose agrees with the
//! reference's to the bit; only the sine and arc tangent in `slerp` come from `libm`, where the reference takes the
//! platform's.

/// Sixteen numbers, column after column, as three.js keeps a `Matrix4`: the place is the last column.
pub type Matrix = [f64; 16];

/// A turn: x, y, z, then w.
pub type Quaternion = [f64; 4];

pub const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// `Matrix4.compose`: a place, a turn and a scale as one matrix.
pub fn compose(position: [f64; 3], turn: Quaternion, scale: [f64; 3]) -> Matrix {
    let [x, y, z, w] = turn;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    let [sx, sy, sz] = scale;
    [
        (1.0 - (yy + zz)) * sx,
        (xy + wz) * sx,
        (xz - wy) * sx,
        0.0,
        (xy - wz) * sy,
        (1.0 - (xx + zz)) * sy,
        (yz + wx) * sy,
        0.0,
        (xz + wy) * sz,
        (yz - wx) * sz,
        (1.0 - (xx + yy)) * sz,
        0.0,
        position[0],
        position[1],
        position[2],
        1.0,
    ]
}

/// `Matrix4.decompose`: a matrix's place, turn and scale.
pub fn decompose(matrix: &Matrix) -> ([f64; 3], Quaternion, [f64; 3]) {
    let length = |at: usize| {
        (matrix[at] * matrix[at] + matrix[at + 1] * matrix[at + 1] + matrix[at + 2] * matrix[at + 2]).sqrt()
    };
    let mut sx = length(0);
    let (sy, sz) = (length(4), length(8));
    // A matrix that mirrors is taken as one with its first axis turned about.
    if determinant(matrix) < 0.0 {
        sx = -sx;
    }
    let position = [matrix[12], matrix[13], matrix[14]];
    let mut rotation = *matrix;
    for (column, scale) in [sx, sy, sz].into_iter().enumerate() {
        let inverse = 1.0 / scale;
        for row in 0..3 {
            rotation[column * 4 + row] *= inverse;
        }
    }
    (position, from_rotation(&rotation), [sx, sy, sz])
}

/// `Matrix4.multiplyMatrices`: `a` times `b`, so `b` is taken first.
pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0; 16];
    for row in 0..4 {
        let [a1, a2, a3, a4] = [a[row], a[4 + row], a[8 + row], a[12 + row]];
        for column in 0..4 {
            let at = column * 4;
            out[at + row] = a1 * b[at] + a2 * b[at + 1] + a3 * b[at + 2] + a4 * b[at + 3];
        }
    }
    out
}

/// `Matrix4.determinant`, its terms in three.js's order: the sign it gives decides `decompose`'s mirror.
pub fn determinant(matrix: &Matrix) -> f64 {
    let [n11, n21, n31, n41, n12, n22, n32, n42, n13, n23, n33, n43, n14, n24, n34, n44] = *matrix;
    n41 * (n14 * n23 * n32 - n13 * n24 * n32 - n14 * n22 * n33 + n12 * n24 * n33 + n13 * n22 * n34 - n12 * n23 * n34)
        + n42
            * (n11 * n23 * n34 - n11 * n24 * n33 + n14 * n21 * n33 - n13 * n21 * n34 + n13 * n24 * n31
                - n14 * n23 * n31)
        + n43
            * (n11 * n24 * n32 - n11 * n22 * n34 - n14 * n21 * n32 + n12 * n21 * n34 + n14 * n22 * n31
                - n12 * n24 * n31)
        + n44
            * (-n13 * n22 * n31 - n11 * n23 * n32 + n11 * n22 * n33 + n13 * n21 * n32 - n12 * n21 * n33
                + n12 * n23 * n31)
}

/// `Quaternion.setFromRotationMatrix`, from a matrix's turning part.
fn from_rotation(matrix: &Matrix) -> Quaternion {
    let [m11, m21, m31, _, m12, m22, m32, _, m13, m23, m33, ..] = *matrix;
    let trace = m11 + m22 + m33;
    if trace > 0.0 {
        let size = 0.5 / (trace + 1.0).sqrt();
        [(m32 - m23) * size, (m13 - m31) * size, (m21 - m12) * size, 0.25 / size]
    } else if m11 > m22 && m11 > m33 {
        let size = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
        [0.25 * size, (m12 + m21) / size, (m13 + m31) / size, (m32 - m23) / size]
    } else if m22 > m33 {
        let size = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
        [(m12 + m21) / size, 0.25 * size, (m23 + m32) / size, (m13 - m31) / size]
    } else {
        let size = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
        [(m13 + m31) / size, (m23 + m32) / size, 0.25 * size, (m21 - m12) / size]
    }
}

/// `Quaternion.normalize`: no turn for one of no length.
pub fn normalize(turn: Quaternion) -> Quaternion {
    let [x, y, z, w] = turn;
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if length == 0.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let inverse = 1.0 / length;
    turn.map(|part| part * inverse)
}

/// `Quaternion.slerp`: `t` of the way from one turn to another, the short way round.
pub fn slerp(from: Quaternion, to: Quaternion, t: f64) -> Quaternion {
    if t == 0.0 {
        return from;
    }
    if t == 1.0 {
        return to;
    }
    let [x, y, z, w] = from;
    let mut cos_half = w * to[3] + x * to[0] + y * to[1] + z * to[2];
    let mut toward = to;
    if cos_half < 0.0 {
        toward = to.map(|part| -part);
        cos_half = -cos_half;
    }
    if cos_half >= 1.0 {
        return from;
    }
    let square_sin_half = 1.0 - cos_half * cos_half;
    if square_sin_half <= f64::EPSILON {
        let left = 1.0 - t;
        return normalize([0, 1, 2, 3].map(|part| left * from[part] + t * toward[part]));
    }
    let sin_half = square_sin_half.sqrt();
    let half = libm::atan2(sin_half, cos_half);
    let ratio_from = libm::sin((1.0 - t) * half) / sin_half;
    let ratio_to = libm::sin(t * half) / sin_half;
    [0, 1, 2, 3].map(|part| from[part] * ratio_from + toward[part] * ratio_to)
}
