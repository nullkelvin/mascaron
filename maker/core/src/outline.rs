//! Move the found jaw line onto the jaw in the photo.
//!
//! The landmark finder draws every jaw a little towards an average one. The photo knows better: along the outline from
//! ear to chin to ear, skin ends where its colour suddenly changes to neck, hair or background.

use crate::img::*;
use crate::library::library;
use crate::marks::{EYE_L, EYE_R, LIPS};
use crate::math::*;
use crate::photo::S;
use crate::tree::Tree;

/// Base pixels: how finely, how far inwards and how far outwards to look.
const STEP: f64 = 0.25;
const IN: f64 = 2.0;
const OUT: f64 = 7.0;
/// The outline in this many steps, about one per base pixel.
const N: usize = 360;

/// Landmarks with the lower outline on the jaw, and the skin next to it moved along.
#[inline(never)]
pub fn follow_jaw(colours: &Bytes, inside: &Mask, points: &[V3]) -> Vec<V3> {
    let ring: Vec<[f64; 2]> = library().oval.iter().map(|&i| [points[i][0], points[i][1]]).collect();
    let eyes_y = (points[33][1] + points[263][1]) / 2.0;
    // a closed smooth line through the outline points
    let mut along = vec![0.0];
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        along.push(along[along.len() - 1] + hypot(b[0] - a[0], b[1] - a[1]));
    }
    let axis = |k: usize| -> Vec<f64> {
        let ys: Vec<f64> = ring.iter().chain(&ring[..1]).map(|p| p[k]).collect();
        let v: Vec<f64> = (0..N).map(|i| interp(i as f64 * along[along.len() - 1] / N as f64, &along, &ys)).collect();
        round_blur(&v, 2.0).iter().zip(&v).map(|(b, v)| 0.3 * v + 0.7 * b).collect()
    };
    let line = [axis(0), axis(1)];
    let ahead = |v: &[f64]| round_blur(&(0..N).map(|i| v[(i + 2) % N] - v[(i + N - 2) % N]).collect::<Vec<_>>(), 4.0);
    let (tx, ty) = (ahead(&line[0]), ahead(&line[1]));
    let mut normal: Vec<[f64; 2]> = tx.iter().zip(&ty).map(|(&x, &y)| [y / hypot(x, y), -x / hypot(x, y)]).collect();
    let mid = [mean(&line[0]), mean(&line[1])];
    if (0..N).map(|i| (line[0][i] - mid[0]) * normal[i][0] + (line[1][i] - mid[1]) * normal[i][1]).sum::<f64>() < 0.0 {
        normal.iter_mut().for_each(|n| *n = [-n[0], -n[1]]);
    }
    let below: Vec<usize> = (0..N).filter(|&i| line[1][i] > eyes_y + 18.0).collect();
    if below.len() < 10 {
        return points.to_vec();
    }
    // in one piece, from ear to ear: start after the biggest gap
    let gap = |k: usize| if k + 1 < below.len() { below[k + 1] - below[k] } else { below[0] + N - below[k] };
    let widest = (0..below.len()).fold(0, |b, k| if gap(k) > gap(b) { k } else { b });
    let using: Vec<usize> = (1..=below.len()).map(|k| below[(widest + k) % below.len()]).collect();

    // colours along each outward line
    let count = ((OUT + IN + 3.0) / STEP) as usize + 1;
    let off: Vec<f64> = (0..count).map(|j| -IN - 1.5 + j as f64 * STEP).collect();
    let mut map = Floats::new(count, using.len(), 2);
    for (row, &i) in map.d.chunks_exact_mut(count * 2).zip(&using) {
        for (p, o) in row.chunks_exact_mut(2).zip(&off) {
            for k in 0..2 {
                p[k] = ((line[k][i] + normal[i][k] * o) * S as f64 - 0.5) as f32;
            }
        }
    }
    let rays = remap(&lab(&blur_bytes(colours, 0.35 * S as f64), [1.0, 1.4, 1.4]), &map, Look::Line, false);
    let there = remap(&inside.floats(), &map, Look::Line, false);
    let d = round(0.75 / STEP) as usize;
    let mut change = Floats::new(count, using.len(), 1);
    for y in 0..using.len() {
        for x in d..count - d {
            if there.d[y * count + x] > 0.99 {
                let (a, b) = (rays.px(x - d, y), rays.px(x + d, y));
                change.d[y * count + x] = (0..3).map(|k| (b[k] - a[k]) * (b[k] - a[k])).sum::<f32>().sqrt();
            }
        }
    }
    let change = sums(&change, &[1.0], &bell(1.5, 2));

    // the best line through those changes: a clear edge, the first one met on the way out, and no jumps
    let first = round(1.5 / STEP) as usize;
    let n = count - 2 * first;
    let o = &off[first..count - first];
    let reach = (1.5 / STEP) as usize;
    let (mut cost, mut clear) = (Vec::new(), Vec::new());
    for y in 0..using.len() {
        let c: Vec<f64> = change.row(y)[first..count - first].iter().map(|&v| v as f64).collect();
        let mut passed = 0.0;
        for x in 0..n {
            let peak = c[x.saturating_sub(reach)..(x + reach + 1).min(n)].iter().copied().fold(0.0, f64::max);
            let near = c[x] / peak.max(1e-6); // the middle of an edge, not its start
            let edge = ((c[x] - 5.0) / 20.0).clamp(0.0, 1.0) * near * near;
            clear.push(edge);
            cost.push(-edge + 0.012 * passed + 0.02 * o[x].abs());
            passed += if c[x] < peak { 0.0 } else { (c[x] - 9.0).max(0.0) * 4.0 };
        }
    }
    let slope = |a: usize, b: usize| {
        let d = (o[a] - o[b]).abs();
        0.5 * d * d.sqrt()
    };
    let mut best = cost[..n].to_vec();
    let mut back: Vec<Vec<usize>> = Vec::new();
    for row in cost[n..].chunks_exact(n) {
        let from: Vec<usize> = (0..n).map(|x| (1..n).fold(0, |b, k| if best[k] + slope(x, k) < best[b] + slope(x, b) { k } else { b })).collect();
        best = (0..n).map(|x| row[x] + best[from[x]] + slope(x, from[x])).collect();
        back.push(from);
    }
    let mut path = vec![(1..n).fold(0, |b, k| if best[k] < best[b] { k } else { b })];
    for from in back.iter().rev() {
        path.push(from[path[path.len() - 1]]);
    }
    path.reverse();
    let mut by = vec![0.0; N];
    for (y, (&i, &x)) in using.iter().zip(&path).enumerate() {
        by[i] = o[x] * smoothstep(clear[y * n + x] / 0.35) * smoothstep((line[1][i] - eyes_y - 18.0) / 14.0);
    }
    let by = round_blur(&by, 5.0);

    let tree = Tree::new(&(0..N).map(|i| [line[0][i], line[1][i]]).collect::<Vec<_>>());
    let mut out = points.to_vec();
    for (i, p) in out[..468].iter_mut().enumerate() {
        if LIPS.contains(&i) || EYE_R.contains(&i) || EYE_L.contains(&i) {
            continue;
        }
        let (far, near) = tree.closest([p[0], p[1]]);
        let fade = smoothstep(1.0 - far / 24.0) * by[near];
        p[0] += normal[near][0] * fade;
        p[1] += normal[near][1] * fade;
    }
    out
}

/// Even out values around a closed line.
#[inline(never)]
fn round_blur(v: &[f64], sigma: f64) -> Vec<f64> {
    let n = v.len();
    let k: Vec<f64> = (0..n).map(|i| i.min(n - i) as f64 / sigma).map(|d| if d > 9.0 { 0.0 } else { exp(-0.5 * d * d) }).collect();
    let all: f64 = k.iter().sum();
    (0..n).map(|i| (0..n).filter(|&j| k[j] != 0.0).map(|j| v[(i + n - j) % n] * k[j]).sum::<f64>() / all).collect()
}
