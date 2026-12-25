//! See a turned head from the front, and complete the side that the camera hardly saw.
//!
//! When a head turns, its far cheek curves out of sight long before the ear, while the near one is seen in full. So turn
//! the landmarks to the front and compare each place with its twin on the other side. Where the photo shows the twin much
//! better, take the shape and the skin from there. The light stays that of the side it goes to.

use crate::expression::fit;
use crate::img::*;
use crate::library::library;
use crate::marks::*;
use crate::math::*;
use crate::photo::{CAMERA, FACE_H, FINE, HEIGHT, S, WIDTH};
use crate::sheet::Sheet;
use crate::skin::{brush, shape};

/// Where the landmarks' depth starts, in base pixels.
pub const DEPTH: f64 = 28.0;

pub struct Front {
    pub colours: Bytes,
    pub points: Vec<V3>,
    pub hollow: Floats,
    /// of the head in the photo
    pub angles: V3,
}

/// How squarely each landmark's skin faces the camera, 0 (edge-on or hidden) to 1, on a head turned like this.
#[inline(never)]
fn seen_from(how: &M3) -> Vec<f64> {
    let lib = library();
    let (head, n) = (&lib.head, lib.head.len());
    let edge = |k: usize| head.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v[k]), h.max(v[k])));
    let inner = [0.0, head.iter().map(|v| v[1]).sum::<f64>() / n as f64, edge(2).0 - (edge(0).1 - edge(0).0) / 2.0];
    let mut out = vec![[0.0; 3]; n];
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); n];
    for t in &lib.triangles {
        let [a, b, c] = t.map(|i| head[i]);
        let mut flat = cross(sub(b, a), sub(c, a));
        if dot(flat, sub(a, inner)) < 0.0 {
            flat = scale(flat, -1.0);
        }
        for &i in t {
            out[i] = add(out[i], flat);
            near[i].extend(t);
        }
    }
    near.iter_mut().for_each(|v| {
        v.sort_unstable();
        v.dedup();
    });
    out.iter_mut().for_each(|v| *v = unit(*v));
    for _ in 0..6 {
        // the broad shape counts, not every fold
        out = (0..n).map(|i| if near[i].is_empty() { out[i] } else { unit(scale(near[i].iter().fold([0.0; 3], |s, &k| add(s, out[k])), 1.0 / near[i].len() as f64)) }).collect();
    }
    (0..n).map(|i| turn(how, unit(add(out[i], mirror(out[lib.twins[i]]))))[2].clamp(0.0, 1.0)).collect()
}

/// Turning up or down by this angle.
pub fn nod(angle: f64) -> M3 {
    [[1.0, 0.0, 0.0], [0.0, cos(angle), -sin(angle)], [0.0, sin(angle), cos(angle)]]
}

/// Colours, landmarks and hollows as if the photo had been taken from the front.
#[inline(never)]
pub fn face_front(colours: Bytes, points: Vec<V3>, hollow: Floats, face: &Mask) -> Front {
    let k = 2000.0 / (points[CHIN][1] - points[TOP][1]);
    let middle = [points[..468].iter().map(|p| p[0]).sum::<f64>() / 468.0, (points[TOP][1] + points[CHIN][1]) / 2.0, DEPTH];
    let v: Vec<V3> = points.iter().map(|&p| sub(p, middle)).map(|d| [d[0] * k, -d[1] * k, -d[2] * k]).collect();
    let pose = fit(&v[..468]);
    let angles = pose.angles();
    let twins = &library().twins;
    let seen = seen_from(&pose.turn);
    // shape, and colour
    let (mut borrow, mut paint) = (vec![0.0; 468], vec![0.0; 468]);
    for i in 0..468 {
        // eyes and lips are always seen well, and a little uneven in everyone
        if !(EYE_R.contains(&i) || EYE_L.contains(&i) || LIP_RINGS.contains(&i)) {
            let worse = seen[twins[i]] - seen[i];
            borrow[i] = smoothstep((worse - 0.1) / 0.15);
            paint[i] = smoothstep((worse - 0.08) / 0.09);
        }
    }
    if borrow.iter().all(|&b| b < 0.3) {
        return Front { colours, points, hollow, angles };
    }

    // to the front, along the photo's lines of sight; the nod stays, as one photo doesn't show it reliably
    let straight = times(&nod(angles[1].to_radians()), &flip(&pose.turn));
    let mut v: Vec<V3> = v.iter().map(|p| (p, 1.0 - p[2] / CAMERA)).map(|(p, f)| turn(&straight, [p[0] * f, p[1] * f, p[2]])).collect();
    // the plane between the two halves: the one that maps the well-seen middle of the face best onto itself
    let trust: Vec<f64> = (0..468).map(|i| seen[i].min(seen[twins[i]])).map(|t| t * t).collect();
    let all: f64 = trust.iter().sum();
    for _ in 0..3 {
        let b: Vec<V3> = twins.iter().map(|&t| mirror(v[t])).collect();
        let centre = |v: &[V3]| (0..468).fold([0.0; 3], |c, i| add(c, scale(v[i], trust[i] / all)));
        let (ca, cb) = (centre(&v), centre(&b));
        let mut m = [[0.0; 3]; 3];
        for i in 0..468 {
            let (there, here) = (sub(v[i], ca), sub(b[i], cb));
            for j in 0..3 {
                for k in 0..3 {
                    m[j][k] += trust[i] * there[j] * here[k];
                }
            }
        }
        let r = best_turn(&m); // brings the mirrored face onto the face
        let a = atan2(r[0][2], r[2][2]) / 2.0;
        let back = [[cos(a), 0.0, -sin(a)], [0.0, 1.0, 0.0], [sin(a), 0.0, cos(a)]];
        v.iter_mut().for_each(|p| *p = turn(&back, *p));
        let off = (0..468).map(|i| trust[i] * (v[i][0] + v[twins[i]][0])).sum::<f64>() / (2.0 * all);
        v.iter_mut().for_each(|p| p[0] -= off);
    }
    let old = v.clone();
    for i in 0..468 {
        v[i] = add(scale(old[i], 1.0 - borrow[i]), scale(mirror(old[twins[i]]), borrow[i]));
    }

    let v: Vec<V3> = v.iter().map(|p| (p, 1.0 - p[2] / CAMERA)).map(|(p, f)| [p[0] / f, p[1] / f, p[2]]).collect();
    let f = FACE_H / (v[TOP][1] - v[CHIN][1]);
    let mut new: Vec<V3> = v.iter().map(|p| [p[0] * f, -p[1] * f, -p[2] * f]).collect();
    let mid = |k: usize| new[..468].iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[k]), h.max(p[k])));
    let to = [WIDTH as f64 / 2.0 - (mid(0).0 + mid(0).1) / 2.0, HEIGHT as f64 / 2.0 - (mid(1).0 + mid(1).1) / 2.0, DEPTH];
    new.iter_mut().for_each(|p| *p = add(*p, to));

    // every pixel's place in the photo: its own, and that of its twin
    let at: Vec<[f64; 2]> = new[..468].iter().map(|p| [p[0], p[1]]).collect();
    let places: Vec<f64> = (0..468).flat_map(|i| [points[i][0], points[i][1], points[twins[i]][0], points[twins[i]][1]]).collect();
    let fine = |m: &Floats| warp(m, &[[1.0 / S as f64, 0.0, 0.0], [0.0, 1.0 / S as f64, 0.0]], FINE.0, FINE.1, Look::Line, false);
    let map = fine(&Sheet::new(at.clone(), &places, |_| 2.0).draw(WIDTH, HEIGHT)).map(|v| v * S as f32);
    let half = |from: usize| Floats { w: map.w, h: map.h, c: 2, d: map.d.chunks_exact(4).flat_map(|p| [p[from], p[from + 1]]).collect() };
    let padded = pad(&colours, face);
    let fetch = |m: &Floats| (remap(&padded, m, Look::Curve, false), remap(&hollow, m, Look::Line, false));
    let ((own, own_hollow), (other, other_hollow)) = (fetch(&half(0)), fetch(&half(2)));
    let share = fine(&Sheet::new(at, &paint, |_| 5.0).draw(WIDTH, HEIGHT)).map(|v| v.clamp(0.0, 1.0));
    let share = blur(&share, 2.0 * S as f64);
    let front = wear(&shape(&new, &library().oval, 1.0), &brush(1.0), false);
    let mut plain = front.clone(); // eyes, brows, lips and nostrils are dark by themselves, not for lack of light
    for (ids, room) in [(&EYE_R[..], 6.0), (&EYE_L, 6.0), (&BROW_R, 4.0), (&BROW_L, 4.0), (&LIPS, 4.0), (&NOSTRILS, 2.0)] {
        plain = plain.with(&grow(&shape(&new, ids, 1.0), &brush(room)), |a, b| a && !b);
    }
    let here = light(&own, &plain.with(&share, |p, s| if p { (1.0 - s) * (1.0 - s) } else { 0.0 }));
    let there = light(&other, &plain.floats());
    let mut out = Bytes::new(FINE.0, FINE.1, 3);
    each(out.d.len(), |j| {
        let s = share.d[j / 3];
        // no glints that aren't there
        let copy = (other.d[j] * (here.d[j] / there.d[j].max(1.0)).clamp(0.3, 3.0)).min(here.d[j] * 1.2);
        out.d[j] = to_byte(own.d[j] * (1.0 - s) + copy * s);
    });
    let hollow = Floats { w: FINE.0, h: FINE.1, c: 1, d: (0..share.d.len()).map(|i| own_hollow.d[i] * (1.0 - share.d[i]) + other_hollow.d[i] * share.d[i]).collect() };
    Front { colours: out, points: new, hollow, angles }
}

/// Carry the colours at the edge of the face on outwards, so that nothing from outside it gets in.
#[inline(never)]
fn pad(img: &Bytes, face: &Mask) -> Bytes {
    let core = wear(face, &brush(0.75), false);
    if core.count() == 0 {
        return img.clone();
    }
    let from = nearest(&core).1;
    let spread = Bytes { w: img.w, h: img.h, c: 3, d: from.iter().flat_map(|&i| [0, 1, 2].map(|k| img.d[i as usize * 3 + k])).collect() };
    let mut out = blur_bytes(&spread, S as f64);
    for i in (0..core.d.len()).filter(|&i| core.d[i]) {
        out.d[i * 3..][..3].copy_from_slice(&img.d[i * 3..][..3]);
    }
    out
}

/// The broad light and shade of a picture, carried on into where it isn't trusted.
#[inline(never)]
fn light(img: &Floats, trust: &Floats) -> Floats {
    let by = |m: &Floats, n: usize| shrink(m, m.w / n, m.h / n);
    let mut seen = img.clone();
    each(seen.d.len(), |j| seen.d[j] *= trust.d[j / 3]);
    let (a, b) = (by(&seen, 4), by(trust, 4));
    let (mut over, mut under) = (Floats::new(a.w, a.h, 3), Floats::new(b.w, b.h, 1));
    for (n, weight) in [(1, 1.0f32), (2, 0.03), (4, 0.002)] {
        // near light counts most; further away only where there is none nearer, and there a coarser look will do
        let wide = |m: &Floats| {
            let soft = blur(&if n > 1 { by(m, n) } else { m.clone() }, 13.0);
            if n > 1 { enlarge(&soft, m.w, m.h, false) } else { soft }
        };
        over.d.iter_mut().zip(&wide(&a).d).for_each(|(o, v)| *o += v * weight);
        under.d.iter_mut().zip(&wide(&b).d).for_each(|(o, v)| *o += v * weight);
    }
    each(over.d.len(), |j| over.d[j] /= under.d[j / 3].max(1e-6));
    enlarge(&over, img.w, img.h, false)
}
