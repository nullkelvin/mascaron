//! Pictures and what can be done with them. Everything follows what OpenCV does, so that the numbers that were found with
//! it still fit; where it takes a short cut (whole-number weights, rough distances) this takes the exact way.

use crate::math::{self, to_byte};

/// Width, height, and values per pixel side by side.
#[derive(Clone)]
pub struct Img<T> {
    pub w: usize,
    pub h: usize,
    pub c: usize,
    pub d: Vec<T>,
}

pub type Bytes = Img<u8>;
pub type Floats = Img<f32>;
/// One value per pixel: 0 or 255 in drawn shapes, false or true in the rest.
pub type Mask = Img<bool>;

/// A number that a picture can hold.
pub trait Value: Copy + Default + Send {
    fn get(self) -> f32;
    fn put(v: f32) -> Self;
    /// The same with halves rounded up.
    fn put_up(v: f32) -> Self;
}
impl Value for u8 {
    #[inline(always)]
    fn get(self) -> f32 {
        self as f32
    }
    #[inline(always)]
    fn put(v: f32) -> u8 {
        to_byte(v)
    }
    #[inline(always)]
    fn put_up(v: f32) -> u8 {
        to_byte((v + 0.5).floor())
    }
}
impl Value for f32 {
    #[inline(always)]
    fn get(self) -> f32 {
        self
    }
    #[inline(always)]
    fn put(v: f32) -> f32 {
        v
    }
    #[inline(always)]
    fn put_up(v: f32) -> f32 {
        v
    }
}

impl<T: Copy + Default> Img<T> {
    pub fn new(w: usize, h: usize, c: usize) -> Self {
        Img { w, h, c, d: vec![T::default(); w * h * c] }
    }
    #[inline(always)]
    pub fn px(&self, x: usize, y: usize) -> &[T] {
        &self.d[(y * self.w + x) * self.c..][..self.c]
    }
    pub fn row(&self, y: usize) -> &[T] {
        &self.d[y * self.w * self.c..][..self.w * self.c]
    }
    /// The same place in one of several layers.
    #[inline(never)]
    pub fn layer(&self, k: usize) -> Img<T> {
        Img { w: self.w, h: self.h, c: 1, d: self.d.iter().skip(k).step_by(self.c).copied().collect() }
    }
    #[inline(never)]
    pub fn map<U>(&self, f: impl Fn(T) -> U) -> Img<U> {
        Img { w: self.w, h: self.h, c: self.c, d: self.d.iter().map(|&v| f(v)).collect() }
    }
    #[inline(never)]
    pub fn with<A: Copy, U>(&self, other: &Img<A>, f: impl Fn(T, A) -> U) -> Img<U> {
        debug_assert_eq!(self.d.len(), other.d.len());
        Img { w: self.w, h: self.h, c: self.c, d: self.d.iter().zip(&other.d).map(|(&a, &b)| f(a, b)).collect() }
    }
}

/// Do something for every number up to `n`. Loops over all pixels go through this, because a loop that is a function of
/// its own runs much faster on a Java machine than one in the middle of a long function.
#[inline(never)]
pub fn each(n: usize, mut f: impl FnMut(usize)) {
    for i in 0..n {
        f(i);
    }
}

impl Mask {
    pub fn count(&self) -> usize {
        self.d.iter().filter(|&&v| v).count()
    }
    pub fn and(&self, o: &Mask) -> Mask {
        self.with(o, |a, b| a & b)
    }
    pub fn or(&self, o: &Mask) -> Mask {
        self.with(o, |a, b| a | b)
    }
    pub fn not(&self) -> Mask {
        self.map(|a| !a)
    }
    pub fn floats(&self) -> Floats {
        self.map(|a| a as u8 as f32)
    }
}

// ---- size

/// For each new pixel along a side, the old pixels under it and their shares. `step`: old pixels per new one.
fn shares(from: usize, to: usize, step: f64) -> Vec<(usize, Vec<f32>)> {
    (0..to)
        .map(|i| {
            let a = i as f64 * step;
            let b = a + step;
            let cell = step.min(from as f64 - a);
            let end = (b.floor() as usize).min(from - 1);
            let start = (a.ceil() as usize).min(end);
            let mut v = Vec::new();
            let mut first = start;
            if start as f64 - a > 1e-3 {
                first = start - 1;
                v.push(((start as f64 - a) / cell) as f32);
            }
            v.extend((start..end).map(|_| (1.0 / cell) as f32));
            if b - end as f64 > 1e-3 {
                v.push(((b - end as f64).min(1.0).min(cell) / cell) as f32);
            }
            (first, v)
        })
        .collect()
}

/// A smaller picture, each pixel the average of what lies under it. Only the part `x`, `y` (from, to) is worked out; the rest stays empty.
#[inline(never)]
pub fn shrink_part<T: Value>(img: &Img<T>, w: usize, h: usize, step: (f64, f64), x: (usize, usize), y: (usize, usize)) -> Img<T> {
    let c = img.c;
    let (sx, sy) = (shares(img.w, w, step.0), shares(img.h, h, step.1));
    let mut out = Img::new(w, h, c);
    let mut line = vec![0.0f32; w * c];
    for oy in y.0..y.1 {
        line.fill(0.0);
        let (first, part) = &sy[oy];
        for (k, fy) in part.iter().enumerate() {
            let row = img.row(first + k);
            for ox in x.0..x.1 {
                let (first, part) = &sx[ox];
                let o = &mut line[ox * c..][..c];
                for (px, fx) in row[first * c..].chunks_exact(c).zip(part) {
                    let f = fx * fy;
                    for (o, v) in o.iter_mut().zip(px) {
                        *o += v.get() * f;
                    }
                }
            }
        }
        for (o, &v) in out.d[(oy * w + x.0) * c..(oy * w + x.1) * c].iter_mut().zip(&line[x.0 * c..x.1 * c]) {
            *o = if step == (2.0, 2.0) { T::put_up(v) } else { T::put(v) };
        }
    }
    out
}

pub fn shrink<T: Value>(img: &Img<T>, w: usize, h: usize) -> Img<T> {
    shrink_part(img, w, h, (img.w as f64 / w as f64, img.h as f64 / h as f64), (0, w), (0, h))
}

fn cubic(t: f32) -> [f32; 4] {
    const A: f32 = -0.75;
    let a = ((A * (t + 1.0) - 5.0 * A) * (t + 1.0) + 8.0 * A) * (t + 1.0) - 4.0 * A;
    let b = ((A + 2.0) * t - (A + 3.0)) * t * t + 1.0;
    let u = 1.0 - t;
    let c = ((A + 2.0) * u - (A + 3.0)) * u * u + 1.0;
    [a, b, c, 1.0 - a - b - c]
}

/// A bigger picture; `soft` follows curves through four pixels, otherwise straight lines between two.
#[inline(never)]
pub fn enlarge(img: &Floats, w: usize, h: usize, soft: bool) -> Floats {
    let places = |from: usize, to: usize| -> Vec<([usize; 4], [f32; 4])> {
        (0..to)
            .map(|i| {
                let p = (i as f64 + 0.5) * from as f64 / to as f64 - 0.5;
                let low = p.floor();
                let t = (p - low) as f32;
                let at = |k: i64| (low as i64 + k).clamp(0, from as i64 - 1) as usize;
                let f = if soft { cubic(t) } else { [0.0, 1.0 - t, t, 0.0] };
                ([at(-1), at(0), at(1), at(2)], f)
            })
            .collect()
    };
    let (px, py, c) = (places(img.w, w), places(img.h, h), img.c);
    let mut wide = Floats::new(w, img.h, c);
    for y in 0..img.h {
        let row = img.row(y);
        for (x, (at, f)) in px.iter().enumerate() {
            for k in 0..c {
                wide.d[(y * w + x) * c + k] = (0..4).map(|i| row[at[i] * c + k] * f[i]).sum();
            }
        }
    }
    let mut out = Floats::new(w, h, c);
    for (o, (at, f)) in out.d.chunks_exact_mut(w * c).zip(&py) {
        let rows = at.map(|y| wide.row(y));
        for (i, o) in o.iter_mut().enumerate() {
            *o = rows[0][i] * f[0] + rows[1][i] * f[1] + rows[2][i] * f[2] + rows[3][i] * f[3];
        }
    }
    out
}

/// Every second pixel of every second row.
#[inline(never)]
pub fn half<T: Copy + Default>(img: &Img<T>) -> Img<T> {
    let mut out = Img::new(img.w / 2, img.h / 2, img.c);
    for y in 0..out.h {
        for x in 0..out.w {
            let i = (y * out.w + x) * img.c;
            out.d[i..i + img.c].copy_from_slice(img.px(x * 2, y * 2));
        }
    }
    out
}

/// Each pixel four times.
#[inline(never)]
pub fn double(img: &Mask) -> Mask {
    let mut out = Mask::new(img.w * 2, img.h * 2, 1);
    for y in 0..out.h {
        for x in 0..out.w {
            out.d[y * out.w + x] = img.d[y / 2 * img.w + x / 2];
        }
    }
    out
}

// ---- looking up places in between

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Line,
    Curve,
    Sharp,
}

/// Weights of 8 pixels for each of 32 places between the fourth and the fifth.
fn weights(how: Look) -> Vec<[f32; 8]> {
    (0..32)
        .map(|i| {
            let t = i as f32 / 32.0;
            let mut w = [0.0; 8];
            match how {
                Look::Line => (w[3], w[4]) = (1.0 - t, t),
                Look::Curve => w[2..6].copy_from_slice(&cubic(t)),
                Look::Sharp => {
                    if i == 0 {
                        w[3] = 1.0;
                    } else {
                        let sinc = |x: f64| math::sin(std::f64::consts::PI * x) / (std::f64::consts::PI * x);
                        let v: Vec<f64> = (0..8).map(|k| t as f64 + 3.0 - k as f64).map(|x| sinc(x) * sinc(x / 4.0)).collect();
                        let sum: f64 = v.iter().sum();
                        (0..8).for_each(|k| w[k] = (v[k] / sum) as f32);
                    }
                }
            }
            w
        })
        .collect()
}

/// Add a few pixels side by side, each times its weight, and all of that times `f`.
#[inline(never)] // small pieces of code run faster on a Java machine
fn add_line<T: Value>(row: &[T], weights: &[f32], f: f32, out: &mut [f32]) {
    if let [a, b, c] = out {
        let (mut r, mut g, mut s) = (0.0f32, 0.0f32, 0.0f32);
        for (p, w) in row.chunks_exact(3).zip(weights) {
            r += p[0].get() * w;
            g += p[1].get() * w;
            s += p[2].get() * w;
        }
        *a += r * f;
        *b += g * f;
        *c += s * f;
        return;
    }
    let c = out.len();
    for (k, o) in out.iter_mut().enumerate() {
        *o += row[k..].iter().step_by(c).zip(weights).map(|(p, w)| p.get() * w).sum::<f32>() * f;
    }
}

/// Fetch places from a picture. Past its edge the pixels at the edge go on, or there is nothing (`empty`).
/// Places count to 1/32 of a pixel.
pub struct Lens<'a, T> {
    img: &'a Img<T>,
    table: Vec<[f32; 8]>,
    from: i64,
    to: i64,
    empty: bool,
}

impl<'a, T: Value> Lens<'a, T> {
    pub fn new(img: &'a Img<T>, how: Look, empty: bool) -> Self {
        let (from, to) = match how {
            Look::Line => (3, 5),
            Look::Curve => (2, 6),
            Look::Sharp => (0, 8),
        };
        Lens { img, table: weights(how), from, to, empty }
    }

    /// `x` and `y` in 1/32 pixels.
    #[inline]
    pub fn at(&self, x: i64, y: i64, out: &mut [f32]) {
        let (fx, fy) = (&self.table[(x & 31) as usize], &self.table[(y & 31) as usize]);
        let (x, y) = ((x >> 5) - 3, (y >> 5) - 3);
        let (w, h) = (self.img.w as i64, self.img.h as i64);
        out.fill(0.0);
        if x + self.from >= 0 && x + self.to <= w && y + self.from >= 0 && y + self.to <= h {
            let (a, b, c) = (self.from as usize, self.to as usize, self.img.c);
            let (left, top) = ((x + self.from) as usize, (y + self.from) as usize);
            for j in a..b {
                let row = &self.img.d[((top + j - a) * self.img.w + left) * c..][..(b - a) * c];
                add_line(row, &fx[a..b], fy[j], out);
            }
            return;
        }
        for j in self.from..self.to {
            let yi = y + j;
            if self.empty && !(0..h).contains(&yi) {
                continue;
            }
            for i in self.from..self.to {
                let xi = x + i;
                if self.empty && !(0..w).contains(&xi) {
                    continue;
                }
                let f = fy[j as usize] * fx[i as usize];
                for (o, v) in out.iter_mut().zip(self.img.px(xi.clamp(0, w - 1) as usize, yi.clamp(0, h - 1) as usize)) {
                    *o += v.get() * f;
                }
            }
        }
    }
}

/// [[a, b, c], [d, e, f]]: x' = a x + b y + c, y' = d x + e y + f
pub type Flat = [[f64; 3]; 2];

pub fn inverse(m: &Flat) -> Flat {
    let d = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let (a, b, c, e) = (m[1][1] / d, -m[0][1] / d, -m[1][0] / d, m[0][0] / d);
    [[a, b, -a * m[0][2] - b * m[1][2]], [c, e, -c * m[0][2] - e * m[1][2]]]
}

/// A new picture of w x h, whose pixel (x, y) shows the place `back` (x, y) of the old one.
pub fn warp<T: Value>(img: &Img<T>, back: &Flat, w: usize, h: usize, how: Look, empty: bool) -> Img<T> {
    let lens = Lens::new(img, how, empty);
    let mut out = Img::new(w, h, img.c);
    let mut px = vec![0.0; img.c];
    let fix = |m: &[f64; 3], x: usize, y: usize| math::round((m[0] * x as f64 + m[1] * y as f64 + m[2]) * 32.0) as i64;
    for y in 0..h {
        for x in 0..w {
            lens.at(fix(&back[0], x, y), fix(&back[1], x, y), &mut px);
            for (o, &v) in out.d[(y * w + x) * img.c..].iter_mut().zip(&px) {
                *o = T::put_up(v);
            }
        }
    }
    out
}

/// Fetch many places; `map` holds x and y for each.
pub fn remap<T: Value>(img: &Img<T>, map: &Floats, how: Look, empty: bool) -> Floats {
    let lens = Lens::new(img, how, empty);
    let mut out = Floats::new(map.w, map.h, img.c);
    let fix = |v: f32| (v * 32.0).round_ties_even() as i64;
    for (o, p) in out.d.chunks_exact_mut(img.c).zip(map.d.chunks_exact(2)) {
        lens.at(fix(p[0]), fix(p[1]), o);
    }
    out
}

// ---- blur

/// The place that stands in for one past the edge: as in a mirror that stands on the last pixel.
#[inline]
fn mirrored(i: i64, n: usize) -> usize {
    let n = n as i64;
    if n == 1 {
        return 0;
    }
    let mut i = i;
    while i < 0 || i >= n {
        i = if i < 0 { -i } else { 2 * n - 2 - i };
    }
    i as usize
}

/// Add four rows, each times its weight.
#[inline(never)]
fn add_four(out: &mut [f32], rows: [&[f32]; 4], f: &[f32]) {
    let n = out.len();
    let ([a, b, c, d], f) = (rows.map(|r| &r[..n]), &f[..4]);
    for x in 0..n {
        out[x] += a[x] * f[0] + b[x] * f[1] + c[x] * f[2] + d[x] * f[3];
    }
}

#[inline(never)]
fn add_one(out: &mut [f32], row: &[f32], f: f32) {
    out.iter_mut().zip(row).for_each(|(o, v)| *o += v * f);
}

/// Add up rows, each times its weight.
fn add_up<'a>(out: &mut [f32], k: &[f32], row: impl Fn(usize) -> &'a [f32]) {
    let fours = k.len() / 4 * 4;
    for i in (0..fours).step_by(4) {
        add_four(out, [row(i), row(i + 1), row(i + 2), row(i + 3)], &k[i..]);
    }
    (fours..k.len()).for_each(|i| add_one(out, row(i), k[i]));
}

/// Weighted sums along rows and then along columns. Both lists of weights have an odd length.
pub fn sums<T: Value>(img: &Img<T>, kx: &[f32], ky: &[f32]) -> Floats {
    let (w, h, c) = (img.w, img.h, img.c);
    let mut wide = Floats::new(w, h, c);
    let r = kx.len() / 2;
    let mut line = vec![0.0f32; (w + 2 * r) * c];
    for (y, o) in wide.d.chunks_exact_mut(w * c).enumerate() {
        let row = img.row(y);
        for (x, l) in line.chunks_exact_mut(c).enumerate() {
            let from = if x >= r && x < w + r { x - r } else { mirrored(x as i64 - r as i64, w) } * c;
            l.iter_mut().zip(&row[from..from + c]).for_each(|(l, v)| *l = v.get());
        }
        add_up(o, kx, |i| &line[i * c..]);
    }
    let mut out = Floats::new(w, h, c);
    let r = ky.len() / 2;
    for (y, o) in out.d.chunks_exact_mut(w * c).enumerate() {
        add_up(o, ky, |i| wide.row(mirrored((y + i) as i64 - r as i64, h)));
    }
    out
}

/// The bell curve, cut off at this many pixels on each side.
pub fn bell(sigma: f64, reach: usize) -> Vec<f32> {
    let v: Vec<f64> = (0..=2 * reach).map(|i| i as f64 - reach as f64).map(|x| math::exp(-0.5 * x * x / (sigma * sigma))).collect();
    let sum: f64 = v.iter().sum();
    v.iter().map(|x| (x / sum) as f32).collect()
}

pub fn blur(img: &Floats, sigma: f64) -> Floats {
    let k = bell(sigma, (math::round(sigma * 8.0 + 1.0) as usize | 1) / 2);
    sums(img, &k, &k)
}

pub fn blur_bytes(img: &Bytes, sigma: f64) -> Bytes {
    let k = bell(sigma, (math::round(sigma * 6.0 + 1.0) as usize | 1) / 2);
    sums(img, &k, &k).map(to_byte)
}

/// How much brighter it gets to the right, and downwards.
pub fn slopes(img: &Floats) -> (Floats, Floats) {
    let (d, s) = ([-1.0, 0.0, 1.0], [1.0, 2.0, 1.0]);
    (sums(img, &d, &s), sums(img, &s, &d))
}

/// Even out small differences and keep big ones.
#[inline(never)]
pub fn calm(img: &Bytes, reach: i64, tone: f64, space: f64) -> Bytes {
    let (w, h) = (img.w, img.h);
    let tones: Vec<f32> = (0..3 * 256).map(|i| math::exp(-0.5 * (i * i) as f64 / (tone * tone)) as f32).collect();
    let mut near = Vec::new();
    for y in -reach..=reach {
        for x in -reach..=reach {
            if x * x + y * y <= reach * reach {
                near.push((x, y, math::exp(-0.5 * (x * x + y * y) as f64 / (space * space)) as f32));
            }
        }
    }
    let mut out = Bytes::new(w, h, 3);
    for y in 0..h {
        for x in 0..w {
            let me = img.px(x, y);
            let (mut sum, mut all) = ([0.0f32; 3], 0.0f32);
            let inner = x as i64 >= reach && (x as i64) < w as i64 - reach && y as i64 >= reach && (y as i64) < h as i64 - reach;
            for &(dx, dy, f) in &near {
                let (xi, yi) = (x as i64 + dx, y as i64 + dy);
                let p = if inner { img.px(xi as usize, yi as usize) } else { img.px(mirrored(xi, w), mirrored(yi, h)) };
                let off = me[0].abs_diff(p[0]) as usize + me[1].abs_diff(p[1]) as usize + me[2].abs_diff(p[2]) as usize;
                let f = f * tones[off];
                for k in 0..3 {
                    sum[k] += p[k] as f32 * f;
                }
                all += f;
            }
            for k in 0..3 {
                out.d[(y * w + x) * 3 + k] = to_byte(sum[k] / all);
            }
        }
    }
    out
}

/// The middle value of the 5 x 5 pixels around each one, layer by layer; only where it is needed.
#[inline(never)]
pub fn middle(img: &Bytes, needed: &Mask) -> Bytes {
    let (w, h, c) = (img.w, img.h, img.c);
    let mut out = img.clone();
    let clip = |i: usize, d: usize, n: usize| (i + d).saturating_sub(2).min(n - 1);
    for i in (0..w * h).filter(|&i| needed.d[i]) {
        let (x, y) = (i % w, i / w);
        for k in 0..c {
            // count how often each value is there, first by its upper four bits
            let (mut v, mut upper) = ([0u8; 25], [0u8; 16]);
            for (j, v) in v.iter_mut().enumerate() {
                *v = img.d[(clip(y, j / 5, h) * w + clip(x, j % 5, w)) * c + k];
                upper[(*v >> 4) as usize] += 1;
            }
            let (mut left, mut u) = (12, 0);
            while upper[u] <= left {
                left -= upper[u];
                u += 1;
            }
            let mut lower = [0u8; 16];
            v.iter().filter(|&&v| (v >> 4) as usize == u).for_each(|&v| lower[(v & 15) as usize] += 1);
            let mut l = 0;
            while lower[l] <= left {
                left -= lower[l];
                l += 1;
            }
            out.d[i * c + k] = (u * 16 + l) as u8;
        }
    }
    out
}

/// Half the size, blurred so that nothing is lost in between.
#[inline(never)]
pub fn down(img: &Floats) -> Floats {
    const K: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    let (w, h, c) = (img.w.div_ceil(2), img.h.div_ceil(2), img.c);
    let mut wide = Floats::new(w, img.h, c);
    for y in 0..img.h {
        let row = img.row(y);
        for x in 0..w {
            for (i, f) in K.iter().enumerate() {
                let from = mirrored((x * 2 + i) as i64 - 2, img.w) * c;
                for k in 0..c {
                    wide.d[(y * w + x) * c + k] += row[from + k] * f;
                }
            }
        }
    }
    let mut out = Floats::new(w, h, c);
    for (y, o) in out.d.chunks_exact_mut(w * c).enumerate() {
        for (i, f) in K.iter().enumerate() {
            for (o, v) in o.iter_mut().zip(wide.row(mirrored((y * 2 + i) as i64 - 2, img.h))) {
                *o += v * f;
            }
        }
    }
    out
}

/// Twice the size, smooth.
#[inline(never)]
pub fn up(img: &Floats, w: usize, h: usize) -> Floats {
    let c = img.c;
    // for each new place, three old ones with their weights
    let places = |from: usize, to: usize| -> Vec<[(usize, f32); 3]> {
        (0..to)
            .map(|i| {
                let s = (i / 2).min(from - 1);
                let next = (s + 1).min(from - 1);
                if i % 2 == 0 {
                    let before = if s == 0 { next } else { s - 1 };
                    [(before, 0.125), (s, 0.75), (next, 0.125)]
                } else {
                    [(s, 0.5), (next, 0.5), (s, 0.0)]
                }
            })
            .collect()
    };
    let (px, py) = (places(img.w, w), places(img.h, h));
    let mut wide = Floats::new(w, img.h, c);
    for y in 0..img.h {
        let row = img.row(y);
        for (x, p) in px.iter().enumerate() {
            for k in 0..c {
                wide.d[(y * w + x) * c + k] = p.iter().map(|&(i, f)| row[i * c + k] * f).sum();
            }
        }
    }
    let mut out = Floats::new(w, h, c);
    for (o, p) in out.d.chunks_exact_mut(w * c).zip(&py) {
        for &(i, f) in p {
            for (o, v) in o.iter_mut().zip(wide.row(i)) {
                *o += v * f;
            }
        }
    }
    out
}

// ---- shapes

/// For each row of a round brush, how far it reaches to each side.
pub fn disc(r: usize) -> Vec<(i64, i64)> {
    let inv = 1.0 / (r * r) as f64;
    (0..=2 * r)
        .map(|i| {
            let dy = i as f64 - r as f64;
            (i as i64 - r as i64, math::round(r as f64 * (((r * r) as f64 - dy * dy) * inv).sqrt()) as i64)
        })
        .collect()
}

pub fn square(n: usize) -> Vec<(i64, i64)> {
    let r = (n / 2) as i64;
    (-r..=r).map(|y| (y, r)).collect()
}

/// Everything within a brush of the mask.
#[inline(never)]
pub fn grow(m: &Mask, brush: &[(i64, i64)]) -> Mask {
    let (w, h) = (m.w, m.h);
    let mut out = Mask::new(w, h, 1);
    let rows: Vec<usize> = (0..h).filter(|&y| m.row(y).iter().any(|&v| v)).collect();
    let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else { return out };
    // the distance to the closest set pixel in the same row
    let far = (w + h) as i64;
    let mut near = vec![far; w * h];
    for y in top..=bottom {
        let (row, n) = (m.row(y), &mut near[y * w..][..w]);
        let mut last = far;
        for x in 0..w {
            last = if row[x] { 0 } else { last + 1 };
            n[x] = last;
        }
        last = far;
        for x in (0..w).rev() {
            last = if row[x] { 0 } else { last + 1 };
            n[x] = n[x].min(last);
        }
    }
    for (y, o) in out.d.chunks_exact_mut(w).enumerate() {
        for &(dy, dx) in brush {
            let from = y as i64 + dy;
            if from < top as i64 || from > bottom as i64 {
                continue;
            }
            for (o, &n) in o.iter_mut().zip(&near[from as usize * w..][..w]) {
                *o |= n <= dx;
            }
        }
    }
    out
}

/// What is left of the mask when the brush can't pass its edge. Past the picture everything counts as set, unless `empty`.
#[inline(never)]
pub fn wear(m: &Mask, brush: &[(i64, i64)], empty: bool) -> Mask {
    let mut out = grow(&m.not(), brush).not();
    if empty {
        let (ry, rx) = (brush.iter().map(|b| b.0).max().unwrap() as usize, brush.iter().map(|b| b.1).max().unwrap() as usize);
        for y in 0..m.h {
            for x in 0..m.w {
                if x < rx || y < ry || x + rx >= m.w || y + ry >= m.h {
                    out.d[y * m.w + x] = false;
                }
            }
        }
    }
    out
}

/// The greater one of each of eight bytes.
#[inline(always)]
fn greater(a: u64, b: u64) -> u64 {
    const TOP: u64 = 0x8080_8080_8080_8080;
    // the top bit of each byte tells whether a is at least b
    let least = ((a | TOP) - (b & !TOP)) & !(a ^ b) | a & !b;
    let all = ((least & TOP) >> 7) * 255;
    a & all | b & !all
}

#[inline(never)]
fn keep_greater(o: &mut [u8], v: &[u8]) {
    let (mut o8, mut v8) = (o.chunks_exact_mut(8), v.chunks_exact(8));
    for (o, v) in o8.by_ref().zip(v8.by_ref()) {
        let (a, b) = (u64::from_le_bytes((&*o).try_into().unwrap()), u64::from_le_bytes(v.try_into().unwrap()));
        o.copy_from_slice(&greater(a, b).to_le_bytes());
    }
    o8.into_remainder().iter_mut().zip(v8.remainder()).for_each(|(o, &v)| *o = (*o).max(v));
}

/// Darkest (or brightest) value under a brush given as single places.
fn extreme(img: &Bytes, brush: &[(i64, i64)], darkest: bool) -> Bytes {
    let (w, h) = (img.w as i64, img.h as i64);
    // the darkest value is the brightest one of the negative
    let flip = if darkest { 255 } else { 0 };
    let from = img.map(|v| v ^ flip);
    let mut out = Bytes::new(img.w, img.h, 1);
    for &(dx, dy) in brush {
        for y in 0.max(-dy)..h.min(h - dy) {
            let (a, b) = (0.max(-dx), w.min(w - dx));
            let o = &mut out.d[(y * w + a) as usize..(y * w + b) as usize];
            let v = &from.d[((y + dy) * w + a + dx) as usize..((y + dy) * w + b + dx) as usize];
            keep_greater(o, v);
        }
    }
    out.d.iter_mut().for_each(|v| *v ^= flip);
    out
}

/// Take away what is brighter than its surroundings and thinner than the brush.
pub fn open(img: &Bytes, brush: &[(i64, i64)]) -> Bytes {
    extreme(&extreme(img, brush, true), brush, false)
}

/// Take away what is darker than its surroundings and thinner than the brush.
pub fn close(img: &Bytes, brush: &[(i64, i64)]) -> Bytes {
    extreme(&extreme(img, brush, false), brush, true)
}

/// The pixels on a straight line.
pub fn line(a: (i64, i64), b: (i64, i64)) -> Vec<(i64, i64)> {
    // always from left to right, so that a line looks the same from both ends
    let (a, b) = if b.0 < a.0 { (b, a) } else { (a, b) };
    let (dx, dy) = (b.0 - a.0, (b.1 - a.1).abs());
    let down = (b.1 - a.1).signum();
    let (long, short) = (dx.max(dy), dx.min(dy));
    let mut err = long - 2 * short;
    let (mut x, mut y) = a;
    let mut out = Vec::with_capacity(long as usize + 1);
    for _ in 0..=long {
        out.push((x, y));
        let both = err < 0;
        err += if both { 2 * long } else { 0 } - 2 * short;
        if both || dx >= dy {
            x += 1;
        }
        if both || dx < dy {
            y += down;
        }
    }
    out
}

/// Fill a shape with corners at whole pixels, its outline included.
#[inline(never)]
pub fn polygon(w: usize, h: usize, corners: &[(i64, i64)]) -> Mask {
    let mut out = Mask::new(w, h, 1);
    let edges = || corners.iter().zip(corners.iter().cycle().skip(1));
    let (low, high) = corners.iter().fold((i64::MAX, i64::MIN), |(l, h), c| (l.min(c.1), h.max(c.1)));
    for y in low.max(0)..=high.min(h as i64 - 1) {
        let mut cuts: Vec<f64> = edges()
            .filter(|(a, b)| (a.1 <= y) != (b.1 <= y))
            .map(|(a, b)| a.0 as f64 + (y - a.1) as f64 * (b.0 - a.0) as f64 / (b.1 - a.1) as f64)
            .collect();
        cuts.sort_unstable_by(f64::total_cmp);
        for pair in cuts.chunks_exact(2) {
            let (a, b) = ((pair[0].ceil() as i64).max(0), (pair[1].floor() as i64).min(w as i64 - 1));
            for x in a..=b {
                out.d[y as usize * w + x as usize] = true;
            }
        }
    }
    for (&a, &b) in edges() {
        for (x, y) in line(a, b) {
            if (0..w as i64).contains(&x) && (0..h as i64).contains(&y) {
                out.d[y as usize * w + x as usize] = true;
            }
        }
    }
    out
}

/// How far a point lies inside a closed outline; negative outside.
pub fn inside_by(outline: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let (mut best, mut within) = (f64::INFINITY, false);
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-300)).clamp(0.0, 1.0);
        best = best.min(math::hypot(q[0] - t * d[0], q[1] - t * d[1]));
        if (a[1] <= p[1]) != (b[1] <= p[1]) && p[0] < a[0] + (p[1] - a[1]) * d[0] / d[1] {
            within = !within;
        }
    }
    if within { best } else { -best }
}

/// The outermost of some points, going round.
pub fn hull(p: &[[f64; 2]]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|&a, &b| p[a][0].total_cmp(&p[b][0]).then(p[a][1].total_cmp(&p[b][1])));
    let side = |a: usize, b: usize, c: usize| (p[b][0] - p[a][0]) * (p[c][1] - p[a][1]) - (p[b][1] - p[a][1]) * (p[c][0] - p[a][0]);
    let chain = |ids: &mut dyn Iterator<Item = usize>| {
        let mut out: Vec<usize> = Vec::new();
        for i in ids {
            while out.len() > 1 && side(out[out.len() - 2], out[out.len() - 1], i) <= 0.0 {
                out.pop();
            }
            out.push(i);
        }
        out.pop();
        out
    };
    let mut out = chain(&mut order.iter().copied());
    out.extend(chain(&mut order.iter().rev().copied()));
    out
}

/// For each pixel the squared distance to the closest one that is set, and which one that is.
#[inline(never)]
pub fn nearest(m: &Mask) -> (Vec<f32>, Vec<u32>) {
    let (w, h) = (m.w, m.h);
    const FAR: i64 = 1 << 40;
    // first within each column, then the best column for each pixel of a row (Felzenszwalb and Huttenlocher)
    let mut up = vec![-1i64; w * h];
    for x in 0..w {
        let mut last = -1;
        for y in 0..h {
            if m.d[y * w + x] {
                last = y as i64;
            }
            up[y * w + x] = last;
        }
        last = -1;
        for y in (0..h).rev() {
            if m.d[y * w + x] {
                last = y as i64;
            }
            let a = &mut up[y * w + x];
            if *a < 0 || last >= 0 && last - (y as i64) < y as i64 - *a {
                *a = last;
            }
        }
    }
    let (mut dist, mut from) = (vec![0.0; w * h], vec![0; w * h]);
    let (mut at, mut start) = (vec![0usize; w], vec![0.0f64; w + 1]);
    for y in 0..h {
        let g = |x: usize| {
            let v = up[y * w + x];
            if v < 0 { FAR } else { (v - y as i64) * (v - y as i64) }
        };
        let mut n = 0;
        for x in 0..w {
            if g(x) >= FAR {
                continue;
            }
            loop {
                if n == 0 {
                    (at[0], start[0]) = (x, f64::NEG_INFINITY);
                    n = 1;
                    break;
                }
                let q = at[n - 1];
                let s = ((g(x) + (x * x) as i64) - (g(q) + (q * q) as i64)) as f64 / (2 * (x - q)) as f64;
                if s <= start[n - 1] {
                    n -= 1;
                } else {
                    (at[n], start[n]) = (x, s);
                    n += 1;
                    break;
                }
            }
        }
        let mut k = 0;
        for x in 0..w {
            if n == 0 {
                dist[y * w + x] = f32::MAX;
                continue;
            }
            while k + 1 < n && start[k + 1] < x as f64 {
                k += 1;
            }
            let q = at[k];
            dist[y * w + x] = (g(q) + (x as i64 - q as i64).pow(2)) as f32;
            from[y * w + x] = up[y * w + q] as u32 * w as u32 + q as u32;
        }
    }
    (dist, from)
}

/// How far each set pixel is from the closest one that isn't.
pub fn depth_in(m: &Mask) -> Floats {
    Floats { w: m.w, h: m.h, c: 1, d: nearest(&m.not()).0.into_iter().map(|v| v.min(1e12).sqrt()).collect() }
}

/// The connected parts of a mask (corners touch, too) that touch `touching` and have at least `least` pixels.
#[inline(never)]
pub fn parts(m: &Mask, touching: &Mask, least: usize) -> Mask {
    let (w, h) = (m.w as i64, m.h as i64);
    let (mut out, mut seen) = (Mask::new(m.w, m.h, 1), m.not());
    let mut part = Vec::new();
    for first in 0..m.d.len() {
        if seen.d[first] {
            continue;
        }
        part.clear();
        part.push(first);
        seen.d[first] = true;
        let (mut next, mut touches) = (0, false);
        while next < part.len() {
            let i = part[next];
            next += 1;
            touches |= touching.d[i];
            let (x, y) = (i as i64 % w, i as i64 / w);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (x, y) = (x + dx, y + dy);
                if (0..w).contains(&x) && (0..h).contains(&y) && !seen.d[(y * w + x) as usize] {
                    seen.d[(y * w + x) as usize] = true;
                    part.push((y * w + x) as usize);
                }
            }
        }
        if touches && part.len() >= least {
            part.iter().for_each(|&i| out.d[i] = true);
        }
    }
    out
}

// ---- colours

/// How bright a colour looks.
#[inline(never)]
pub fn grey(img: &Bytes) -> Bytes {
    let d = img.d.chunks_exact(3).map(|p| ((p[0] as u32 * 9798 + p[1] as u32 * 19235 + p[2] as u32 * 3735 + (1 << 14)) >> 15) as u8).collect();
    Bytes { w: img.w, h: img.h, c: 1, d }
}

/// CIE Lab: equal steps in it look about equally big. Each part is multiplied by its `weight`.
#[inline(never)]
pub fn lab(img: &Bytes, weight: [f32; 3]) -> Floats {
    let linear: Vec<f64> = (0..256)
        .map(|v| v as f64 / 255.0)
        .map(|v| if v <= 0.04045 { v / 12.92 } else { math::pow((v + 0.055) / 1.055, 2.4) })
        .collect();
    let f = |v: f64| if v > 0.008856 { math::cube_root(v) } else { 7.787 * v + 16.0 / 116.0 };
    let mut out = Floats::new(img.w, img.h, 3);
    let mut last = (None, [0.0; 3]);
    for (o, p) in out.d.chunks_exact_mut(3).zip(img.d.chunks_exact(3)) {
        if last.0 != Some((p[0], p[1], p[2])) {
            let [r, g, b] = [p[0], p[1], p[2]].map(|v| linear[v as usize]);
            let x = f((0.412453 * r + 0.357580 * g + 0.180423 * b) / 0.950456);
            let y = f(0.212671 * r + 0.715160 * g + 0.072169 * b);
            let z = f((0.019334 * r + 0.119193 * g + 0.950227 * b) / 1.088754);
            let lab = [(116.0 * y - 16.0) as f32, (500.0 * (x - y)) as f32, (200.0 * (y - z)) as f32];
            last = (Some((p[0], p[1], p[2])), [lab[0] * weight[0], lab[1] * weight[1], lab[2] * weight[2]]);
        }
        o.copy_from_slice(&last.1);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn eight_at_a_time_is_the_same_as_one_at_a_time() {
        for a in (0..=255u8).step_by(5) {
            for b in 0..=255u8 {
                let (x, y) = ([a, b, 0, 255, a, a, b ^ 128, 1], [b, a, 255, 0, a, a ^ 128, a, 1]);
                let both = super::greater(u64::from_le_bytes(x), u64::from_le_bytes(y)).to_le_bytes();
                assert_eq!(both, std::array::from_fn(|i| x[i].max(y[i])));
            }
        }
    }
}
