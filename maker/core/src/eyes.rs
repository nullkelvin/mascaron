//! Eyeballs that can turn: the part the photo shows, plus the part that is hidden behind the lids.

use crate::chance::{Bell, Chance};
use crate::img::inside_by;
use crate::math::*;
use crate::tree::{spread_out, Tree};

pub const LUMA: V3 = [0.3, 0.59, 0.11];

fn middle(colours: &[V3], which: impl Fn(usize) -> bool) -> V3 {
    let ids: Vec<usize> = (0..colours.len()).filter(|&i| which(i)).collect();
    [0, 1, 2].map(|k| median(&mut ids.iter().map(|&i| colours[i][k]).collect::<Vec<_>>()))
}

/// Make the white of the eye look white. In a photo it is grey, or as yellow as the light, and we only see it as white
/// because we allow for that. Between dots on a dark ground nobody does. Lashes and the lid's shadow stay dark.
///
/// `skin_light`: how bright the light parts of the skin are, 0 to 255.
#[inline(never)]
pub fn whiten(seen: &[V3], colours: &mut [V3], iris: [f64; 2], radius: f64, skin_light: f64) {
    let n = seen.len();
    let luma: Vec<f64> = colours.iter().map(|&c| dot(c, LUMA)).collect();
    let away: Vec<f64> = seen.iter().map(|p| hypot(p[0] - iris[0], p[1] - iris[1]) / radius).collect();
    let side: Vec<f64> = seen.iter().map(|p| (p[0] - iris[0]) / radius).collect();
    let pick = |f: &dyn Fn(usize) -> bool| -> Vec<f64> { (0..n).filter(|&i| away[i] > 1.08 && f(i)).map(|i| luma[i]).collect() };
    let mut outer = pick(&|_| true);
    if outer.len() < 20 {
        return;
    }
    let level = |v: &mut Vec<f64>| {
        let least = quantile(v, 0.6);
        median(&mut v.iter().copied().filter(|&l| l >= least).collect::<Vec<_>>())
    };
    let light = level(&mut outer);
    let least = quantile(&mut outer, 0.6);
    let white = middle(colours, |i| away[i] > 1.08 && luma[i] >= least);
    // one side of the iris is often in the shade of the nose or the brow: judge each by its own light
    let of = |mut v: Vec<f64>| if v.len() > 12 { level(&mut v).max(0.3 * light) } else { light };
    let (left, right) = (of(pick(&|i| side[i] < 0.0)), of(pick(&|i| side[i] > 0.0)));
    let target = (1.35 * skin_light).clamp(200.0, 232.0); // brighter than the skin, but no lamp in a dark face
    let tone = add(scale(white, 0.12 / dot(white, LUMA).max(1.0)), scale([0.99, 1.0, 1.01], 0.88)); // a trace of the light's colour
    let tone = scale(tone, 1.0 / dot(tone, LUMA));
    for i in 0..n {
        let part = luma[i] / (left + (right - left) * smoothstep((side[i] + 0.7) / 1.4)).max(1.0);
        let clean = scale(tone, target * pow(part.clamp(0.0, 1.08), 0.6));
        let amount = smoothstep((away[i] - 1.0) / 0.12) * smoothstep((part - 0.3) / 0.35);
        colours[i] = add(scale(colours[i], 1.0 - amount), scale(clean, amount)).map(|v| v.clamp(0.0, 255.0));
    }
}

/// What the photo doesn't show of the ball's front.
pub struct Hidden {
    pub places: Vec<V3>,
    pub colours: Vec<V3>,
    pub normals: Vec<V3>,
    /// how many of these dots, the last ones, lie under lid shadow
    pub under: usize,
    /// which of the seen dots are that shadow. It belongs to the lids, so the viewer swaps it for clean eyeball as soon as the eye turns.
    pub shadow: Vec<usize>,
}

/// `seen`: dots of the visible part (final frame). `ball`: centre and radius.
#[inline(never)]
pub fn complete(seen: &[V3], colours: &[V3], ring: &[[f64; 2]], ball: V3, iris: f64, chance: &mut Chance, gap: f64) -> Hidden {
    let [cx, cy, r] = ball;
    let luma: Vec<f64> = colours.iter().map(|&c| dot(c, LUMA)).collect();
    let away: Vec<f64> = seen.iter().map(|p| hypot(p[0] - cx, p[1] - cy) / iris).collect();
    let mut outer: Vec<f64> = (0..seen.len()).filter(|&i| away[i] > 1.05).map(|i| luma[i]).collect();
    let white = if outer.len() > 20 {
        let least = quantile(&mut outer, 0.65);
        middle(colours, |i| away[i] > 1.05 && luma[i] >= least)
    } else {
        [180.0, 180.0, 176.0]
    };
    let inner: Vec<usize> = (0..seen.len()).filter(|&i| away[i] > 0.4 && away[i] < 0.85).collect();
    let tint = if inner.is_empty() { [60.0, 70.0, 80.0] } else { scale(inner.iter().fold([0.0; 3], |s, &i| add(s, colours[i])), 1.0 / inner.len() as f64) };
    let side = |x: f64, y: f64| inside_by(ring, [x, y]);
    let dark = |i: usize| {
        if away[i] > 1.05 {
            luma[i] < 0.6 * dot(white, LUMA)
        } else {
            luma[i] < 0.7 * dot(tint, LUMA) && side(seen[i][0], seen[i][1]) < 13.0
        }
    };
    let (shadow, clear): (Vec<usize>, Vec<usize>) = (0..seen.len()).partition(|&i| dark(i));

    let bell = Bell::new();
    let tree = Tree::new(&clear.iter().map(|&i| [seen[i][0], seen[i][1]]).collect::<Vec<_>>());
    let all: Vec<V3> = (0..110_000).map(|_| [0; 3].map(|_| bell.draw(chance))).collect();
    let d: Vec<V3> = all
        .into_iter()
        .map(|v| scale(v, 1.0 / norm(v)))
        .map(|v| [v[0], v[1], v[2].abs()])
        .filter(|v| v[2] > 0.2 && v[1].abs() < 0.68 && tree.closest([v[0] * r + cx, v[1] * r + cy]).0 > gap * 0.8)
        .collect();
    let keep = spread_out(&d.iter().map(|&v| scale(v, r)).collect::<Vec<_>>(), &vec![gap; d.len()]);
    let (under, open): (Vec<V3>, Vec<V3>) = keep.iter().map(|&i| d[i]).partition(|v| side(v[0] * r + cx, v[1] * r + cy) > 0.0);
    let deep = |p: &V3| (r * r - (p[0] - cx) * (p[0] - cx) - (p[1] - cy) * (p[1] - cy)).max(0.0).sqrt();
    let mut bases: Vec<f64> = (0..seen.len()).filter(|&i| away[i] < 1.2).map(|i| seen[i][2] - deep(&seen[i])).collect();
    let base = if bases.is_empty() { 0.0 } else { median(&mut bases) };
    let count = under.len();
    let d: Vec<V3> = open.into_iter().chain(under).collect();
    let colours = d.iter().map(|v| {
        let away = hypot(v[0], v[1]) * r / iris;
        let shade = (1.0 - 0.36 * v[0] * v[0]).clamp(0.4, 1.0); // darker toward the corners
        let c = if away < 1.0 { scale(tint, if away < 0.9 { 1.0 } else { 0.55 }) } else { scale(white, shade) };
        scale(c, chance.between(0.9, 1.08)).map(|v| v.clamp(0.0, 255.0))
    });
    Hidden {
        colours: colours.collect(),
        places: d.iter().map(|v| [v[0] * r + cx, v[1] * r + cy, v[2] * r + base]).collect(),
        normals: d.iter().map(|v| [v[0] * 0.6, v[1] * 0.6, v[2]]).map(|v| scale(v, 1.0 / norm(v))).collect(),
        under: count,
        shadow,
    }
}
