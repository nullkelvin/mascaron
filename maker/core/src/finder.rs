//! Finds faces and their landmarks, the way MediaPipe's "face detection" and "face mesh" do.

use crate::img::{warp, Bytes, Flat, Look};
use crate::marks::{FINE_EYE_L, FINE_EYE_R, FINE_LIPS};
use crate::math::{self, atan2, cos, sin};
use crate::net::Net;

/// A found face: its box and its two eyes, in pixels.
#[derive(Clone)]
struct Found {
    score: f32,
    low: [f32; 2],
    high: [f32; 2],
    eyes: [f32; 4],
}

pub struct Finder {
    nets: Vec<Net>,
}

impl Finder {
    pub fn new(models: &[u8]) -> Self {
        Finder { nets: crate::net::read(models) }
    }

    /// `near`: the model for faces that fill much of the picture, or the one for all sizes. The best comes first.
    #[inline(never)]
    fn detect(&self, img: &Bytes, near: bool, least: f32) -> Vec<Found> {
        let net = &self.nets[near as usize];
        let (side, long) = (net.size.0, img.w.max(img.h) as f64);
        let step = long / side as f64;
        let corner = [(img.w as f64 - long) / 2.0, (img.h as f64 - long) / 2.0];
        let square = warp(img, &[[step, 0.0, corner[0]], [0.0, step, corner[1]]], side, side, Look::Line, true);
        let out = net.run(square.d.iter().map(|&v| v as f32 * (2.0 / 255.0) - 1.0).collect());
        // where each answer looks: rows and columns of the picture, some of them several times
        let grids: &[(usize, usize)] = if near { &[(8, 2), (16, 6)] } else { &[(4, 1)] };
        let mut places = Vec::new();
        for &(stride, times) in grids {
            let n = side / stride;
            for y in 0..n {
                for x in 0..n {
                    places.extend(std::iter::repeat_n([(x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32], times));
                }
            }
        }
        let mut found = Vec::new();
        for ((place, v), &score) in places.iter().zip(out[0].chunks_exact(16)).zip(&out[1]) {
            let score = (1.0 / (1.0 + math::exp(-score.clamp(-100.0, 100.0) as f64))) as f32;
            if score < least || !(v[2] >= 0.0 && v[3] >= 0.0) {
                continue;
            }
            let at = |x: f32, y: f32| [x / side as f32 + place[0], y / side as f32 + place[1]];
            let (mid, half) = (at(v[0], v[1]), [v[2] / side as f32 / 2.0, v[3] / side as f32 / 2.0]);
            let (a, b) = (at(v[4], v[5]), at(v[6], v[7]));
            found.push(Found { score, low: [mid[0] - half[0], mid[1] - half[1]], high: [mid[0] + half[0], mid[1] + half[1]], eyes: [a[0], a[1], b[0], b[1]] });
        }
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        // one face is found many times: take the average, better ones counting more
        let mut out = Vec::new();
        while !found.is_empty() {
            let best = found[0].clone();
            let (same, rest): (Vec<Found>, Vec<Found>) = found.into_iter().partition(|f| overlap(f, &best) > 0.3);
            found = rest;
            if same.is_empty() {
                break;
            }
            let all: f32 = same.iter().map(|f| f.score).sum();
            let mean = |get: &dyn Fn(&Found) -> f32| same.iter().map(|f| get(f) * f.score).sum::<f32>() / all;
            let px = |v: f32, axis: usize| (v as f64 * long + corner[axis]) as f32;
            out.push(Found {
                score: best.score,
                low: [0, 1].map(|k| px(mean(&|f| f.low[k]), k)),
                high: [0, 1].map(|k| px(mean(&|f| f.high[k]), k)),
                eyes: [0, 1, 2, 3].map(|k| px(mean(&|f| f.eyes[k]), k % 2)),
            });
        }
        out
    }

    /// Centre and size of each face, the biggest first.
    pub fn faces(&self, img: &Bytes, near: bool) -> Vec<[f64; 3]> {
        self.detect(img, near, if near { 0.5 } else { 0.6 })
            .iter()
            .map(|f| {
                let (w, h) = ((f.high[0] - f.low[0]) as f64, (f.high[1] - f.low[1]) as f64);
                [f.low[0] as f64 + w / 2.0, f.low[1] as f64 + h / 2.0, w.max(h)]
            })
            .collect()
    }

    /// 478 landmarks of the clearest face, in pixels.
    #[inline(never)]
    pub fn landmarks(&self, img: &Bytes) -> Option<Vec<[f64; 3]>> {
        let f = self.detect(img, true, 0.1).into_iter().next()?;
        let eyes = f.eyes.map(|v| v as f64);
        let r = atan2(eyes[3] - eyes[1], eyes[2] - eyes[0]);
        let (c, s) = (cos(r), sin(r));
        let mid = [(f.low[0] + f.high[0]) as f64 / 2.0, (f.low[1] + f.high[1]) as f64 / 2.0];
        let size = (f.high[0] - f.low[0]).max(f.high[1] - f.low[1]) as f64 * 1.5;
        let net = &self.nets[2];
        let side = net.size.0;
        let step = size / side as f64;
        let to_photo: Flat = [
            [c * step, -s * step, mid[0] - (c - s) * size / 2.0], //
            [s * step, c * step, mid[1] - (s + c) * size / 2.0],
        ];
        let square = warp(img, &to_photo, side, side, Look::Line, false);
        let out = net.run(square.d.iter().map(|&v| v as f32 * (1.0 / 255.0)).collect());
        if 1.0 / (1.0 + math::exp(-out[6][0] as f64)) <= 0.5 {
            return None;
        }
        let mut p: Vec<[f64; 3]> = out[0].chunks_exact(3).map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]).collect();
        for (values, ids) in [(&out[1], &FINE_LIPS[..]), (&out[2], &FINE_EYE_R[..]), (&out[3], &FINE_EYE_L[..])] {
            for (v, &i) in values.chunks_exact(2).zip(ids) {
                (p[i][0], p[i][1]) = (v[0] as f64, v[1] as f64);
            }
        }
        for (values, eye) in [(&out[4], &FINE_EYE_R[..16]), (&out[5], &FINE_EYE_L[..16])] {
            let z = eye.iter().map(|&i| p[i][2]).sum::<f64>() / 16.0;
            p.extend(values.chunks_exact(2).map(|v| [v[0] as f64, v[1] as f64, z]));
        }
        let place = |m: &[f64; 3], v: &[f64; 3]| m[0] * v[0] + m[1] * v[1] + m[2];
        Some(p.iter().map(|v| [place(&to_photo[0], v), place(&to_photo[1], v), v[2] * step]).collect())
    }
}

fn overlap(a: &Found, b: &Found) -> f32 {
    let area = |f: &Found| (f.high[0] - f.low[0]) * (f.high[1] - f.low[1]);
    let side = |k: usize| a.high[k].min(b.high[k]) - a.low[k].max(b.low[k]);
    let (w, h) = (side(0), side(1));
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    w * h / (area(a) + area(b) - w * h)
}
