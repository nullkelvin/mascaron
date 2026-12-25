//! Smooth sheets through scattered points: thin metal plates that bend as little as they can (thin-plate splines).

use crate::img::Floats;
use crate::math::{ln, solve};

pub struct Sheet {
    at: Vec<[f64; 2]>,
    /// for each point and then for 1, x, y: one weight per value
    weights: Vec<f64>,
    values: usize,
    mid: [f64; 2],
}

const ROW: usize = 4;

#[inline(always)]
fn bend(dx: f64, dy: f64) -> f64 {
    let r = dx * dx + dy * dy;
    // the smallest addition keeps the logarithm away from 0 and is lost in everything else
    0.5 * r * ln(r + 1e-280)
}

impl Sheet {
    /// `value`: one or more numbers for each point. `loose`: how much the sheet may miss each point.
    pub fn new(at: Vec<[f64; 2]>, value: &[f64], loose: impl Fn(usize) -> f64) -> Self {
        let n = at.len();
        let (m, k) = (n + 3, value.len() / n);
        let mid = [0, 1].map(|c| at.iter().map(|p| p[c]).sum::<f64>() / n as f64);
        let mut a = vec![0.0; m * m];
        let mut b = vec![0.0; m * k];
        b[..n * k].copy_from_slice(value);
        for i in 0..n {
            for j in 0..i {
                let v = bend(at[i][0] - at[j][0], at[i][1] - at[j][1]);
                (a[i * m + j], a[j * m + i]) = (v, v);
            }
            a[i * m + i] = loose(i);
            for (c, v) in [1.0, at[i][0] - mid[0], at[i][1] - mid[1]].into_iter().enumerate() {
                (a[i * m + n + c], a[(n + c) * m + i]) = (v, v);
            }
        }
        solve(&mut a, &mut b, m);
        Sheet { at, weights: b, values: k, mid }
    }

    /// What all points together add to a few places in a row, two pixels apart.
    #[inline(never)]
    fn pull(&self, x: f64, y: f64, value: usize) -> [f64; ROW] {
        let mut sum = [0.0; ROW];
        for (p, f) in self.at.iter().zip(self.weights[value..].iter().step_by(self.values)) {
            let (dx, dy) = (x - p[0], y - p[1]);
            for (i, s) in sum.iter_mut().enumerate() {
                *s += bend(dx + 2.0 * i as f64, dy) * f;
            }
        }
        sum
    }

    /// The sheet at every pixel of a picture. It is smooth, so every second pixel of every second row is worked out,
    /// and the ones between follow from four neighbours.
    pub fn draw(&self, w: usize, h: usize) -> Floats {
        let (n, k) = (self.at.len(), self.values);
        // one more point around the picture on each side, two after its end
        let (cw, ch) = (w.div_ceil(2) + 3, h.div_ceil(2) + 3);
        let place = |i: usize| i as f64 * 2.0 - 2.0;
        let mut coarse = Floats::new(cw, ch, k);
        for cy in 0..ch {
            let y = place(cy);
            for first in (0..cw).step_by(ROW) {
                for c in 0..k {
                    let sum = self.pull(place(first), y, c);
                    for cx in first..(first + ROW).min(cw) {
                        let flat = |r: usize| self.weights[(n + r) * k + c];
                        let v = sum[cx - first] + flat(0) + flat(1) * (place(cx) - self.mid[0]) + flat(2) * (y - self.mid[1]);
                        coarse.d[(cy * cw + cx) * k + c] = v as f32;
                    }
                }
            }
        }
        let between = |a: f32, b: f32, c: f32, d: f32| (b + c) * 0.5625 - (a + d) * 0.0625;
        let mut wide = Floats::new(w, ch, k);
        for (o, row) in wide.d.chunks_exact_mut(w * k).zip(coarse.d.chunks_exact(cw * k)) {
            for (i, o) in o.iter_mut().enumerate() {
                let (x, c) = (i / k, i % k);
                let at = |j: usize| row[(x / 2 + j) * k + c];
                *o = if x % 2 == 0 { at(1) } else { between(at(0), at(1), at(2), at(3)) };
            }
        }
        let mut out = Floats::new(w, h, k);
        for (y, o) in out.d.chunks_exact_mut(w * k).enumerate() {
            let rows = [0, 1, 2, 3].map(|j| wide.row((y / 2 + j).min(ch - 1)));
            for (i, o) in o.iter_mut().enumerate() {
                *o = if y % 2 == 0 { rows[1][i] } else { between(rows[0][i], rows[1][i], rows[2][i], rows[3][i]) };
            }
        }
        out
    }
}
