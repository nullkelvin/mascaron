//! Mathematics that gives the same bits on every machine. The standard library leaves these functions to the system,
//! and systems differ in the last digits; here they come from `libm`, which is ordinary Rust.

pub use libm::{atan2, cos, exp, pow, sin, tanh};

pub fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// Natural logarithm for positive, ordinary numbers; quick, and good to about 15 digits.
#[inline]
pub fn ln(x: f64) -> f64 {
    const HALF_ROOT: u64 = 0x3fe6_a09e_667f_3bcd;
    let bits = x.to_bits();
    let e = (bits.wrapping_sub(HALF_ROOT) as i64) >> 52;
    let m = f64::from_bits(bits.wrapping_sub((e as u64) << 52)); // 0.707 to 1.414
    let s = (m - 1.0) / (m + 1.0);
    let z = s * s;
    let p = 1.0 / 19.0;
    let p = p * z + 1.0 / 17.0;
    let p = p * z + 1.0 / 15.0;
    let p = p * z + 1.0 / 13.0;
    let p = p * z + 1.0 / 11.0;
    let p = p * z + 1.0 / 9.0;
    let p = p * z + 1.0 / 7.0;
    let p = p * z + 1.0 / 5.0;
    let p = p * z + 1.0 / 3.0;
    e as f64 * std::f64::consts::LN_2 + 2.0 * s * (p * z + 1.0)
}

/// Of positive, ordinary numbers; good to about 15 digits.
pub fn cube_root(x: f64) -> f64 {
    let mut y = f64::from_bits(x.to_bits() / 3 + 0x2a9f_7893_0000_0000);
    for _ in 0..3 {
        let c = y * y * y;
        y *= (c + 2.0 * x) / (2.0 * c + x);
    }
    y
}

/// Round to the nearest whole number, halves to the even one.
#[inline]
pub fn round(x: f64) -> f64 {
    x.round_ties_even()
}

#[inline]
pub fn to_byte(x: f32) -> u8 {
    x.round_ties_even().clamp(0.0, 255.0) as u8
}

pub fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// The value that this share of the numbers doesn't pass, in between two of them if need be. Changes their order.
pub fn quantile(v: &mut [f64], share: f64) -> f64 {
    let at = share * (v.len() - 1) as f64;
    let low = at.floor() as usize;
    let (_, &mut a, rest) = v.select_nth_unstable_by(low, f64::total_cmp);
    let part = at - low as f64;
    if part == 0.0 || rest.is_empty() {
        return a;
    }
    let b = rest.iter().copied().fold(f64::INFINITY, f64::min);
    a + (b - a) * part
}

pub fn median(v: &mut [f64]) -> f64 {
    quantile(v, 0.5)
}

/// Straight lines through points with rising `xs`; flat before the first and after the last.
pub fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    for i in 1..xs.len() {
        if x < xs[i] {
            return (ys[i] - ys[i - 1]) / (xs[i] - xs[i - 1]) * (x - xs[i - 1]) + ys[i - 1];
        }
    }
    ys[ys.len() - 1]
}

pub type V3 = [f64; 3];
pub type M3 = [[f64; 3]; 3];
pub const ONE: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> V3 {
    scale(a, 1.0 / (norm(a) + 1e-9))
}
pub fn mirror(a: V3) -> V3 {
    [-a[0], a[1], a[2]]
}
/// Matrix times vector.
pub fn turn(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}
pub fn times(a: &M3, b: &M3) -> M3 {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}
pub fn flip(m: &M3) -> M3 {
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}

/// The turn R for which the sum of R * m is greatest, m being the sum of (there * here^T): it brings "here" onto "there".
pub fn best_turn(m: &M3) -> M3 {
    // Horn's way: the turn is the main direction of a 4 x 4 matrix, as a quaternion. m[i][j] = there_i * here_j.
    let s = |i: usize, j: usize| m[j][i]; // here_i * there_j
    let mut a = [
        [s(0, 0) + s(1, 1) + s(2, 2), s(1, 2) - s(2, 1), s(2, 0) - s(0, 2), s(0, 1) - s(1, 0)],
        [0.0, s(0, 0) - s(1, 1) - s(2, 2), s(0, 1) + s(1, 0), s(2, 0) + s(0, 2)],
        [0.0, 0.0, -s(0, 0) + s(1, 1) - s(2, 2), s(1, 2) + s(2, 1)],
        [0.0, 0.0, 0.0, -s(0, 0) - s(1, 1) + s(2, 2)],
    ];
    for i in 0..4 {
        for j in 0..i {
            a[i][j] = a[j][i];
        }
    }
    let mut v = [[0.0; 4]; 4];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..30 {
        let off: f64 = (0..4).map(|i| (0..i).map(|j| a[i][j] * a[i][j]).sum::<f64>()).sum();
        let all: f64 = (0..4).map(|i| a[i][i] * a[i][i]).sum();
        if off <= 1e-30 * all {
            break;
        }
        for p in 0..3 {
            for q in p + 1..4 {
                if a[p][q] == 0.0 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..4 {
                    let (x, y) = (a[k][p], a[k][q]);
                    (a[k][p], a[k][q]) = (c * x - s * y, s * x + c * y);
                }
                for k in 0..4 {
                    let (x, y) = (a[p][k], a[q][k]);
                    (a[p][k], a[q][k]) = (c * x - s * y, s * x + c * y);
                }
                for row in v.iter_mut() {
                    let (x, y) = (row[p], row[q]);
                    (row[p], row[q]) = (c * x - s * y, s * x + c * y);
                }
            }
        }
    }
    let best = (1..4).fold(0, |b, i| if a[i][i] > a[b][b] { i } else { b });
    let (w, x, y, z) = (v[0][best], v[1][best], v[2][best], v[3][best]);
    let n = w * w + x * x + y * y + z * z;
    let (w, x, y, z) = (w / n.sqrt(), x / n.sqrt(), y / n.sqrt(), z / n.sqrt());
    [
        [w * w + x * x - y * y - z * z, 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), w * w - x * x + y * y - z * z, 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), w * w - x * x - y * y + z * z],
    ]
}

#[inline(never)]
fn take_off(row: &mut [f64], other: &[f64], f: f64) {
    row.iter_mut().zip(other).for_each(|(x, y)| *x -= f * y);
}

/// Solve a x = b for several b at once, by elimination. `a` is n x n, `b` is n x k, row after row; b becomes x.
pub fn solve(a: &mut [f64], b: &mut [f64], n: usize) {
    let k = b.len() / n;
    for c in 0..n {
        let best = (c + 1..n).fold(c, |m, r| if a[r * n + c].abs() > a[m * n + c].abs() { r } else { m });
        if best != c {
            for j in c..n {
                a.swap(best * n + j, c * n + j);
            }
            for j in 0..k {
                b.swap(best * k + j, c * k + j);
            }
        }
        let (top, below) = a.split_at_mut((c + 1) * n);
        let row = &top[c * n..];
        let (btop, bbelow) = b.split_at_mut((c + 1) * k);
        let brow = &btop[c * k..];
        for (r, br) in below.chunks_exact_mut(n).zip(bbelow.chunks_exact_mut(k)) {
            let f = r[c] / row[c];
            if f != 0.0 {
                take_off(&mut r[c + 1..], &row[c + 1..], f);
                take_off(br, brow, f);
            }
        }
    }
    for c in (0..n).rev() {
        for j in 0..k {
            let mut s = b[c * k + j];
            for r in c + 1..n {
                s -= a[c * n + r] * b[r * k + j];
            }
            b[c * k + j] = s / a[c * n + c];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_functions_are_right() {
        for i in 1..2000 {
            let x = i as f64 * i as f64 * 0.0137;
            assert!((ln(x) - x.ln()).abs() < 1e-13 * (1.0 + x.ln().abs()), "{x}");
            assert!((cube_root(x) - x.cbrt()).abs() < 1e-13 * x.cbrt(), "{x}");
        }
        assert_eq!(quantile(&mut [4.0, 1.0, 3.0, 2.0], 0.5), 2.5);
    }

    #[test]
    fn a_turn_is_found_again() {
        let (c, s) = (0.8, 0.6);
        let r = [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
        let mut m = [[0.0; 3]; 3];
        for v in [[1.0, 2.0, 0.5], [-1.0, 0.3, 2.0], [0.2, -1.5, -1.0]] {
            let there = turn(&r, v);
            (0..9).for_each(|k| m[k / 3][k % 3] += there[k / 3] * v[k % 3]);
        }
        let back = best_turn(&m);
        assert!((0..9).all(|k| (back[k / 3][k % 3] - r[k / 3][k % 3]).abs() < 1e-12), "{back:?}");
    }
}
