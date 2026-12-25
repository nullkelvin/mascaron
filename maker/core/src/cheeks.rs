//! Hollows under the cheekbones, and the cheekbones themselves.
//!
//! Landmarks don't describe them, so the depth surface has smooth cheeks. The photo shows them only as soft shading, and
//! that also comes from the light. So first work out the light: the one that best explains how bright a smooth face like
//! this one is, all over. What is darker than that on both cheeks is a hollow. One-sided shadows don't count.

use crate::img::*;
use crate::library::library;
use crate::marks::{BROW_L, BROW_R, EYE_L, EYE_R, LIPS};
use crate::math::*;
use crate::photo::{FINE, HEIGHT, WIDTH};
use crate::sheet::Sheet;
use crate::skin::{brush, shape};
use crate::surface::depth_sheet;

/// Base pixels, about 5 mm on a real face.
const DEEPEST: f64 = 5.0;
/// How much darker than explained a hollow has to be for that.
const FULL: f64 = 0.032;
/// Less than this is not a hollow, just uneven skin.
const TRACE: f64 = 0.006;
/// Soft shading drowns between dots, so make it this much stronger.
const DARKER: f64 = 17.0;
const LIGHTER: f64 = 2.5;
/// A face with hollows darker than this shows them by itself: leave its shading as it is.
const PLAIN: f64 = 0.05;

fn small(img: &Floats) -> Floats {
    shrink(img, WIDTH, HEIGHT)
}

/// How much lighter (+) or darker (-) the skin is than a smooth face of this shape would be in the light of this photo.
#[inline(never)]
fn unexplained(bright: &Floats, z: &Floats, skin: &Mask) -> Floats {
    let (zx, zy) = slopes(&blur(z, 3.0));
    // any soft light on a matt surface is close to a sum of these nine
    let light = |i: usize| {
        let [x, y, w] = {
            let v = [zx.d[i] as f64 / 8.0, -zy.d[i] as f64 / 8.0, 1.0];
            scale(v, 1.0 / norm(v))
        };
        [1.0, x, y, w, x * y, x * w, y * w, x * x - y * y, 3.0 * w * w - 1.0]
    };
    let sum = |a: &[f64; 9], k: &[f64]| a.iter().zip(k).map(|(a, k)| a * k).sum::<f64>().max(0.02);
    let on: Vec<([f64; 9], f64)> =
        (0..skin.d.len()).filter(|&i| skin.d[i]).map(|i| (light(i), pow((bright.d[i] as f64).clamp(0.02, 1.0), 2.2))).collect();
    let mut trust = vec![1.0; on.len()];
    let mut k = vec![0.0; 9];
    for _ in 0..12 {
        // shadows, freckles and shine count less in each round
        let mut a = vec![0.0; 81];
        k.fill(0.0);
        for ((l, seen), t) in on.iter().zip(&trust) {
            for i in 0..9 {
                for j in 0..9 {
                    a[i * 9 + j] += l[i] * t * l[j];
                }
                k[i] += l[i] * t * seen;
            }
        }
        (0..9).for_each(|i| a[i * 10] += 1e-4 * on.len() as f64);
        solve(&mut a, &mut k, 9);
        for ((l, seen), t) in on.iter().zip(&mut trust) {
            let model = sum(l, &k);
            let off = ln(seen / model) / 0.25;
            *t = 1.0 / (1.0 + off * off) / (model.max(0.05) * model.max(0.05));
        }
    }
    let mut out = Floats::new(skin.w, skin.h, 1);
    for i in (0..skin.d.len()).filter(|&i| skin.d[i]) {
        out.d[i] = (ln((bright.d[i] as f64).clamp(0.02, 1.0)) - ln(sum(&light(i), &k)) / 2.2) as f32;
    }
    out
}

/// Depth to add (base pixels, canvas size) and the colours with that shade made stronger.
#[inline(never)]
pub fn find_cheeks(colours: Bytes, points: &[V3], face: &Mask) -> (Floats, Bytes) {
    let p = &points[..468];
    let mut marks = Mask::new(FINE.0, FINE.1, 1);
    for (ids, room) in [(&EYE_R[..], 5.0), (&EYE_L, 5.0), (&BROW_R, 3.0), (&BROW_L, 3.0), (&LIPS, 3.0)] {
        marks = marks.or(&grow(&shape(p, ids, 1.0), &brush(room)));
    }
    let on_face = small(&face.floats()).map(|v| v > 0.99);
    let skin = on_face.with(&small(&marks.floats()), |f, m| f && m < 0.01);
    // in red light blush and freckles nearly disappear, but shade doesn't
    let red = small(&colours.layer(0).map(|v| v as f32)).map(|v| v / 255.0);
    let rest = unexplained(&red, &small(&depth_sheet(points, |_| true)), &skin);
    let part = blur(&skin.floats(), 4.0);
    let rest = blur(&rest, 4.0).with(&part, |a, b| a / b.max(0.05)).with(&on_face, |v, f| if f { v } else { 0.0 });

    // the same place on the other side of the face
    let twins = &library().twins;
    let to: Vec<f64> = twins.iter().flat_map(|&t| [p[t][0], p[t][1]]).collect();
    let there = Sheet::new(p.iter().map(|v| [v[0], v[1]]).collect(), &to, |_| 20.0).draw(WIDTH, HEIGHT);
    let other = remap(&rest, &there, Look::Line, true);

    // cheeks: below the eyes, well beside the mouth, and not lower than it
    let eyes_y = (p[145][1] + p[374][1]) / 2.0;
    let mouth_y = (p[61][1] + p[291][1]) / 2.0;
    let mut both = Floats::new(WIDTH, HEIGHT, 1);
    for y in 0..HEIGHT {
        let gy = y as f64;
        let middle = interp(gy, &[p[6][1], p[2][1], p[152][1]], &[p[6][0], p[2][0], p[152][0]]);
        let high = smoothstep((gy - eyes_y - 10.0) / 14.0) * smoothstep((mouth_y + 12.0 - gy) / 14.0);
        for x in 0..WIDTH {
            let i = y * WIDTH + x;
            let gx = x as f64;
            let wide = if gx < middle { p[4][0] - p[61][0] } else { p[291][0] - p[4][0] };
            let beside = smoothstep(((gx - middle).abs() / wide.max(1.0) - 1.0) / 0.5);
            let (a, b) = (rest.d[i] as f64, other.d[i] as f64);
            let same = if a * b > 0.0 { a.signum() * a.abs().min(b.abs()) } else { 0.0 };
            both.d[i] = (same * high * beside) as f32;
        }
    }
    let both = blur(&both, 4.0).map(|v| (v as f64).signum() * ((v as f64).abs() - TRACE).max(0.0));
    let least = both.d.iter().copied().fold(0.0, f64::min) / PLAIN;
    let much = exp(-(least * least * least * least));
    let depth = both.map(|v| (DEEPEST * tanh((-v).max(0.0) / FULL * 1.2)) as f32);
    let tone = both.map(|v| exp(if v < 0.0 { DARKER } else { LIGHTER } * v.clamp(-0.03, 0.03) * much) as f32);
    let tone = enlarge(&blur(&tone, 1.5), FINE.0, FINE.1, true);
    let mut colours = colours;
    each(colours.d.len(), |j| colours.d[j] = to_byte(colours.d[j] as f32 * tone.d[j / 3]));
    (enlarge(&depth, FINE.0, FINE.1, true), colours)
}
