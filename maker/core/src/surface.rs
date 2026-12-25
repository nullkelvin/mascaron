//! From landmarks and colours to dots: depth, spacing, and which triangle of the mesh carries each dot.

use crate::chance::Chance;
use crate::img::*;
use crate::library::library;
use crate::marks::*;
use crate::math::*;
use crate::photo::{FINE, HEIGHT, S, WIDTH};
use crate::sheet::Sheet;
use crate::skin::{brush, shape};
use crate::tree::Tree;

/// Base pixels between dots on plain skin.
pub const SPACING: f64 = 1.46;

/// Depth for every pixel of the canvas: a smooth sheet through the landmarks, looser at the outline where they pile up.
pub fn depth_sheet(points: &[V3], using: impl Fn(usize) -> bool) -> Floats {
    let oval = Tree::new(&library().oval.iter().map(|&i| [points[i][0], points[i][1]]).collect::<Vec<_>>());
    let p: Vec<&V3> = points.iter().enumerate().filter(|(i, _)| using(*i)).map(|(_, p)| p).collect();
    let at: Vec<[f64; 2]> = p.iter().map(|p| [p[0], p[1]]).collect();
    let loose: Vec<f64> = at.iter().map(|&q| oval.closest(q).0).map(|d| if d < 9.0 { 900.0 } else if d < 20.0 { 120.0 } else { 5.0 }).collect();
    let sheet = Sheet::new(at, &p.iter().map(|p| p[2]).collect::<Vec<_>>(), |i| loose[i]);
    enlarge(&sheet.draw(WIDTH, HEIGHT), FINE.0, FINE.1, true)
}

/// Nose size: positive steps make it bigger, negative smaller. Fades out before the eyes and lips.
struct Nose {
    kx: f64,
    ky: f64,
    kz: f64,
    bridge: V3,
    base: V3,
    lip: V3,
    wing: f64,
}

impl Nose {
    fn new(steps: i32, p: &[V3]) -> Self {
        let k = |v: f64| 1.0 - pow(v, -steps as f64);
        Nose { kx: k(0.94), kz: k(0.92), ky: k(0.97), bridge: p[6], base: p[2], lip: p[0], wing: (p[327][0] - p[98][0]) / 2.0 * 1.25 }
    }
    /// The middle of the nose at this height, and how much this place belongs to it.
    #[inline(never)]
    fn weight(&self, x: f64, y: f64) -> (f64, f64) {
        let (yb, ys) = (self.bridge[1], self.base[1]);
        let xc = self.bridge[0] + (self.base[0] - self.bridge[0]) * ((y - yb) / (ys - yb)).clamp(0.0, 1.2);
        let beside = smoothstep(2.2 - 1.2 * (x - xc).abs() / self.wing);
        (xc, beside * smoothstep((y - yb) / (0.45 * (ys - yb))) * smoothstep(1.0 - (y - ys - 1.0) / (0.55 * (self.lip[1] - ys))))
    }
}

pub struct Surface {
    pub colours: Bytes,
    pub points: Vec<V3>,
    pub face: Mask,
    /// the person's right and left
    pub eyes: [Mask; 2],
    pub mouth: Mask,
    pub z: Floats,
    zx: Floats,
    zy: Floats,
    pub spacing: Floats,
    pub triangles: Vec<[usize; 3]>,
    /// for each pixel the triangle there, or -1
    map: Vec<i32>,
    centres: Tree<2>,
    nose: Nose,
}

impl Surface {
    pub fn new(colours: Bytes, points: Vec<V3>, steps: i32, hollow: &Floats) -> Self {
        let p = &points;
        let (w, h) = FINE;
        let light = grey(&colours).map(|v| v as f32 / 255.0);
        let face = wear(&shape(p, &library().oval, 1.0), &brush(1.5), false);
        let eyes = [shape(p, &EYE_R, 1.0), shape(p, &EYE_L, 1.0)];
        let mouth = shape(p, &MOUTH, 1.0);
        let place = |i: usize| ((i % w) as f64 / S as f64, (i / w) as f64 / S as f64);

        let mut z = depth_sheet(p, |_| true).with(hollow, |a, b| a + b);
        let nose = Nose::new(steps, p);
        if steps != 0 {
            let flat = depth_sheet(p, |i| nose.weight(p[i][0], p[i][1]).1 < 0.15);
            each(w * h, |i| {
                let (x, y) = place(i);
                z.d[i] += (nose.kz * nose.weight(x, y).1 * (flat.d[i] - z.d[i]).max(0.0) as f64) as f32;
            });
        }
        for ids in [&EYE_R, &EYE_L] {
            // eyeballs
            let inside = depth_in(&shape(p, ids, 1.05));
            let most = inside.d.iter().copied().fold(1e-6, f32::max);
            each(w * h, |i| z.d[i] -= 2.6 * (inside.d[i] / most).sqrt());
        }
        // a little relief from the shading, for lashes, brows and lip lines
        let soft_eyes = blur(&shape(p, &EYE_R, 1.1).or(&shape(p, &EYE_L, 1.1)).floats(), 3.0);
        let fine = blur(&light, 0.8 * S as f64).with(&blur(&light, 5.0 * S as f64), |a, b| a - b);
        each(w * h, |i| {
            if face.d[i] {
                z.d[i] -= fine.d[i].clamp(-0.18, 0.18) * 5.0 * (1.0 - soft_eyes.d[i]);
            }
        });
        let (zx, zy) = slopes(&blur(&z, S as f64 * 0.6));
        let (zx, zy) = (zx.map(|v| v / 8.0 * S as f32), zy.map(|v| v / 8.0 * S as f32));

        // spacing: finer on eyes, brows, lips and edges
        let (lx, ly) = slopes(&light);
        let edge = blur(&lx.with(&ly, |a, b| (a * a + b * b).sqrt()), 3.0);
        let mut on_face: Vec<f64> = (0..w * h).filter(|&i| face.d[i]).map(|i| edge.d[i] as f64).collect();
        let most = quantile(&mut on_face, 0.97).max(1e-6) as f32;
        let (wide_eyes, wide_lips) = (shape(p, &EYE_R, 1.45).or(&shape(p, &EYE_L, 1.45)), shape(p, &LIPS, 1.08));
        let mut detail = edge.map(|v| (v / most).clamp(0.0, 1.0) * 0.7);
        each(w * h, |i| detail.d[i] = detail.d[i].max(if wide_eyes.d[i] { 1.0 } else if wide_lips.d[i] { 0.75 } else { 0.0 }));
        let spacing = blur(&detail, S as f64).with(&soft_eyes, |d, e| SPACING as f32 - 0.6 * d - 0.36 * e);

        // the mesh of the landmarks, drawn into a map so that any point finds its triangle at once
        let holes = [&EYE_R[..], &EYE_L, &MOUTH];
        let triangles: Vec<[usize; 3]> = library().triangles.iter().copied().filter(|t| !holes.iter().any(|h| t.iter().all(|i| h.contains(i)))).collect();
        let depth = |t: &[usize; 3]| t.iter().map(|&i| p[i][2]).sum::<f64>() / 3.0;
        let mut order: Vec<usize> = (0..triangles.len()).collect();
        order.sort_by(|&a, &b| depth(&triangles[b]).total_cmp(&depth(&triangles[a]))); // the nearest one last, on top
        let mut map = vec![-1; w * h];
        for t in order {
            fill(&mut map, triangles[t].map(|i| [p[i][0] * S as f64, p[i][1] * S as f64]), t as i32);
        }
        let centres = Tree::new(&triangles.iter().map(|t| [0, 1].map(|k| t.iter().map(|&i| p[i][k]).sum::<f64>() / 3.0)).collect::<Vec<_>>());
        Surface { face, eyes, mouth, z, zx, zy, spacing, triangles, map, centres, nose, colours, points }
    }

    pub fn shape_nose(&self, x: f64, y: f64) -> (f64, f64) {
        let (xc, w) = self.nose.weight(x, y);
        (x - (x - xc) * self.nose.kx * w, y - (y - self.nose.bridge[1]) * self.nose.ky * w)
    }

    /// The pixel for a place in base pixels.
    pub fn pixel(&self, x: f64, y: f64) -> usize {
        let clip = |v: f64, n: usize| ((v * S as f64).max(0.0) as usize).min(n - 1);
        clip(y, FINE.1) * FINE.0 + clip(x, FINE.0)
    }

    pub fn colour(&self, x: f64, y: f64) -> V3 {
        let i = self.pixel(x, y) * 3;
        [0, 1, 2].map(|k| self.colours.d[i + k] as f64)
    }

    fn weights(&self, t: usize, p: [f64; 2]) -> V3 {
        let [a, b, c] = self.triangles[t].map(|i| self.points[i]);
        let (u, v, d) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let det = u[0] * v[1] - u[1] * v[0];
        let det = if det.abs() < 1e-6 { 1e-6 } else { det };
        let (s, t) = ((d[0] * v[1] - d[1] * v[0]) / det, (u[0] * d[1] - u[1] * d[0]) / det);
        [1.0 - s - t, s, t]
    }

    /// The triangle that carries a point, and how much each of its corners does.
    #[inline(never)]
    pub fn bind(&self, p: [f64; 2]) -> (usize, V3) {
        let t = self.map[self.pixel(p[0], p[1])];
        let lowest = |w: V3| w[0].min(w[1]).min(w[2]);
        let t = if t >= 0 {
            t as usize
        } else {
            // in a hole or outside: take the closest fitting triangle
            self.centres.close(p, 16).into_iter().map(|(_, t)| (lowest(self.weights(t, p)), t)).fold((f64::NEG_INFINITY, 0), |b, n| if n.0 > b.0 { n } else { b }).1
        };
        let w = self.weights(t, p).map(|v| v.clamp(0.0, 1.0));
        (t, scale(w, 1.0 / (w[0] + w[1] + w[2])))
    }

    /// Random points on the face, denser where the dots will be; in base pixels.
    #[inline(never)]
    pub fn candidates(&self, count: usize, chance: &mut Chance) -> Vec<[f64; 2]> {
        let weight = |i: usize| {
            if !self.face.d[i] || self.mouth.d[i] {
                return 0.0;
            }
            let (zx, zy, s) = (self.zx.d[i] as f64, self.zy.d[i] as f64, self.spacing.d[i] as f64);
            (1.0 + zx * zx + zy * zy).sqrt().clamp(1.0, 3.2) / (s * s)
        };
        let at = chance.choose((0..self.face.d.len()).map(weight), count);
        let (dx, dy) = (chance.parts(count), chance.parts(count));
        let mut out = Vec::with_capacity(count);
        each(count, |i| out.push([((at[i] % FINE.0) as f64 + dx[i]) / S as f64, ((at[i] / FINE.0) as f64 + dy[i]) / S as f64]));
        out
    }

    pub fn normal(&self, p: [f64; 2]) -> V3 {
        let i = self.pixel(p[0], p[1]);
        let n = [self.zx.d[i] as f64, -self.zy.d[i] as f64, 1.0];
        scale(n, 1.0 / norm(n))
    }

    /// Centre and radius of an iris: 0 for the right one, 1 for the left.
    pub fn iris(&self, which: usize) -> ([f64; 2], f64) {
        let i = [IRIS_R, IRIS_L][which];
        let c = self.points[i];
        let r = self.points[i + 1..i + 5].iter().map(|p| hypot(p[0] - c[0], p[1] - c[1])).sum::<f64>() / 4.0;
        ([c[0], c[1]], r)
    }
}

/// Fill a triangle, its outline included, with a number.
#[inline(never)]
fn fill(map: &mut [i32], c: [[f64; 2]; 3], value: i32) {
    let (w, h) = (FINE.0 as i64, FINE.1 as i64);
    let ys = c.map(|p| p[1]);
    let (low, high) = (ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    for y in (round(low) as i64).max(0)..=(round(high) as i64).min(h - 1) {
        let at = (y as f64).clamp(low, high);
        let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
        for k in 0..3 {
            let (p, q) = (c[k], c[(k + 1) % 3]);
            if p[1].min(q[1]) <= at && at <= p[1].max(q[1]) {
                let xs = if p[1] == q[1] { [p[0], q[0]] } else { [p[0] + (at - p[1]) / (q[1] - p[1]) * (q[0] - p[0]); 2] };
                a = a.min(xs[0]).min(xs[1]);
                b = b.max(xs[0]).max(xs[1]);
            }
        }
        for x in (round(a) as i64).max(0)..=(round(b) as i64).min(w - 1) {
            map[(y * w + x) as usize] = value;
        }
    }
}
