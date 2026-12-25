//! Keep skin, drop hair: find the hair that falls on the face and paint skin over it.
//!
//! Nothing here is guessed by a trained model or left to chance, so the same photo always gives the same result.
//! Hair shows itself in two ways: it is made of thin lines side by side, and its colour starts suddenly, while light
//! and shade change slowly across skin.

use crate::chance::{Bell, Chance};
use crate::img::{self, *};
use crate::marks::{BROW_L, BROW_R, EYE_L, EYE_R, LIPS};
use crate::math::*;
use crate::photo::{FINE, S};
use crate::tree::Tree;

/// The outline through some landmarks, drawn on the canvas; `grow`: how much bigger than it is.
pub fn shape(points: &[V3], ids: &[usize], grow: f64) -> Mask {
    let n = ids.len() as f64;
    let mid = [0, 1].map(|k| ids.iter().map(|&i| points[i][k]).sum::<f64>() / n);
    let at = |i: usize, k: usize| round((mid[k] + (points[i][k] - mid[k]) * grow) * S as f64) as i64;
    polygon(FINE.0, FINE.1, &ids.iter().map(|&i| (at(i, 0), at(i, 1))).collect::<Vec<_>>())
}

/// A round brush, its radius in base pixels.
pub fn brush(r: f64) -> Vec<(i64, i64)> {
    disc((round(r * S as f64) as usize).max(1))
}

/// Give each free pixel the mean of its four neighbours, weighed by how alike they are. The fixed pixels keep their
/// value, and "pull" draws a free pixel towards the value that it has at first. The answer replaces that.
fn spread(free: &Mask, fixed: &Mask, values: &mut Img<f64>, alike: impl Fn(usize, usize) -> f64, pull: impl Fn(usize) -> f64) {
    let (w, h, c) = (free.w, free.h, values.c);
    let at: Vec<usize> = (0..w * h).filter(|&i| free.d[i]).collect();
    let n = at.len();
    let mut number = vec![u32::MAX; w * h];
    at.iter().enumerate().for_each(|(k, &i)| number[i] = k as u32);
    // for each free pixel: the sum of its weights, and those to the free ones before it (left, above) and after it (right, below)
    let mut total = vec![0.0; n];
    let mut near = vec![[(0u32, 0.0f64); 4]; n];
    let mut right = vec![0.0; n * c];
    for (k, &i) in at.iter().enumerate() {
        total[k] = pull(i);
        (0..c).for_each(|v| right[k * c + v] = total[k] * values.d[i * c + v]);
        let (x, y) = (i % w, i / w);
        let sides = [(x > 0, i.wrapping_sub(1)), (y > 0, i.wrapping_sub(w)), (x + 1 < w, i + 1), (y + 1 < h, i + w)];
        for (s, (there, j)) in sides.into_iter().enumerate() {
            if !there || !(free.d[j] || fixed.d[j]) {
                continue;
            }
            let f = alike(i, j);
            total[k] += f;
            if free.d[j] {
                near[k][s] = (number[j], f);
            } else {
                for v in 0..c {
                    right[k * c + v] += f * values.d[j * c + v];
                }
            }
        }
    }
    let net = Net { total, near };
    let inv = net.factors();
    for v in 0..c {
        let x = net.solve(&inv, (0..n).map(|k| right[k * c + v]).collect(), at.iter().map(|&i| values.d[i * c + v]).collect());
        at.iter().zip(&x).for_each(|(&i, &x)| values.d[i * c + v] = x);
    }
}

/// Free pixels, each tied to the ones next to it.
struct Net {
    total: Vec<f64>,
    /// left, above, right, below: which one, and how strongly
    near: Vec<[(u32, f64); 4]>,
}

impl Net {
    /// An incomplete factorisation that keeps the row sums: it gives a rough answer in one go.
    #[inline(never)]
    fn factors(&self) -> Vec<f64> {
        let (total, near) = (&self.total, &self.near);
        let n = total.len();
        let mut inv = vec![0.0; n];
        for k in 0..n {
            let mut d = total[k];
            for (j, f) in near[k][..2].iter().map(|&(j, f)| (j as usize, f)).filter(|n| n.1 != 0.0) {
                let rest = near[j][2].1 + near[j][3].1 - f;
                d -= f * (f + 0.97 * rest) * inv[j];
            }
            inv[k] = 1.0 / d.max(total[k] * 1e-3);
        }
        inv
    }

    #[inline(always)]
    fn pull(sides: &[(u32, f64)], x: &[f64]) -> f64 {
        sides.iter().map(|&(j, f)| if f != 0.0 { f * x[j as usize] } else { 0.0 }).sum()
    }

    #[inline(never)]
    fn times(&self, x: &[f64], out: &mut [f64]) {
        for (k, o) in out.iter_mut().enumerate() {
            *o = self.total[k] * x[k] - Self::pull(&self.near[k], x);
        }
    }

    #[inline(never)]
    fn guide(&self, inv: &[f64], r: &[f64], z: &mut [f64]) {
        for k in 0..z.len() {
            z[k] = (r[k] + Self::pull(&self.near[k][..2], z)) * inv[k];
        }
        for k in (0..z.len()).rev() {
            z[k] += Self::pull(&self.near[k][2..], z) * inv[k];
        }
    }

    /// Conjugate gradients, from a first guess `x`.
    fn solve(&self, inv: &[f64], right: Vec<f64>, mut x: Vec<f64>) -> Vec<f64> {
        let mut ap = vec![0.0; x.len()];
        self.times(&x, &mut ap);
        let mut r = right;
        let size = dots(&r, &r);
        add_part(&mut r, &ap, -1.0);
        let goal = dots(&r, &r).max(size) * 1e-18;
        let mut z = vec![0.0; x.len()];
        self.guide(inv, &r, &mut z);
        let mut p = z.clone();
        let mut rz = dots(&r, &z);
        for _ in 0..3000 {
            if dots(&r, &r) <= goal {
                break;
            }
            self.times(&p, &mut ap);
            let step = rz / dots(&p, &ap);
            add_part(&mut x, &p, step);
            add_part(&mut r, &ap, -step);
            self.guide(inv, &r, &mut z);
            let new = dots(&r, &z);
            let keep = new / rz;
            p.iter_mut().zip(&z).for_each(|(p, z)| *p = z + keep * *p);
            rz = new;
        }
        x
    }
}

#[inline(never)]
fn dots(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

#[inline(never)]
fn add_part(a: &mut [f64], b: &[f64], f: f64) {
    a.iter_mut().zip(b).for_each(|(a, b)| *a += b * f);
}

/// How strongly each pixel is part of a thin line, dark or light, much longer than a freckle; and how many such lines
/// there are around it.
#[inline(never)]
fn lines(img: &Bytes, allowed: &Mask) -> (Floats, Floats) {
    let grey = img.d.chunks_exact(3).map(|p| {
        let g = (p[0] as f64 * 0.299 + p[1] as f64 * 0.587 + p[2] as f64 * 0.114) / 255.0;
        (ln(g + 0.04) * 60.0 + 200.0).clamp(0.0, 255.0) as u8 // as clear in the shade as in the light
    });
    let grey = Bytes { w: img.w, h: img.h, c: 1, d: grey.collect() };
    let bar = |deg: f64, n: i64| -> Vec<(i64, i64)> {
        let half = (n / 2) as f64;
        let (dx, dy) = (cos(deg.to_radians()) * half, sin(deg.to_radians()) * half);
        let end = |f: f64| (round(half + f * dx) as i64, round(half + f * dy) as i64);
        img::line(end(-1.0), end(1.0)).into_iter().map(|(x, y)| (x - n / 2, y - n / 2)).collect()
    };
    let mut line = Bytes::new(img.w, img.h, 1);
    for deg in (0..180).step_by(15).map(|d| d as f64) {
        let (across, along) = (bar(deg + 90.0, 9), bar(deg, 17));
        for dark in [true, false] {
            let thin = if dark { close(&grey, &across).with(&grey, |a, b| a.saturating_sub(b)) } else { grey.with(&open(&grey, &across), |a, b| a.saturating_sub(b)) };
            line.d.iter_mut().zip(&open(&thin, &along).d).for_each(|(a, &b)| *a = (*a).max(b));
        }
    }
    let line = line.with(allowed, |v, ok| if ok { v.min(20) as f32 } else { 0.0 });
    let share = blur(&allowed.floats(), 4.0);
    let around = blur(&line, 4.0).with(&share, |a, b| a / b.max(0.2));
    (line, around)
}

/// Which free pixels belong to the hair. Skin spreads from the middle of the face and hair from outside it. Both pass
/// slow changes, such as shade, much more easily than sudden ones.
#[inline(never)]
fn hairy(img: &Bytes, strands: &Floats, skin: &Mask, ring: &Mask, free: &Mask) -> Mask {
    let lab = lab(&middle(img, &skin.or(ring).or(free)), [1.0, 1.6, 1.2]);
    let colour = |i: usize| [lab.d[i * 3] as f64, lab.d[i * 3 + 1] as f64, lab.d[i * 3 + 2] as f64];
    let mut chance = Chance::new(11);
    let mut some = |m: &Mask| {
        let all: Vec<usize> = (0..m.d.len()).filter(|&i| m.d[i]).collect();
        Tree::new(&chance.shuffled(all.len()).iter().take(6000).map(|&k| colour(all[k])).collect::<Vec<_>>())
    };
    let away = |tree: &Tree<3>, i: usize| tree.close(colour(i), 6).iter().map(|n| n.0).sum::<f64>() / 6.0;
    let mut out = Mask::new(img.w, img.h, 1);
    if skin.count() < 6 {
        return out;
    }
    // ears, neck and forehead also lie outside the outline: only what doesn't look like this skin is surely hair
    let like_skin = some(skin);
    let mut hair = ring.clone();
    for i in 0..hair.d.len() {
        hair.d[i] = ring.d[i] && (strands.d[i] > 7.0 || away(&like_skin, i) > 6.0);
    }
    let hair = wear(&hair, &square(3), false);
    if hair.count() < 300 {
        return out;
    }
    let like_hair = some(&hair);
    let fixed = skin.or(&hair);
    let free = free.or(ring).and(&fixed.not());
    let mut share = hair.map(|v| v as u8 as f64);
    for i in (0..free.d.len()).filter(|&i| free.d[i]) {
        let lean = (away(&like_skin, i) - away(&like_hair, i)).clamp(-4.0, 4.0) + ((strands.d[i] as f64 - 3.5) * 2.0).clamp(-3.0, 8.0);
        share.d[i] = 1.0 / (1.0 + exp(-lean));
    }
    let alike = |a: usize, b: usize| {
        let d = (0..3).map(|k| (lab.d[a * 3 + k] - lab.d[b * 3 + k]) as f64).map(|d| d * d).sum::<f64>();
        let s = (strands.d[a] - strands.d[b]) as f64;
        exp(-(d + s * s * 4.0) / 8.0) + 1e-5
    };
    spread(&free, &fixed, &mut share, alike, |i| 0.002 + 0.04 * ((strands.d[i] as f64 - 3.5) / 4.0).clamp(0.0, 1.0));
    for (o, &v) in out.d.iter_mut().zip(&share.d) {
        *o = v > 0.5;
    }
    out
}

/// Hair can cover the end of a brow, where it can't be told apart. Its border runs on there: join it up from both sides.
fn bridge(start: &[f64], blocked: &[bool]) -> Vec<f64> {
    let (mut out, n) = (start.to_vec(), start.len());
    for i in (0..n).filter(|&i| blocked[i] && !blocked[(i + n - 1) % n]) {
        let mut j = i;
        while blocked[j % n] && j - i < n / 6 {
            j += 1;
        }
        let (r0, r1) = (start[(i + n - 1) % n], start[j % n]);
        if !blocked[j % n] && r0.is_finite() && r1.is_finite() {
            for k in i..j {
                out[k % n] = out[k % n].min(r0 + (r1 - r0) * (k - i + 1) as f64 / (j - i + 1) as f64);
            }
        }
    }
    out
}

/// Every layer times a picture of one layer.
#[inline(never)]
fn weighed(img: &Floats, w: &Floats) -> Floats {
    let mut out = img.clone();
    each(out.d.len(), |j| out.d[j] *= w.d[j / img.c]);
    out
}

/// Fill unknown pixels smoothly from the known ones, coarse to fine.
#[inline(never)]
fn smooth_fill(img: &Floats, known: &Mask) -> Floats {
    let w = known.floats();
    let mut levels = vec![(weighed(img, &w), w)];
    while levels[levels.len() - 1].1.w.min(levels[levels.len() - 1].1.h) > 4 {
        let (c, w) = &levels[levels.len() - 1];
        levels.push((down(c), down(w)));
    }
    let share = |c: &Floats, w: &Floats| weighed(c, &w.map(|w| 1.0 / w.max(1e-6)));
    let (c, w) = levels.pop().unwrap();
    let mut out = share(&c, &w);
    while let Some((c, w)) = levels.pop() {
        let wide = up(&out, c.w, c.h);
        out = share(&c, &w);
        for ((o, u), &w) in out.d.chunks_exact_mut(c.c).zip(wide.d.chunks_exact(c.c)).zip(&w.d) {
            let a = w.clamp(0.0, 1.0);
            for (o, u) in o.iter_mut().zip(u) {
                *o = if a > 1e-3 { *o * a } else { 0.0 } + u * (1.0 - a);
            }
        }
    }
    out
}

/// Fill the hole like a skin stretched from its rim, so there is no seam and the shade at the rim carries on.
/// Also tells how much the known skin varies from pixel to pixel.
#[inline(never)]
fn stretch(img: &Floats, known: &Mask, hole: &Mask) -> (Floats, f64) {
    let part = known.floats();
    let w = blur(&part, 3.0).map(|w| 1.0 / w.max(1e-4));
    let even = weighed(&blur(&weighed(img, &part), 3.0), &w);
    let mut out = smooth_fill(img, known);
    let mut values = even.map(|v| v as f64);
    for i in (0..hole.d.len()).filter(|&i| hole.d[i]) {
        for k in 0..3 {
            values.d[i * 3 + k] = out.d[i * 3 + k] as f64;
        }
    }
    spread(hole, known, &mut values, |_, _| 1.0, |_| 1e-6);
    for i in (0..hole.d.len()).filter(|&i| hole.d[i]) {
        (0..3).for_each(|k| out.d[i * 3 + k] = values.d[i * 3 + k] as f32);
    }
    let mut varies: Vec<f64> = (0..known.d.len())
        .filter(|&i| known.d[i])
        .map(|i| (0..3).map(|k| (img.d[i * 3 + k] / even.d[i * 3 + k].max(1.0) - 1.0).abs() as f64).sum::<f64>() / 3.0)
        .collect();
    (out, median(&mut varies))
}

/// Fine irregular spots around 0, and how much they vary.
#[inline(never)]
fn grain() -> (Floats, f64) {
    let (mut chance, bell) = (Chance::new(5), Bell::new());
    let grain = blur(&Floats { w: FINE.0, h: FINE.1, c: 1, d: (0..FINE.0 * FINE.1).map(|_| bell.draw(&mut chance) as f32).collect() }, 2.2);
    let n = grain.d.len() as f64;
    let mid = grain.d.iter().map(|&v| v as f64).sum::<f64>() / n;
    let varies = (grain.d.iter().map(|&v| (v as f64 - mid) * (v as f64 - mid)).sum::<f64>() / n).sqrt();
    (grain, varies)
}

/// For each pixel its direction from the middle of the face, in half degrees, and how far it is.
#[inline(never)]
fn around(w: usize, h: usize, mid: [f64; 2]) -> (Vec<u16>, Vec<f64>) {
    (0..w * h)
        .map(|i| {
            let (dx, dy) = ((i % w) as f64 - mid[0], (i / w) as f64 - mid[1]);
            ((atan2(dy, dx).to_degrees().rem_euclid(360.0) * 2.0) as u16 % WAYS as u16, hypot(dx, dy))
        })
        .unzip()
}
const WAYS: usize = 720;

/// Colours with skin in place of hair and of whatever the photo cuts off, and the share of the face that was hair.
#[inline(never)]
pub fn clean(colours: Bytes, inside: &Mask, points: &[V3], face: &Mask, keep_hair: bool) -> (Bytes, f64) {
    let p = points;
    let tiny = shrink(&colours, colours.w / 2, colours.h / 2);
    let area = |ids: &[usize], room: f64| half(&grow(&shape(p, ids, 1.0), &brush(room)));
    let brows = area(&BROW_R, 2.4).or(&area(&BROW_L, 2.4));
    let features = area(&EYE_R, 4.0).or(&area(&EYE_L, 4.0)).or(&area(&LIPS, 2.0)).or(&brows);
    let (on_face, inside_s) = (half(face), half(inside));
    let (w, h) = (tiny.w, tiny.h);
    let place = |i: usize| ((i % w) as f64 / (S / 2) as f64, (i / w) as f64 / (S / 2) as f64);
    let scaled = |m: &Mask| depth_in(m).map(|v| v as f64 / (S / 2) as f64).d;
    let (from_edge, to_edge) = (scaled(&on_face), scaled(&on_face.not()));
    let eyes_y = (p[33][1] + p[263][1]) / 2.0;
    let mouth_y = (p[61][1] + p[291][1]) / 2.0;
    let mask = |f: &dyn Fn(usize) -> bool| Mask { w, h, c: 1, d: (0..w * h).map(f).collect() };

    // Hair can only be above the eyes or near the sides, and it always reaches in from the edge.
    let zone = mask(&|i| {
        let y = place(i).1;
        let near = y < eyes_y - 6.0 || (y < mouth_y && from_edge[i] < 24.0) || (y < mouth_y + 16.0 && from_edge[i] < 10.0);
        near && on_face.d[i] && inside_s.d[i]
    });
    let sure = mask(&|i| {
        let (x, y) = place(i);
        let between = hypot(x - p[9][0], y - p[9][1]) < 7.0;
        on_face.d[i] && inside_s.d[i] && !features.d[i] && (!zone.d[i] || between)
    });
    // the folds of the eyelids are thin lines, too
    let mut lids = features.clone();
    for ids in [[&BROW_R[..], &EYE_R[..]].concat(), [&BROW_L[..], &EYE_L[..]].concat()] {
        let round = hull(&ids.iter().map(|&i| [p[i][0], p[i][1]]).collect::<Vec<_>>());
        lids = lids.or(&area(&round.iter().map(|&k| ids[k]).collect::<Vec<_>>(), 2.0));
    }
    let (line, strands) = lines(&tiny, &inside_s.and(&lids.not()));
    // brows and lashes are as dark as hair: paint them over before comparing colours
    let plain = smooth_fill(&tiny.map(|v| v as f32), &on_face.and(&inside_s).and(&features.not()));
    let mut work = tiny.clone();
    for i in (0..w * h).filter(|&i| features.d[i] && on_face.d[i]) {
        for k in 0..3 {
            work.d[i * 3 + k] = plain.d[i * 3 + k].clamp(0.0, 255.0) as u8;
        }
    }
    let close = |i: usize| inside_s.d[i] && to_edge[i] < 24.0;
    let ring = mask(&|i| close(i) && to_edge[i] > 1.0 && place(i).1 < mouth_y + 12.0);
    let free = mask(&|i| close(i) && !sure.d[i] && place(i).1 < mouth_y + 20.0);
    let hairy = hairy(&work, &strands, &sure, &ring, &free).and(&zone).and(&features.not());
    let firm = grow(&wear(&hairy, &square(3), false), &square(3));
    let edge = |d: f64| mask(&|i| from_edge[i] < d);
    let mut hair = parts(&firm.or(&hairy.and(&edge(2.5))), &edge(1.5), 15);

    // hair hangs in from outside: whatever lies beyond it, seen from the middle of the face, is hair too
    let c = [0, 1].map(|k| (p[33][k] + p[263][k] + p[4][k]) / 3.0 * (S / 2) as f64);
    let (turn, away) = around(w, h, c);
    let turn = |i: usize| turn[i] as usize;
    let furthest = |m: &Mask| {
        let mut r = vec![0.0f64; WAYS];
        (0..w * h).filter(|&i| m.d[i]).for_each(|i| r[turn(i)] = r[turn(i)].max(away[i]));
        r
    };
    let mut start = vec![f64::INFINITY; WAYS];
    (0..w * h).filter(|&i| hair.d[i]).for_each(|i| start[turn(i)] = start[turn(i)].min(away[i]));
    let start: Vec<f64> = (0..WAYS).map(|k| start[k].min(start[(k + 1) % WAYS].min(start[(k + WAYS - 1) % WAYS]) + 2.0)).collect();
    let (brow_end, face_end) = (furthest(&brows.and(&on_face)), furthest(&on_face));
    let blocked: Vec<bool> = (0..WAYS).map(|k| brow_end[k] > 0.0 && start[k].min(face_end[k]) - brow_end[k] < 5.0).collect();
    let start = bridge(&start, &blocked);
    let beyond = |i: usize, by: f64| away[i] >= start[turn(i)] - by;
    hair = mask(&|i| hair.d[i] || zone.d[i] && (!features.d[i] || brows.d[i]) && beyond(i, 0.0));
    let wide = grow(&hair, &square(7));
    hair = mask(&|i| wide.d[i] && (!features.d[i] || brows.d[i] && beyond(i, 2.0)));
    // and single strands that hang from the hair or from the edge
    let single = grow(&mask(&|i| line.d[i] > 8.0 && zone.d[i] && !lids.d[i]), &square(3));
    hair = hair.or(&parts(&single, &hair.or(&edge(2.0)), 60));
    let share = hair.and(&on_face).count() as f64 / on_face.count().max(1) as f64;
    if keep_hair {
        hair.d.fill(false);
    }

    let hole = hair.or(&inside_s.not()).and(&grow(&on_face, &square(9)));
    let known = mask(&|i| on_face.d[i] && !features.d[i] && !hair.d[i] && inside_s.d[i]);
    let core = wear(&known, &square(3), false);
    if core.count() < 500 || hole.count() == 0 {
        return (colours, share);
    }
    let rim = grow(&hole, &square(3));
    let hole = mask(&|i| hole.d[i] || known.d[i] && !core.d[i] && rim.d[i]);
    let (fill, rough) = stretch(&tiny.map(|v| v as f32), &core, &mask(&|i| hole.d[i] || on_face.d[i] && !core.d[i]));
    // skin is never perfectly even: give the new skin as much variation as the rest of this face has
    let (grain, varies) = grain();
    let much = ((rough * 1.5).min(0.035) / varies) as f32;
    let fill = weighed(&enlarge(&fill, FINE.0, FINE.1, true), &grain.map(|g| 1.0 + g * much));
    let keep = double(&features.and(&hair.not())).and(inside);
    let cover = blur(&enlarge(&hole.floats(), FINE.0, FINE.1, false).with(&keep, |v, k| if k { 0.0 } else { v }), 2.5);
    let mut out = colours;
    each(out.d.len(), |j| {
        let a = cover.d[j / 3];
        if a > 0.0 {
            out.d[j] = to_byte(out.d[j] as f32 * (1.0 - a) + fill.d[j] * a);
        }
    });
    (out, share)
}
