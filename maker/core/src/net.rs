//! Runs MediaPipe's face models. They need only a handful of kinds of steps, so this small reader is enough.

use crate::math;

struct Step {
    kind: u8,
    inputs: Vec<usize>,
    shape: [usize; 4],
    ints: Vec<i32>,
    floats: Vec<f32>,
    weights: Vec<Vec<f32>>,
    /// values that no later step needs
    done: Vec<usize>,
}

pub struct Net {
    /// height, width of the picture that goes in
    pub size: (usize, usize),
    steps: Vec<Step>,
    outputs: Vec<usize>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (a, b) = self.0.split_at(N);
        self.0 = b;
        a.try_into().unwrap()
    }
    fn byte(&mut self) -> usize {
        self.take::<1>()[0] as usize
    }
    fn short(&mut self) -> usize {
        u16::from_le_bytes(self.take()) as usize
    }
    fn long(&mut self) -> usize {
        u32::from_le_bytes(self.take()) as usize
    }
}

/// A 16-bit number with a point, as the models store them.
fn half(h: u16) -> f32 {
    let (sign, e, m) = ((h as u32 & 0x8000) << 16, (h >> 10 & 31) as u32, (h & 1023) as u32);
    match e {
        0 => f32::from_bits(sign | 0x3f80_0000) * (m as f32) / 16_777_216.0,
        31 => f32::from_bits(sign | 0x7f80_0000 | m << 13),
        _ => f32::from_bits(sign | (e + 112) << 23 | m << 13),
    }
}

/// All models of models.bin: the finder for faces of any size, the one for near faces, and the landmarks.
pub fn read(data: &[u8]) -> Vec<Net> {
    let mut r = Reader(data);
    let (head, count) = (r.long(), r.long());
    let (head, numbers) = r.0.split_at(head);
    let (low, high) = numbers.split_at(count);
    let mut numbers = low.iter().zip(high).map(|(&l, &h)| half(u16::from_le_bytes([l, h])));
    let mut r = Reader(head);
    (0..r.long())
        .map(|_| {
            let first = [r.long(), r.long(), r.long(), r.long()];
            let (steps, outs) = (r.long(), r.long());
            let outputs: Vec<usize> = (0..outs).map(|_| r.long()).collect();
            let mut steps: Vec<Step> = (0..steps)
                .map(|_| {
                    let (kind, inputs, ints, floats, weights) = (r.byte() as u8, r.byte(), r.short(), r.short(), r.byte());
                    Step {
                        kind,
                        inputs: (0..inputs).map(|_| r.long()).collect(),
                        shape: [r.long(), r.long(), r.long(), r.long()],
                        ints: (0..ints).map(|_| r.long() as u32 as i32).collect(),
                        floats: (0..floats).map(|_| f32::from_bits(r.long() as u32)).collect(),
                        weights: (0..weights)
                            .map(|_| {
                                let n = r.long();
                                numbers.by_ref().take(n).collect()
                            })
                            .collect(),
                        done: Vec::new(),
                    }
                })
                .collect();
            let mut last = vec![0; steps.len() + 1];
            for (i, s) in steps.iter().enumerate() {
                for &v in &s.inputs {
                    last[v] = i;
                }
            }
            for (v, &i) in last.iter().enumerate() {
                if !outputs.contains(&v) {
                    steps[i].done.push(v);
                }
            }
            Net { size: (first[1], first[2]), steps, outputs }
        })
        .collect()
}

type Values = (Vec<f32>, [usize; 4]);

impl Net {
    /// The picture goes in as height x width x red, green, blue.
    pub fn run(&self, picture: Vec<f32>) -> Vec<Vec<f32>> {
        let mut values: Vec<Option<Values>> = vec![None; self.steps.len() + 1];
        values[0] = Some((picture, [1, self.size.0, self.size.1, 3]));
        for (i, s) in self.steps.iter().enumerate() {
            let get = |n: usize| values[s.inputs[n]].as_ref().unwrap();
            let (x, shape) = get(0);
            let mut out = match s.kind {
                0 => conv(x, shape, s),
                1 => depthwise(x, shape, s),
                2 => prelu(x, &s.weights[0]),
                3 => between(x, 0.0, f32::INFINITY),
                4 => plus(x, &get(1).0),
                5 => pad(x, shape, s),
                6 => max_pool(x, shape, s),
                7 => x.clone(),
                8 => (0..s.inputs.len()).flat_map(|n| get(n).0.iter().copied()).collect(),
                9 => resize(x, shape, s),
                10 => depth_to_space(x, shape, s),
                11 => x.iter().enumerate().map(|(i, v)| v * s.weights[0][i % s.weights[0].len()]).collect(),
                12 => marks_to_matrix(x, s),
                13 => crop(x, shape, &get(1).0, s),
                14 => move_marks(x, &get(1).0),
                _ => unreachable!(),
            };
            let act = match s.kind {
                0 | 1 => s.ints[6],
                4 => s.ints[0],
                _ => 0,
            };
            if act != 0 {
                out = between(&out, 0.0, if act == 3 { 6.0 } else { f32::INFINITY });
            }
            debug_assert_eq!(out.len(), s.shape.iter().product::<usize>());
            values[i + 1] = Some((out, s.shape));
            for &v in &s.done {
                values[v] = None;
            }
        }
        self.outputs.iter().map(|&v| values[v].take().unwrap().0).collect()
    }
}

/// Outputs are worked out this many at a time.
const LANES: usize = 8;

/// Add every input to every one of a few outputs, each time with its own weight.
#[inline(never)]
fn add_all(line: &[f32], weights: &[f32], sum: &mut [f32; LANES]) {
    let mut s = *sum;
    for (v, k) in line.iter().zip(weights.chunks_exact(LANES)) {
        for j in 0..LANES {
            s[j] += v * k[j];
        }
    }
    *sum = s;
}

/// Add to every output its own input times its own weight.
#[inline(never)]
fn add_each(out: &mut [f32], line: &[f32], weights: &[f32]) {
    for ((o, v), k) in out.iter_mut().zip(line).zip(weights) {
        *o += v * k;
    }
}

#[inline(never)]
fn conv(x: &[f32], shape: &[usize; 4], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, oh, ow, oc] = s.shape;
    let n = |i: usize| s.ints[i] as usize;
    let (fh, fw, sy, sx, top, left) = (n(0), n(1), n(2), n(3), n(4), n(5));
    let (weights, bias) = (&s.weights[0], &s.weights[1]);
    let mut out = vec![0.0; oh * ow * oc];
    // the weights again, sorted into groups of LANES outputs
    let blocks = oc.div_ceil(LANES);
    let inputs = fh * fw * c;
    let mut packed = vec![0.0f32; blocks * inputs * LANES];
    for (i, row) in weights.chunks_exact(oc).enumerate() {
        for (b, part) in row.chunks(LANES).enumerate() {
            packed[(b * inputs + i) * LANES..][..part.len()].copy_from_slice(part);
        }
    }
    for y in 0..oh {
        for xo in 0..ow {
            let o = &mut out[(y * ow + xo) * oc..][..oc];
            for (b, (o, bias)) in o.chunks_mut(LANES).zip(bias.chunks(LANES)).enumerate() {
                let mut sum = [0.0f32; LANES];
                sum[..bias.len()].copy_from_slice(bias);
                let part = &packed[b * inputs * LANES..][..inputs * LANES];
                for fy in 0..fh {
                    let yi = (y * sy + fy).wrapping_sub(top);
                    if yi >= h {
                        continue;
                    }
                    for fx in 0..fw {
                        let xi = (xo * sx + fx).wrapping_sub(left);
                        if xi >= w {
                            continue;
                        }
                        let part = &part[(fy * fw + fx) * c * LANES..][..c * LANES];
                        add_all(&x[(yi * w + xi) * c..][..c], part, &mut sum);
                    }
                }
                o.copy_from_slice(&sum[..o.len()]);
            }
        }
    }
    out
}

#[inline(never)]
fn depthwise(x: &[f32], shape: &[usize; 4], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, oh, ow, _] = s.shape;
    let n = |i: usize| s.ints[i] as usize;
    let (fh, fw, sy, sx, top, left) = (n(0), n(1), n(2), n(3), n(4), n(5));
    let mut out = vec![0.0; oh * ow * c];
    for y in 0..oh {
        for xo in 0..ow {
            let o = &mut out[(y * ow + xo) * c..][..c];
            o.copy_from_slice(&s.weights[1]);
            for fy in 0..fh {
                let yi = (y * sy + fy).wrapping_sub(top);
                if yi >= h {
                    continue;
                }
                for fx in 0..fw {
                    let xi = (xo * sx + fx).wrapping_sub(left);
                    if xi >= w {
                        continue;
                    }
                    add_each(o, &x[(yi * w + xi) * c..][..c], &s.weights[0][(fy * fw + fx) * c..][..c]);
                }
            }
        }
    }
    out
}

#[inline(never)]
fn plus(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(a, b)| a + b).collect()
}

#[inline(never)]
fn between(x: &[f32], low: f32, high: f32) -> Vec<f32> {
    x.iter().map(|v| v.clamp(low, high)).collect()
}

#[inline(never)]
fn prelu(x: &[f32], slope: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(x.len());
    for line in x.chunks_exact(slope.len()) {
        out.extend(line.iter().zip(slope).map(|(&v, a)| if v < 0.0 { v * a } else { v }));
    }
    out
}

#[inline(never)]
fn pad(x: &[f32], shape: &[usize; 4], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, _, ow, oc] = s.shape;
    let before = |axis: usize| s.ints[axis * 2] as usize;
    let mut out = vec![0.0; s.shape.iter().product()];
    for y in 0..h {
        for xi in 0..w {
            let at = ((y + before(1)) * ow + xi + before(2)) * oc + before(3);
            out[at..at + c].copy_from_slice(&x[(y * w + xi) * c..][..c]);
        }
    }
    out
}

#[inline(never)]
fn max_pool(x: &[f32], shape: &[usize; 4], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, oh, ow, _] = s.shape;
    let n = |i: usize| s.ints[i] as usize;
    let mut out = vec![f32::NEG_INFINITY; oh * ow * c];
    for y in 0..oh {
        for xo in 0..ow {
            let o = &mut out[(y * ow + xo) * c..][..c];
            for fy in 0..n(0) {
                for fx in 0..n(1) {
                    let (yi, xi) = ((y * n(2) + fy).wrapping_sub(n(4)), (xo * n(3) + fx).wrapping_sub(n(5)));
                    if yi < h && xi < w {
                        for (o, &v) in o.iter_mut().zip(&x[(yi * w + xi) * c..][..c]) {
                            *o = if v > *o { v } else { *o };
                        }
                    }
                }
            }
        }
    }
    out
}

#[inline(never)]
fn resize(x: &[f32], shape: &[usize; 4], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, oh, ow, _] = s.shape;
    let place = |at: usize, from: usize, to: usize| {
        let scale = if s.ints[0] != 0 && to > 1 { (from - 1) as f32 / (to - 1) as f32 } else { from as f32 / to as f32 };
        let p = if s.ints[1] != 0 { (at as f32 + 0.5) * scale - 0.5 } else { at as f32 * scale };
        let low = p.floor();
        let clip = |v: f32| (v.max(0.0) as usize).min(from - 1);
        (clip(low), clip(low + 1.0), p - low)
    };
    let mut out = Vec::with_capacity(oh * ow * c);
    for y in 0..oh {
        let (y0, y1, b) = place(y, h, oh);
        for xo in 0..ow {
            let (x0, x1, a) = place(xo, w, ow);
            for k in 0..c {
                let at = |y: usize, xi: usize| x[(y * w + xi) * c + k];
                out.push((at(y0, x0) * (1.0 - a) + at(y0, x1) * a) * (1.0 - b) + (at(y1, x0) * (1.0 - a) + at(y1, x1) * a) * b);
            }
        }
    }
    out
}

#[inline(never)]
fn depth_to_space(x: &[f32], shape: &[usize; 4], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, _, ow, oc] = s.shape;
    let b = s.ints[0] as usize;
    let mut out = vec![0.0; x.len()];
    for y in 0..h {
        for xi in 0..w {
            for by in 0..b {
                for bx in 0..b {
                    let from = (y * w + xi) * c + (by * b + bx) * oc;
                    let to = ((y * b + by) * ow + xi * b + bx) * oc;
                    out[to..to + oc].copy_from_slice(&x[from..from + oc]);
                }
            }
        }
    }
    out
}

/// Where a part of the face lies, from its landmarks: a matrix from places in the cut-out to places in the picture.
fn marks_to_matrix(marks: &[f32], s: &Step) -> Vec<f32> {
    let mark = |i: i32| (marks[i as usize * 3] as f64, marks[i as usize * 3 + 1] as f64);
    let (a, b) = (mark(s.ints[0]), mark(s.ints[1]));
    let f = |i: usize| s.floats[i] as f64;
    let r = f(0) - math::atan2(b.1 - a.1, b.0 - a.0);
    let (cos, sin) = (math::cos(r), math::sin(r));
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for &i in &s.ints[2..] {
        let (x, y) = mark(i);
        for (k, v) in [cos * x - sin * y, sin * x + cos * y].into_iter().enumerate() {
            low[k] = low[k].min(v);
            high[k] = high[k].max(v);
        }
    }
    let mid = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let (x, y) = (cos * mid[0] + sin * mid[1], -sin * mid[0] + cos * mid[1]);
    let (w, h) = (f(3), f(4));
    let (kx, ky) = (f(1) * (high[0] - low[0]) / w, f(2) * (high[1] - low[1]) / h);
    let m = [
        [cos * kx, sin * ky, 0.0, x - cos * kx * w / 2.0 - sin * ky * h / 2.0],
        [-sin * kx, cos * ky, 0.0, y + sin * kx * w / 2.0 - cos * ky * h / 2.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    m.iter().flatten().map(|&v| v as f32).collect()
}

#[inline(never)]
fn crop(x: &[f32], shape: &[usize; 4], m: &[f32], s: &Step) -> Vec<f32> {
    let [_, h, w, c] = *shape;
    let [_, oh, ow, _] = s.shape;
    let shift = |r: usize| m[r + 3] + m[r] * 0.5 + m[r + 1] * 0.5 - 0.5;
    let (dx, dy) = (shift(0), shift(4));
    let mut out = vec![0.0; oh * ow * c];
    for y in 0..oh {
        for xo in 0..ow {
            let px = m[0] * xo as f32 + m[1] * y as f32 + dx;
            let py = m[4] * xo as f32 + m[5] * y as f32 + dy;
            if !(px >= 0.0 && px <= (w - 1) as f32 && py >= 0.0 && py <= (h - 1) as f32) {
                continue;
            }
            let (x0, y0) = (px.floor(), py.floor());
            let (a, b) = (px - x0, py - y0);
            let (x0, y0) = (x0 as usize, y0 as usize);
            for k in 0..c {
                let at = |y: usize, xi: usize| if y < h && xi < w { x[(y * w + xi) * c + k] } else { 0.0 };
                let upper = (1.0 - a) * at(y0, x0) + a * at(y0, x0 + 1);
                let lower = (1.0 - a) * at(y0 + 1, x0) + a * at(y0 + 1, x0 + 1);
                out[(y * ow + xo) * c + k] = b * lower + (1.0 - b) * upper;
            }
        }
    }
    out
}

fn move_marks(x: &[f32], m: &[f32]) -> Vec<f32> {
    x.chunks_exact(2).flat_map(|p| [m[0] * p[0] + m[1] * p[1] + m[3], m[4] * p[0] + m[5] * p[1] + m[7]]).collect()
}
