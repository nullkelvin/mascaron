//! Find the face in a photo and lay it upright on a canvas of standard size.

use crate::finder::Finder;
use crate::img::*;
use crate::marks::{CHIN, TOP};
use crate::math::*;
use crate::Trouble;

/// All later steps work in "base pixels", in which every face is FACE_H tall. Colours are kept S times finer.
pub const FACE_H: f64 = 167.0;
pub const WIDTH: usize = 260;
pub const HEIGHT: usize = 240;
pub const S: usize = 4;
pub const FINE: (usize, usize) = (WIDTH * S, HEIGHT * S);
/// The viewer looks at the face from this far away. The photo was also taken from somewhere: without care the face would
/// get two perspectives, one on top of the other, with a bigger nose and a narrower jaw. So every dot is put on the line
/// of sight that it has in the photo, and seen from the front the face matches the photo.
pub const CAMERA: f64 = 5200.0;

/// Centre x, centre y and size of every face in photo pixels, biggest first.
#[inline(never)]
pub fn find_faces(finder: &Finder, img: &Bytes) -> Vec<[f64; 3]> {
    let long = img.w.max(img.h);
    let f = (1280.0 / long as f64).min(1.0);
    let small = if f < 1.0 { &smaller(img, f, None).0 } else { img };
    for margin in [0.0, 0.3, 0.6, 1.0] {
        // tight crops need some room around the face
        let m = (margin * small.w.max(small.h) as f64) as usize;
        let mut wide = Bytes::new(small.w + 2 * m, small.h + 2 * m, 3);
        let row = wide.w * 3;
        for (y, o) in wide.d.chunks_exact_mut(row).enumerate() {
            let from = y.saturating_sub(m).min(small.h - 1);
            for (x, o) in o.chunks_exact_mut(3).enumerate() {
                o.copy_from_slice(small.px(x.saturating_sub(m).min(small.w - 1), from));
            }
        }
        for near in [false, true] {
            let mut found = finder.faces(&wide, near);
            if !found.is_empty() {
                found.iter_mut().for_each(|b| *b = [(b[0] - m as f64) / f, (b[1] - m as f64) / f, b[2] / f]);
                found.sort_by(|a, b| b[2].total_cmp(&a[2]));
                return found;
            }
        }
    }
    Vec::new()
}

/// `f` times the size, and how many new pixels there are per old one in each direction. `need`: only this part (x from, to, y from, to).
#[inline(never)]
fn smaller(img: &Bytes, f: f64, need: Option<[f64; 4]>) -> (Bytes, f64, f64) {
    let (w, h) = ((round(img.w as f64 * f) as usize).max(1), (round(img.h as f64 * f) as usize).max(1));
    let clip = |v: f64, n: usize| v.clamp(0.0, n as f64) as usize;
    let part = need.map_or(((0, w), (0, h)), |n| ((clip(n[0], w), clip(n[1], w)), (clip(n[2], h), clip(n[3], h))));
    let small = shrink_part(img, w, h, (1.0 / f, 1.0 / f), part.0, part.1);
    (small, w as f64 / img.w as f64, h as f64 / img.h as f64)
}

/// Draw the photo onto a canvas; `m` leads from photo to canvas. Averages properly when the photo is larger.
#[inline(never)]
fn place(img: &Bytes, m: &Flat, w: usize, h: usize) -> Bytes {
    let scale = hypot(m[0][0], m[1][0]);
    let mut back = inverse(m);
    if scale >= 1.0 {
        return warp(img, &back, w, h, if scale > 1.0 { Look::Sharp } else { Look::Curve }, false);
    }
    // the part of the photo that the canvas shows
    let corners = [(0.0, 0.0), (w as f64, 0.0), (0.0, h as f64), (w as f64, h as f64)];
    let at = |k: usize| corners.map(|(x, y)| back[k][0] * x + back[k][1] * y + back[k][2]);
    let low = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min) * scale - 5.0;
    let high = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max) * scale + 6.0;
    let last = |n: usize| (n as f64 * scale - 5.0).max(0.0);
    // where the canvas reaches past the photo, the pixels at its edge go on: they are always needed
    let need = [low(at(0)).min(last(img.w)), high(at(0)).max(5.0), low(at(1)).min(last(img.h)), high(at(1)).max(5.0)];
    let (small, fx, fy) = smaller(img, scale, Some(need));
    // pixel centres: small = (photo + .5) * f - .5
    for (row, f) in back.iter_mut().zip([fx, fy]) {
        *row = [row[0] * f, row[1] * f, (row[2] + 0.5) * f - 0.5];
    }
    warp(&small, &back, w, h, Look::Curve, false)
}

/// From photo to canvas: turned, scaled, and with `centre` at `target`.
fn matrix(centre: [f64; 2], angle: f64, scale: f64, target: [f64; 2]) -> Flat {
    let (c, s) = (cos(angle) * scale, sin(angle) * scale);
    [[c, -s, target[0] - c * centre[0] + s * centre[1]], [s, c, target[1] - s * centre[0] - c * centre[1]]]
}

fn through(m: &Flat, p: &[V3], depth: f64) -> Vec<V3> {
    p.iter().map(|v| [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2], v[2] * depth]).collect()
}

#[inline(never)]
fn look(finder: &Finder, img: &Bytes, centre: [f64; 2], angle: f64, scale: f64) -> Option<Vec<V3>> {
    const SIDE: usize = 640;
    let m = matrix(centre, angle, scale, [SIDE as f64 / 2.0; 2]);
    let found = finder.landmarks(&place(img, &m, SIDE, SIDE))?;
    Some(through(&inverse(&m), &found, 1.0 / scale))
}

/// 478 landmarks in photo pixels (z in the same unit). Averages several looks, which steadies the result.
pub fn find_landmarks(finder: &Finder, img: &Bytes, face: [f64; 3]) -> Result<Vec<V3>, Trouble> {
    let [cx, cy, size] = face;
    let first = [300.0, 220.0, 380.0].iter().find_map(|zoom| look(finder, img, [cx, cy], 0.0, zoom / size));
    let p = first.ok_or_else(|| Trouble::new("Found a face, but not its features. Is it turned away or covered?"))?;
    let (angle, h, mid) = upright(&p);
    let looks: Vec<Vec<V3>> = [(0.0, 340.0, 0.0, 0.0), (0.06, 330.0, 0.02, 0.0), (-0.06, 330.0, -0.02, 0.0), (0.0, 370.0, 0.0, 0.02), (0.0, 310.0, 0.0, -0.02)]
        .iter()
        .filter_map(|(turn, zoom, dx, dy)| look(finder, img, [mid[0] + dx * h, mid[1] + dy * h], angle + turn, zoom / h))
        .collect();
    if looks.is_empty() {
        return Ok(p);
    }
    Ok((0..p.len()).map(|i| scale(looks.iter().fold([0.0; 3], |s, l| add(s, l[i])), 1.0 / looks.len() as f64)).collect())
}

/// Angle that levels the eyes, face height, and face centre.
fn upright(p: &[V3]) -> (f64, f64, [f64; 2]) {
    let eyes = |k: usize| (p[263][k] + p[362][k] - p[33][k] - p[133][k]) / 2.0;
    let mid = |k: usize| p[..468].iter().map(|v| v[k]).sum::<f64>() / 468.0;
    (-atan2(eyes(1), eyes(0)), hypot(p[CHIN][0] - p[TOP][0], p[CHIN][1] - p[TOP][1]), [mid(0), mid(1)])
}

pub struct Canvas {
    /// colours, S times finer than base pixels
    pub colours: Bytes,
    /// what the photo really covers
    pub inside: Mask,
    /// landmarks in base pixels
    pub points: Vec<V3>,
    /// photo pixels per base pixel
    pub photo_px: f64,
}

#[inline(never)]
pub fn standardise(img: &Bytes, p: &[V3]) -> Result<Canvas, Trouble> {
    let (angle, _, _) = upright(p);
    let y = |i: usize| sin(angle) * p[i][0] + cos(angle) * p[i][1];
    let height = y(CHIN) - y(TOP);
    if height <= 0.0 {
        return Err(Trouble::new("The face seems to be upside down."));
    }
    let edge = |k: usize| p[..468].iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v[k]), h.max(v[k])));
    let mid = [0, 1].map(|k| (edge(k).0 + edge(k).1) / 2.0);
    let scale = FACE_H / height;
    let base = matrix(mid, angle, scale, [WIDTH as f64 / 2.0, HEIGHT as f64 / 2.0]);
    let fine = base.map(|r| r.map(|v| v * S as f64));
    let (w, h) = FINE;
    let colours = calm(&place(img, &fine, w, h), 3, 18.0, 5.0);
    let soft = blur_bytes(&colours, 1.5 * S as f64);
    let colours = colours.with(&soft, |a, b| to_byte(a as f32 * 1.45 - b as f32 * 0.45));
    let back = inverse(&fine);
    let mut inside = Mask::new(w, h, 1);
    each(w * h, |i| {
        let (x, y) = ((i % w) as f64, (i / w) as f64);
        let at = |k: usize| back[k][0] * x + back[k][1] * y + back[k][2];
        inside.d[i] = at(0) >= -0.5 && at(0) < img.w as f64 - 0.5 && at(1) >= -0.5 && at(1) < img.h as f64 - 0.5;
    });
    Ok(Canvas { colours, inside: wear(&inside, &square(9), true), points: through(&base, p, scale), photo_px: 1.0 / scale })
}
