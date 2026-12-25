//! Work out which way the face looks and which expression it wears, by fitting the library's head to it.

use crate::library::library;
use crate::math::*;
use std::collections::BTreeMap;

/// Shapes the fit may use. Blinking is left out on purpose: narrow eyes are usually just how the eyes are.
const FITTED: [&str; 27] = [
    "jawOpen", "mouthFunnel", "mouthPucker", "mouthSmile_L", "mouthSmile_R", "mouthUpperUp_L", "mouthUpperUp_R", "mouthLowerDown_L", "mouthLowerDown_R",
    "mouthFrown_L", "mouthFrown_R", "mouthStretch_L", "mouthStretch_R", "eyeSquint_L", "eyeSquint_R", "cheekSquint_L", "cheekSquint_R", "eyeWide_L", "eyeWide_R",
    "browInnerUp_L", "browInnerUp_R", "browOuterUp_L", "browOuterUp_R", "browDown_L", "browDown_R", "noseSneer_L", "noseSneer_R",
];

pub struct Pose {
    pub scale: f64,
    pub turn: M3,
    /// how much of each shape the photo shows
    pub weights: BTreeMap<&'static str, f64>,
}

impl Pose {
    /// Yaw, pitch and roll in degrees. Yaw > 0: looks to the right of the picture.
    pub fn angles(&self) -> V3 {
        let r = &self.turn;
        [atan2(r[0][2], r[2][2]), atan2(-r[1][2], hypot(r[0][2], r[2][2])), atan2(r[1][0], r[1][1])].map(f64::to_degrees)
    }
}

/// `points`: 468, x right, y up, z toward the viewer, face about 2000 tall.
pub fn fit(points: &[V3]) -> Pose {
    let lib = library();
    let ids = lib.identities.len();
    let basis: Vec<&[V3]> = lib.identities.iter().map(|v| &v[..]).chain(FITTED.iter().map(|n| lib.shape(n))).collect();
    let n = basis.len();
    // The outline slides over the skin as a head turns, and depth from one photo is rough: trust both less.
    let trust: Vec<f64> = (0..468).map(|i| if lib.oval.contains(&i) { 0.25 } else { 1.0 }).collect();
    let all: f64 = trust.iter().sum();
    let limits: Vec<(f64, f64)> = (0..n).map(|i| if i < ids { (-3.0, 3.0) } else { (0.0, 1.0) }).collect();
    let mut x = vec![0.0; n];
    let (mut s, mut r) = (1.0, ONE);
    let flat = [1.0, 1.0, 0.6]; // noisy depth should not tilt the head
    for _ in 0..14 {
        let model: Vec<V3> = (0..468).map(|i| basis.iter().zip(&x).fold(lib.head[i], |v, (b, &x)| add(v, scale(b[i], x)))).collect();
        let centre = |v: &[V3]| (0..468).fold([0.0; 3], |c, i| add(c, scale(v[i], trust[i] / all)));
        let (a, b) = (centre(&model), centre(points));
        let mut m = [[0.0; 3]; 3];
        for i in 0..468 {
            let (there, here) = (sub(points[i], b), sub(model[i], a));
            for j in 0..3 {
                for k in 0..3 {
                    m[j][k] += there[j] * trust[i] / all * flat[j] * here[k];
                }
            }
        }
        r = best_turn(&m);
        let (mut over, mut under) = (0.0, 0.0);
        for i in 0..468 {
            let (there, here) = (sub(points[i], b), turn(&r, sub(model[i], a)));
            for k in 0..3 {
                over += trust[i] * flat[k] * there[k] * here[k];
                under += trust[i] * flat[k] * here[k] * here[k];
            }
        }
        s = over / under;
        let t = sub(b, scale(turn(&r, a), s));
        // everything in library units, seen in the photo's frame
        let want: Vec<V3> = (0..468).map(|i| sub(scale(sub(points[i], t), 1.0 / s), turn(&r, lib.head[i]))).collect();
        let seen: Vec<Vec<V3>> = basis.iter().map(|b| b.iter().map(|&v| turn(&r, v)).collect()).collect();
        let weighed: Vec<Vec<V3>> = seen.iter().map(|b| b.iter().zip(&trust).map(|(v, &t)| [v[0] * t, v[1] * t, v[2] * t * 0.45 * 0.45]).collect()).collect();
        let mut h = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..=i {
                let v = pair(&weighed[i], &seen[j]);
                (h[i * n + j], h[j * n + i]) = (v, v);
            }
            let hold = if i < ids { 0.55 } else { 0.45 };
            h[i * n + i] += hold * hold;
        }
        let g: Vec<f64> = weighed.iter().map(|b| pair(b, &want)).collect();
        x = within(&h, &g, &limits, x);
    }
    Pose { scale: s, turn: r, weights: FITTED.iter().zip(&x[ids..]).map(|(&n, &v)| (n, v)).collect() }
}

#[inline(never)]
fn pair(p: &[V3], q: &[V3]) -> f64 {
    p.iter().zip(q).map(|(p, q)| dot(*p, *q)).sum()
}

/// The lowest point of the bowl x h x / 2 - g x with every x within its limits, starting from `x`.
#[inline(never)]
fn within(h: &[f64], g: &[f64], limits: &[(f64, f64)], mut x: Vec<f64>) -> Vec<f64> {
    let n = g.len();
    let mut held: Vec<bool> = (0..n).map(|i| x[i] <= limits[i].0 || x[i] >= limits[i].1).collect();
    for _ in 0..20 * n {
        // the lowest point when the held ones stay where they are
        let free: Vec<usize> = (0..n).filter(|&i| !held[i]).collect();
        let m = free.len();
        let mut a: Vec<f64> = free.iter().flat_map(|&i| free.iter().map(move |&j| h[i * n + j])).collect();
        let mut b: Vec<f64> = free.iter().map(|&i| g[i] - (0..n).filter(|&j| held[j]).map(|j| h[i * n + j] * x[j]).sum::<f64>()).collect();
        if m > 0 {
            solve(&mut a, &mut b, m);
        }
        // go there, as far as the limits allow
        let (mut step, mut stop) = (1.0, None);
        for (&i, &to) in free.iter().zip(&b) {
            let edge = if to < limits[i].0 { limits[i].0 } else if to > limits[i].1 { limits[i].1 } else { continue };
            let part = (edge - x[i]) / (to - x[i]);
            if part < step {
                (step, stop) = (part, Some((i, edge)));
            }
        }
        for (&i, &to) in free.iter().zip(&b) {
            x[i] += (to - x[i]) * step;
        }
        if let Some((i, edge)) = stop {
            (x[i], held[i]) = (edge, true);
            continue;
        }
        // let go of the one that pushes hardest away from its limit
        let push = |i: usize| {
            let down = g[i] - (0..n).map(|j| h[i * n + j] * x[j]).sum::<f64>();
            if x[i] <= limits[i].0 { down } else { -down }
        };
        let best = (0..n).filter(|&i| held[i]).map(|i| (push(i), i)).fold((1e-9, None), |b, (p, i)| if p > b.0 { (p, Some(i)) } else { b });
        match best.1 {
            Some(i) => held[i] = false,
            None => break,
        }
    }
    x
}

/// What to take away to get a resting face: only what is clearly an expression. Traces are kept, they are the person.
///
/// `mouth_open`: height of the gap between the lips, for a face 2000 tall.
pub fn to_remove(pose: &Pose, mouth_open: f64) -> BTreeMap<&'static str, f64> {
    let w = &pose.weights;
    let sure = |n: &str, start: f64, full: f64| w[n] * smoothstep((w[n] - start) / (full - start));
    let mut out = BTreeMap::new();
    out.insert("jawOpen", sure("jawOpen", 0.12, 0.3));
    for n in ["mouthSmile_L", "mouthSmile_R"] {
        out.insert(n, sure(n, 0.24, 0.45));
    }
    let smiling = (out["mouthSmile_L"].max(out["mouthSmile_R"]) / 0.4).min(1.0);
    let gaping = smoothstep((mouth_open - 90.0) / 60.0);
    // these belong to a smile or an open mouth; alone they are just how the lips and eyes are built
    for (&n, &v) in w {
        if ["mouthUpperUp", "mouthLowerDown", "mouthStretch", "mouthFunnel"].iter().any(|s| n.starts_with(s)) {
            out.insert(n, v * smiling.max(gaping));
        } else if ["eyeSquint", "cheekSquint", "noseSneer"].iter().any(|s| n.starts_with(s)) {
            out.insert(n, v * smiling);
        }
    }
    // raised brows only count together with wide eyes and an open mouth: a surprised look
    let surprised = gaping * smoothstep((w["eyeWide_L"].min(w["eyeWide_R"]) - 0.6) / 0.2);
    for (l, r) in [("eyeWide_L", "eyeWide_R"), ("browInnerUp_L", "browInnerUp_R"), ("browOuterUp_L", "browOuterUp_R")] {
        let both = w[l].min(w[r]) * surprised;
        out.insert(l, both);
        out.insert(r, both);
    }
    out.retain(|_, v| *v > 0.02);
    out
}
