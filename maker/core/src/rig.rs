//! Put a finished face together: dots in space, tied to control points that expressions move.

use crate::chance::Chance;
use crate::expression::{fit, to_remove};
use crate::eyes::{complete, whiten, LUMA};
use crate::front::{nod, DEPTH};
use crate::img::{each, lab, Floats};
use crate::library::library;
use crate::marks::*;
use crate::math::*;
use crate::photo::CAMERA;
use crate::surface::{Surface, SPACING};
use crate::tree::{spread_out, Tree};
use crate::Options;
use std::collections::BTreeMap;

/// Our name and the library's for shapes that exist on each side of the face (the person's own left and right).
const SIDED: [(&str, &[&str]); 13] = [
    ("smile", &["mouthSmile"]),
    ("frown", &["mouthFrown"]),
    ("upperUp", &["mouthUpperUp"]),
    ("lowerDown", &["mouthLowerDown"]),
    ("stretch", &["mouthStretch"]),
    ("dimple", &["mouthDimple"]),
    ("blink", &["eyeBlink"]),
    ("squint", &["eyeSquint", "cheekSquint"]),
    ("eyeWide", &["eyeWide"]),
    ("browInner", &["browInnerUp"]),
    ("browOuter", &["browOuterUp"]),
    ("browDown", &["browDown"]),
    ("sneer", &["noseSneer"]),
];

/// Eye colours as the inside of the iris and its outer ring, red, green, blue in any brightness: only the tint is used.
type Tint = [V3; 2];
const EYE_COLOURS: [(&str, Tint); 7] = [
    ("blue", [[0.44, 1.0, 1.95], [0.36, 0.97, 2.25]]),
    ("green", [[0.75, 1.15, 0.6], [0.5, 1.15, 0.75]]),
    ("brown", [[1.75, 0.8, 0.35], [1.6, 0.8, 0.45]]),
    ("hazel", [[1.45, 0.95, 0.4], [0.8, 1.1, 0.6]]),
    ("grey", [[0.9, 1.0, 1.15], [0.8, 1.0, 1.3]]),
    ("amber", [[1.8, 0.85, 0.15], [1.7, 0.85, 0.25]]),
    ("gray", [[0.9, 1.0, 1.15], [0.8, 1.0, 1.3]]),
];

pub fn eye_colour(text: &str) -> Option<Tint> {
    let text = text.trim().to_ascii_lowercase();
    if let Some((_, c)) = EYE_COLOURS.iter().find(|(n, _)| *n == text) {
        return Some(*c);
    }
    let h = text.strip_prefix('#').unwrap_or(&text);
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let c = [0, 2, 4].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64 / 255.0 + 0.02);
    Some([c, c])
}

/// Some dots, all of one kind.
#[derive(Default)]
pub struct Block {
    pub name: &'static str,
    pub places: Vec<V3>,
    pub colours: Vec<V3>,
    pub normals: Vec<V3>,
    pub sizes: Vec<f64>,
    /// the triangle that carries each dot, and how much each of its corners does
    pub triangles: Vec<usize>,
    pub weights: Vec<V3>,
}

impl Block {
    fn pick(&self, keep: impl Fn(usize) -> bool) -> Block {
        let ids: Vec<usize> = (0..self.places.len()).filter(|&i| keep(i)).collect();
        fn take<T: Copy>(v: &[T], ids: &[usize]) -> Vec<T> {
            ids.iter().map(|&i| v[i]).collect()
        }
        Block {
            name: self.name,
            places: take(&self.places, &ids),
            colours: take(&self.colours, &ids),
            normals: take(&self.normals, &ids),
            sizes: take(&self.sizes, &ids),
            triangles: take(&self.triangles, &ids),
            weights: take(&self.weights, &ids),
        }
    }
}

pub struct Eyeball {
    /// centre x, y and radius
    pub ball: V3,
    pub shadow: Vec<usize>,
    pub under: usize,
}

/// A finished face.
pub struct Made {
    pub blocks: Vec<Block>,
    pub points: Vec<V3>,
    pub triangles: Vec<[usize; 3]>,
    /// how each expression moves the points
    pub shapes: Vec<(String, Vec<V3>)>,
    /// the person's right and left
    pub eyes: Vec<Eyeball>,
    /// what was taken away to get a resting face
    pub expression: BTreeMap<&'static str, f64>,
}

/// Pass the moves of a row of points (a lid or lip edge) on to the skin next to it, fading with distance.
#[inline(never)]
fn pass_on(cage: &[V3], ids: &[usize], moves: &[V3], across: f64, along: f64, side: f64) -> Vec<V3> {
    let row: Vec<V3> = ids.iter().map(|&i| cage[i]).collect();
    let (low, high) = row.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[0]), h.max(p[0])));
    let mut out: Vec<V3> = cage
        .iter()
        .map(|p| {
            let near: Vec<f64> = row.iter().map(|q| (p[0] - q[0]) / across).map(|d| exp(-2.0 * d * d)).collect();
            let all = near.iter().sum::<f64>() + 1e-9;
            let off = (p[1] - row.iter().zip(&near).map(|(q, g)| q[1] * g).sum::<f64>() / all) * side;
            if !(p[0] > low - across && p[0] < high + across && off > -6.0) {
                return [0.0; 3];
            }
            let fade = off.max(0.0) / along;
            scale(moves.iter().zip(&near).fold([0.0; 3], |s, (m, g)| add(s, scale(*m, g / all))), exp(-fade * fade))
        })
        .collect();
    ids.iter().zip(moves).for_each(|(&i, &m)| out[i] = m);
    out
}

fn plus(a: &[V3], b: &[V3]) -> Vec<V3> {
    a.iter().zip(b).map(|(&a, &b)| add(a, b)).collect()
}

struct Frame {
    k: f64,
    middle: V3,
    /// from the photo to looking straight ahead
    straighten: M3,
    f: f64,
    shift: V3,
    /// what takes the expression away, and what closes the lips
    rest: Vec<V3>,
    fix_lips: Vec<V3>,
    cage: Vec<V3>,
    /// library to final frame, for directions
    to_face: M3,
    /// for each point that may be evened out, the ones next to it
    near: Vec<(usize, Vec<usize>)>,
}

impl Frame {
    fn units(&self, v: V3) -> V3 {
        let d = sub(v, self.middle);
        [d[0] * self.k, -d[1] * self.k, -d[2] * self.k]
    }

    /// A place in base pixels with the depth that the surface has there.
    fn deep(&self, s: &Surface, p: [f64; 2]) -> V3 {
        [p[0], p[1], s.z.d[s.pixel(p[0], p[1])] as f64]
    }

    fn in_sight(&self, v: V3) -> V3 {
        let v = self.units(v);
        let near = 1.0 - v[2] / CAMERA;
        [v[0] * near, v[1] * near, v[2]]
    }

    fn straight(&self, v: V3) -> V3 {
        scale(sub(turn(&self.straighten, v), self.shift), self.f)
    }

    /// Base pixels (before the nose change) -> final frame.
    #[inline(never)]
    fn place(&self, s: &Surface, p: V3, t: usize, w: V3) -> V3 {
        let (x, y) = s.shape_nose(p[0], p[1]);
        let mix = |m: &[V3]| s.triangles[t].iter().zip(w).fold([0.0; 3], |v, (&i, w)| add(v, scale(m[i], w)));
        add(self.straight(add(self.in_sight([x, y, p[2]]), mix(&self.rest))), mix(&self.fix_lips))
    }

    /// Turn a surface direction along with `in_sight`: what the photo's camera could see, the viewer can see.
    #[inline(never)]
    fn facing(&self, p: V3, n: V3) -> V3 {
        let v = self.units(p);
        let near = 1.0 - v[2] / CAMERA;
        let m = [n[0] / near, n[1] / near, n[2] + (v[0] * n[0] + v[1] * n[1]) / (CAMERA * near)];
        turn(&self.straighten, scale(m, 1.0 / norm(m)))
    }

    /// Even out a set of moves between neighbours, away from lids and lips.
    fn calm(&self, moves: &[V3], rounds: usize) -> Vec<V3> {
        let mut now = moves.to_vec();
        for _ in 0..rounds {
            let old = now.clone();
            for (v, near) in &self.near {
                let mean = scale(near.iter().fold([0.0; 3], |s, &i| add(s, old[i])), 1.0 / near.len() as f64);
                now[*v] = scale(add(old[*v], mean), 0.5);
            }
        }
        now
    }

    /// Space: from base pixels to the final frame (face 2000 tall, looking straight ahead, at rest).
    #[inline(never)]
    fn new(s: &Surface, o: &Options) -> (Self, BTreeMap<&'static str, f64>) {
        let lib = library();
        let p = &s.points[..468];
        let mut near = vec![Vec::new(); 468];
        for &[a, b, c] in &s.triangles {
            near[a].extend([b, c]);
            near[b].extend([a, c]);
            near[c].extend([a, b]);
        }
        let near = near.into_iter().enumerate().filter(|(v, n)| !(n.is_empty() || LIP_RINGS.contains(v) || EYE_R.contains(v) || EYE_L.contains(v)));
        let near = near.map(|(v, mut n): (usize, Vec<usize>)| {
            n.sort_unstable();
            n.dedup();
            (v, n)
        });
        let mut f = Frame {
            k: 2000.0 / (p[CHIN][1] - p[TOP][1]),
            middle: [p.iter().map(|p| p[0]).sum::<f64>() / 468.0, (p[TOP][1] + p[CHIN][1]) / 2.0, DEPTH],
            straighten: ONE,
            f: 1.0,
            shift: [0.0; 3],
            rest: vec![[0.0; 3]; 468],
            fix_lips: vec![[0.0; 3]; 468],
            cage: Vec::new(),
            to_face: ONE,
            near: near.collect(),
        };
        let seen: Vec<V3> = p.iter().map(|&p| f.units(p)).collect();
        let pose = fit(&seen);
        let open = (3..6).map(|i| seen[LIP_UP[i]][1] - seen[LIP_LOW[i]][1]).sum::<f64>() / 3.0;
        let away = if o.keep_expression { BTreeMap::new() } else { to_remove(&pose, open) };
        let mut rest = vec![[0.0; 3]; 468];
        for (name, w) in &away {
            rest.iter_mut().zip(lib.shape(name)).for_each(|(r, &v)| *r = add(*r, scale(turn(&pose.turn, v), -pose.scale * w)));
        }
        f.rest = f.calm(&rest, 1);
        let cage: Vec<V3> = p
            .iter()
            .zip(&f.rest)
            .map(|(p, &r)| {
                let (x, y) = s.shape_nose(p[0], p[1]);
                add(f.in_sight([x, y, s.z.d[s.pixel(p[0], p[1])] as f64]), r)
            })
            .collect();
        let [yaw, pitch, _] = pose.angles();
        if yaw.abs() > 1.5 {
            // look straight ahead; the nod stays, since one photo doesn't show it reliably
            f.straighten = times(&nod(pitch.to_radians()), &flip(&pose.turn));
        }
        let turned: Vec<V3> = cage.iter().map(|&v| turn(&f.straighten, v)).collect();
        f.shift = [turned.iter().map(|v| v[0]).sum::<f64>() / 468.0, (turned[TOP][1] + turned[CHIN][1]) / 2.0, 0.0];
        f.f = 2000.0 / (turned[TOP][1] - turned[CHIN][1]);
        f.cage = turned.iter().map(|&v| scale(sub(v, f.shift), f.f)).collect();
        f.to_face = times(&f.straighten, &pose.turn).map(|r| scale(r, pose.scale * f.f));
        // at rest the lips are closed or slightly parted: undo any crossing, and close what is still wide open
        let gap: Vec<f64> = LIP_UP.iter().zip(LIP_LOW).map(|(&u, l)| f.cage[u][1] - f.cage[l][1]).collect();
        let much = if gap[4] > 80.0 && !o.keep_expression { 45.0 / gap[4] } else { 1.0 };
        let lift: Vec<f64> = gap.iter().map(|g| g.max(0.0) * much - g).collect();
        if lift.iter().any(|l| l.abs() > 0.5) {
            let by = |share: f64| lift.iter().map(|l| [0.0, l * share, 0.0]).collect::<Vec<V3>>();
            let (up, low) = (by(0.3), by(-0.7));
            f.fix_lips = plus(&pass_on(&f.cage, &LIP_UP, &up, 45.0, 110.0, 1.0), &pass_on(&f.cage, &LIP_LOW, &low, 45.0, 260.0, -1.0));
            LIP_UP.iter().zip(up).for_each(|(&i, m)| f.fix_lips[i] = m);
            LIP_LOW.iter().zip(low).for_each(|(&i, m)| f.fix_lips[i] = m);
            f.cage = plus(&f.cage, &f.fix_lips);
        }
        (f, away)
    }

    /// How each shape moves the control points.
    #[inline(never)]
    fn shapes(&self) -> Vec<(String, Vec<V3>)> {
        let get = |names: &[(&str, f64)]| -> Vec<V3> {
            let mut out = vec![[0.0; 3]; 468];
            for (n, w) in names {
                out.iter_mut().zip(library().shape(n)).for_each(|(o, &v)| *o = add(*o, scale(turn(&self.to_face, v), *w)));
            }
            out
        };
        let single: [(&str, &[(&str, f64)]); 10] = [
            ("jawOpen", &[("jawOpen", 1.0)]),
            ("funnel", &[("mouthFunnel", 1.0)]),
            ("pucker", &[("mouthPucker", 1.0)]),
            ("shrug", &[("mouthShrugLower", 1.0), ("mouthShrugUpper", 0.6)]),
            ("bite", &[("mouthRollLower", 1.0)]),
            ("mouthLeft", &[("mouthLeft", 1.0)]),
            ("mouthRight", &[("mouthRight", 1.0)]),
            ("puff", &[("cheekPuff_L", 1.0), ("cheekPuff_R", 1.0)]),
            ("lidsUp", &[("eyeLookUp_L", 1.0), ("eyeLookUp_R", 1.0)]),
            ("lidsDown", &[("eyeLookDown_L", 1.0), ("eyeLookDown_R", 1.0)]),
        ];
        let mut sh: Vec<(String, Vec<V3>)> = single.iter().map(|(n, parts)| (n.to_string(), self.calm(&get(parts), 2))).collect();
        for (name, parts) in SIDED {
            for side in ["L", "R"] {
                let names: Vec<String> = parts.iter().map(|p| format!("{p}_{side}")).collect();
                sh.push((format!("{name}{side}"), self.calm(&get(&names.iter().map(|n| (&n[..], 1.0)).collect::<Vec<_>>()), 2)));
            }
        }
        let cage = &self.cage;
        // a blink has to close this person's eyes exactly
        for (n, up, low) in [("blinkR", EYE_R_UP, EYE_R_LOW), ("blinkL", EYE_L_UP, EYE_L_LOW)] {
            let m = &mut sh.iter_mut().find(|s| s.0 == n).unwrap().1;
            let left: Vec<V3> = up.iter().zip(low).map(|(&u, l)| sub(add(cage[l], m[l]), add(cage[u], m[u]))).map(|v| [v[0], v[1], 0.0]).collect();
            *m = plus(m, &pass_on(cage, &up, &left, 40.0, 60.0, 1.0));
        }
        // lips meet: p b m
        let gap: Vec<V3> = LIP_UP.iter().zip(LIP_LOW).map(|(&u, l)| sub(cage[u], cage[l])).collect();
        let by = |f: f64, plus: V3| gap.iter().map(|&g| add(scale(g, f), plus)).collect::<Vec<V3>>();
        let (up, low) = (by(-0.4, [0.0; 3]), by(0.6, [0.0; 3]));
        let mut shut = plus(&pass_on(cage, &LIP_UP, &up, 45.0, 110.0, 1.0), &pass_on(cage, &LIP_LOW, &low, 45.0, 130.0, -1.0));
        LIP_UP.iter().zip(up).for_each(|(&i, m)| shut[i] = m);
        LIP_LOW.iter().zip(low).for_each(|(&i, m)| shut[i] = m);
        sh.push(("lipsShut".into(), shut));
        // ... also while the jaw is open
        let (jaw, close) = (&sh[0].1, self.calm(&get(&[("mouthClose", 1.0)]), 2));
        let left: Vec<V3> = LIP_UP.iter().zip(LIP_LOW).map(|(&u, l)| sub(add(jaw[u], close[u]), add(jaw[l], close[l]))).collect();
        let mut shut = plus(&close, &pass_on(cage, &LIP_LOW, &left, 45.0, 130.0, -1.0));
        LIP_UP.iter().for_each(|&i| shut[i] = close[i]); // when the lips already touch, the upper one is close enough to be taken along
        sh.push(("mouthClose".into(), shut));
        // the lower lip meets the upper teeth: f v
        sh.push(("lowerLipUp".into(), pass_on(cage, &LIP_LOW, &by(0.92, [0.0, 0.0, -14.0]), 45.0, 120.0, -1.0)));
        sh
    }
}

pub fn build(s: &Surface, o: &Options) -> Made {
    let (frame, expression) = Frame::new(s, o);
    let mut shapes = frame.shapes();
    let mut chance = Chance::new(7);
    let density = o.dots as f64 / crate::USUAL as f64;
    let finer = density.sqrt();
    let (seen, px) = skin(s, &frame, density, &mut chance);
    let within = |which: usize, i: usize| s.eyes[which].d[s.pixel(px[i][0], px[i][1])];
    let mut skin = seen.pick(|i| !within(0, i) && !within(1, i));
    let light = quantile(&mut skin.colours.iter().map(|&c| dot(c, LUMA)).collect::<Vec<_>>(), 0.75);
    let tint = o.eyes.as_deref().and_then(eye_colour);
    let (mut eyes, mut balls) = (Vec::new(), Vec::new());
    for which in 0..2 {
        let (ball, dots) = eye(s, &frame, which, seen.pick(|i| within(which, i)), tint, light, finer, &mut chance);
        eyes.push(ball);
        balls.push(dots);
    }

    // the lash line rides on the lid edge
    for (w, &t) in skin.weights.iter_mut().zip(&skin.triangles) {
        let on = s.triangles[t].map(|i| EYE_R_UP.contains(&i) || EYE_L_UP.contains(&i));
        let share: f64 = (0..3).filter(|&k| on[k]).map(|k| w[k]).sum();
        if share > 1e-3 && share < 0.999 {
            let new = smoothstep((share - 0.12) / 0.38);
            (0..3).for_each(|k| w[k] *= if on[k] { new / share } else { (1.0 - new) / (1.0 - share) });
        }
    }
    let tree = Tree::new(&skin.places);
    let mut lids = Vec::new();
    for (name, shape, up) in [("lidR", "blinkR", EYE_R_UP), ("lidL", "blinkL", EYE_L_UP)] {
        let moves = &shapes.iter().find(|s| s.0 == shape).unwrap().1;
        lids.push(Block { name, ..lid(s, &frame, &skin, &tree, moves, up, finer, &mut chance) });
    }

    let (mouth, points, triangles) = mouth(s, &frame, &skin, &mut shapes, &mut chance);
    let blocks: Vec<Block> = std::iter::once(skin).chain(balls).chain(lids).chain([mouth]).collect();
    Made { blocks, points, triangles, shapes, eyes, expression }
}

/// The dots that the photo shows, eyes included, and where each comes from in base pixels.
#[inline(never)]
fn skin(s: &Surface, frame: &Frame, density: f64, chance: &mut Chance) -> (Block, Vec<[f64; 2]>) {
    let finer = density.sqrt();
    let spacing = |p: [f64; 2]| s.spacing.d[s.pixel(p[0], p[1])] as f64;
    let at = s.candidates((260_000.0 * density) as usize, chance);
    let mut bound = Vec::with_capacity(at.len());
    let mut places = Vec::with_capacity(at.len());
    each(at.len(), |i| {
        let (t, w) = s.bind(at[i]);
        bound.push((t, w));
        places.push(frame.place(s, frame.deep(s, at[i]), t, w));
    });
    let mut radius = Vec::with_capacity(at.len());
    each(at.len(), |i| radius.push(spacing(at[i]) * frame.k / finer));
    let keep = spread_out(&places, &radius);
    let px: Vec<[f64; 2]> = keep.iter().map(|&i| at[i]).collect();
    let block = Block {
        name: "skin",
        places: keep.iter().map(|&i| places[i]).collect(),
        colours: px.iter().map(|p| s.colour(p[0], p[1])).collect(),
        normals: px.iter().map(|&p| frame.facing(frame.deep(s, p), s.normal(p))).collect(),
        sizes: px.iter().map(|&p| spacing(p) / SPACING / finer).collect(),
        triangles: keep.iter().map(|&i| bound[i].0).collect(),
        weights: keep.iter().map(|&i| bound[i].1).collect(),
    };
    (block, px)
}

/// An eyeball: `b` is what the photo shows of it. `light`: how bright the light parts of the skin are.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn eye(s: &Surface, frame: &Frame, which: usize, mut b: Block, tint: Option<Tint>, light: f64, finer: f64, chance: &mut Chance) -> (Eyeball, Block) {
    b.name = ["eyeR", "eyeL"][which];
    let ring: Vec<[f64; 2]> = [&EYE_R, &EYE_L][which].iter().map(|&i| [frame.cage[i][0], frame.cage[i][1]]).collect();
    let (mid, r) = s.iris(which);
    let (t, w) = s.bind(mid);
    let deep = frame.deep(s, mid);
    let c = frame.place(s, deep, t, w);
    let r = r * frame.k * frame.f * (1.0 - frame.units(deep)[2] / CAMERA);
    let iris = [c[0], c[1]];
    if let Some([inner, outer]) = tint {
        for (c, p) in b.colours.iter_mut().zip(&b.places) {
            let d = hypot(p[0] - iris[0], p[1] - iris[1]) / r;
            let amount = ((1.04 - d) / 0.16).clamp(0.0, 1.0) * ((d - 0.2) / 0.16).clamp(0.0, 1.0);
            let t = add(inner, scale(sub(outer, inner), ((d - 0.45) / 0.5).clamp(0.0, 1.0)));
            let lum = dot(*c, LUMA);
            let glint = ((lum - 120.0) / 80.0).clamp(0.0, 1.0);
            let new = add(scale(t, lum / dot(t, LUMA) * (1.0 - glint)), scale(*c, glint));
            *c = add(scale(*c, 1.0 - amount), scale(new, amount)); // tint only: brightness stays
        }
    }
    whiten(&b.places, &mut b.colours, iris, r, light);
    // The eye looks at the camera, so the centre of the ball lies right behind the iris.
    let size = norm([frame.to_face[0][1], frame.to_face[1][1], frame.to_face[2][1]]);
    let (low, high) = ring.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[0]), h.max(p[0])));
    let ball = [iris[0], iris[1], (library().eyeballs[which][3] * size).max(1.15 * (high - low) / 2.0)];
    let more = complete(&b.places, &b.colours, &ring, ball, r, chance, 8.5 / finer);
    b.sizes.extend(vec![0.52 / finer; more.places.len()]);
    b.places.extend(more.places);
    b.colours.extend(more.colours);
    b.normals.extend(more.normals);
    b.triangles = vec![s.triangles.len() + 1; b.places.len()]; // a triangle that never moves
    b.weights = vec![[1.0, 0.0, 0.0]; b.places.len()];
    (Eyeball { ball: ball.map(round), shadow: more.shadow, under: more.under }, b)
}

/// Fresh skin that appears behind the lash line when an eye closes. `moves`: how it closes; `up`: the edge of the lid.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn lid(s: &Surface, frame: &Frame, skin: &Block, tree: &Tree<3>, moves: &[V3], up: [usize; 7], finer: f64, chance: &mut Chance) -> Block {
    const TRIES: usize = 9000;
    let gap = 15.0 / finer;
    let moving: Vec<usize> = (0..s.triangles.len()).filter(|&t| s.triangles[t].iter().any(|&i| norm(moves[i]) > 14.0)).collect();
    let corners: Vec<[V3; 3]> = moving.iter().map(|&t| s.triangles[t].map(|i| add(frame.cage[i], moves[i]))).collect();
    let which = chance.choose(corners.iter().map(|c| norm(cross(sub(c[1], c[0]), sub(c[2], c[0])))), TRIES);
    let uv = chance.parts(2 * TRIES);
    let mix = |c: &[V3; 3], w: V3| add(add(scale(c[0], w[0]), scale(c[1], w[1])), scale(c[2], w[2]));
    let tries: Vec<(usize, V3)> = which
        .iter()
        .zip(uv.chunks_exact(2))
        .map(|(&c, uv)| {
            let (u, v) = if uv[0] + uv[1] > 1.0 { (1.0 - uv[0], 1.0 - uv[1]) } else { (uv[0], uv[1]) };
            (c, [1.0 - (u + v), u, v])
        })
        .collect();
    let closed: Vec<[f64; 2]> = (0..skin.places.len())
        .map(|i| add(skin.places[i], mix(&s.triangles[skin.triangles[i]].map(|k| moves[k]), skin.weights[i])))
        .map(|v| [v[0], v[1]])
        .collect();
    let closed = Tree::new(&closed);
    let flat = |&(c, w): &(usize, V3)| {
        let q = mix(&corners[c], w);
        [q[0], q[1]]
    };
    let free: Vec<(usize, V3)> = tries.into_iter().filter(|t| closed.closest(flat(t)).0 > gap * 0.87).collect();
    let keep = spread_out(&free.iter().map(flat).collect::<Vec<_>>(), &vec![gap; free.len()]);
    // colour comes from the skin just above the lashes
    let mut lash: Vec<V3> = up.iter().map(|&i| s.points[i]).collect();
    lash.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (lx, ly): (Vec<f64>, Vec<f64>) = lash.iter().map(|p| (p[0], p[1])).unzip();
    let mut b = Block::default();
    for (c, w) in keep.into_iter().map(|i| free[i]) {
        let t = moving[c];
        let q = mix(&s.triangles[t].map(|i| s.points[i]), w);
        let place = add(mix(&s.triangles[t].map(|i| frame.cage[i]), w), [0.0, 0.0, 6.0]);
        b.colours.push(s.colour(q[0], q[1].min(interp(q[0], &lx, &ly) - 5.5)));
        b.normals.push(skin.normals[tree.closest(place).1]);
        b.places.push(place);
        b.sizes.push(0.78 / finer);
        b.triangles.push(t);
        b.weights.push(w);
    }
    b
}

/// Teeth and tongue, the points that carry them, and all triangles.
#[inline(never)]
fn mouth(s: &Surface, f: &Frame, skin: &Block, shapes: &mut Vec<(String, Vec<V3>)>, chance: &mut Chance) -> (Block, Vec<V3>, Vec<[usize; 3]>) {
    let (lib, cage) = (library(), &f.cage);
    let wide = ((cage[291][0] - cage[61][0]).abs() / (f.to_face[0][0].abs() * lib.mouth_width)).clamp(0.85, 1.2);
    let lips = scale([78, 82, 13, 312, 308].iter().fold([0.0; 3], |v, &i| add(v, cage[i])), 0.2);
    let put = |v: V3| add(scale(turn(&f.to_face, sub(v, lib.lip_middle)), wide), lips);
    let gap = cage[13][1] - cage[14][1];
    let mut edge = cage[13][1] - (30.0 + 0.5 * gap).clamp(30.0, 75.0); // the upper teeth end this far below the lip
    if let Some(shown) = teeth_in_photo(s, f) {
        edge = edge.min(shown.max(edge - 60.0));
    }

    let size = norm([f.to_face[0][1], f.to_face[1][1], f.to_face[2][1]]);
    let straight = f.to_face.map(|r| scale(r, 1.0 / size));
    let upper = |t: &[f64; 11]| t[9] > 0.0;
    let gum = |t: &[f64; 11]| t[10] > 0.0;
    let mut p: Vec<V3> = lib.teeth.iter().map(|t| put([t[0], t[1], t[2]])).collect();
    for (up, y, back) in [(true, edge, 2.0), (false, edge - 16.0, -18.0)] {
        let now = put([0.0, lib.teeth_edges[!up as usize], lib.lip_middle[2]])[1];
        p.iter_mut().zip(&lib.teeth).filter(|(_, t)| upper(t) == up).for_each(|(p, _)| *p = add(*p, [0.0, y - now, back]));
    }
    let mut front: Vec<f64> =
        p.iter().zip(&lib.teeth).filter(|(p, t)| upper(t) && !gum(t) && (p[0] - lips[0]).abs() < 100.0).map(|(p, _)| p[2]).collect();
    front.sort_unstable_by(f64::total_cmp);
    let last = front.len().saturating_sub(40);
    let ahead = median(&mut front[last..]);
    let behind_lips = (cage[13][2].min(cage[14][2]) - 8.0 - ahead).min(0.0); // never poke through thin lips
    p.iter_mut().for_each(|p| p[2] += behind_lips);
    let ahead = ahead + behind_lips;
    let light = (quantile(&mut skin.colours.iter().map(|&c| dot(c, LUMA)).collect::<Vec<_>>(), 0.9) / 185.0).clamp(0.6, 1.05);
    // a black-and-white photo gets a grey tongue
    let vivid = (quantile(&mut skin.colours.iter().map(|c| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])).collect::<Vec<_>>(), 0.9) / 12.0).min(1.0);
    let grey = |c: V3| add(scale([dot(c, LUMA); 3], 1.0 - vivid), scale(c, vivid));
    let mut b = Block { name: "mouth", ..Block::default() };
    for (p, t) in p.iter().zip(&lib.teeth) {
        let shade = if gum(t) { 1.0 } else { ((p[2] - ahead + 546.0) / 430.0).clamp(0.35, 1.0) * (1.0 - 0.0011 * (p[0] - lips[0]).abs()) };
        b.colours.push(scale(if gum(t) { grey([t[6], t[7], t[8]]) } else { [t[6], t[7], t[8]] }, shade * light));
        b.normals.push(turn(&straight, [t[3], t[4], t[5]]));
        b.sizes.push(0.66);
    }

    // tongue: a small control grid, rows from back to tip and underside (depth from the teeth, height from their edge, half width)
    let rows = [[-586.0, 189.0, 190.0], [-386.0, 148.0, 205.0], [-246.0, 52.0, 178.0], [-118.0, -32.0, 108.0], [-100.0, -86.0, 84.0]]
        .map(|[z, y, w]: V3| [z + ahead, y + edge, w * wide / 1.08]);
    let mut grid = Vec::new();
    for (i, [z, y, w]) in rows.into_iter().enumerate() {
        for c in [-1.0, 0.0, 1.0] {
            grid.push([lips[0] + c * w, y - if c != 0.0 { 34.0 } else { 0.0 }, z - if c != 0.0 && i > 2 { 18.0 } else { 0.0 }]);
        }
    }
    let tongue = |u: f64, v: f64| -> V3 {
        let r = (u.clamp(0.0, 4.0) as usize).min(3);
        let t = u.clamp(0.0, 4.0) - r as f64;
        let f = |c: usize| rows[r][c] + (rows[r + 1][c] - rows[r][c]) * t;
        let narrow = if u > 3.4 && v.abs() > 0.8 { 0.88f64.sqrt() } else { 1.0 };
        let groove = v / 0.16;
        [lips[0] + v * f(2) * narrow, f(1) - 38.0 * v * v - 9.0 * exp(-groove * groove), f(0) - if u > 2.0 { 20.0 * v * v } else { 0.0 }]
    };
    const TRIES: usize = 14000;
    let us: Vec<f64> = (0..TRIES).map(|_| chance.between(0.15, 4.0)).collect();
    let vs: Vec<f64> = (0..TRIES).map(|_| chance.between(-1.0, 1.0)).collect();
    let all: Vec<V3> = us.iter().zip(&vs).map(|(&u, &v)| tongue(u, v)).collect();
    let keep = spread_out(&all, &[19.5; TRIES]);
    for &i in &keep {
        let (u, v, e) = (us[i], vs[i], 1e-2);
        let n = unit(cross(sub(tongue((u + e).min(4.0), v), tongue((u - e).max(0.0), v)), sub(tongue(u, v + e), tongue(u, v - e))));
        let n = if n[1] + n[2] < 0.0 { scale(n, -1.0) } else { n };
        let groove = v / 0.12;
        let shade = 0.5 + 0.4 * n[2] + 0.25 * n[1] - 0.18 * exp(-groove * groove) + 0.0004 * (all[i][2] - ahead + 286.0);
        b.colours.push(scale(grey([200.0, 96.0, 98.0]), shade.clamp(0.35, 1.1) * chance.between(0.93, 1.05) * light));
        b.normals.push(n);
        b.sizes.push(0.85);
    }

    // three points ride on the jaw and carry the lower teeth; the tongue follows the same swing
    let ride = lib.jaw_points.map(put);
    let swing = lib.jaw_moves.map(|v| scale(turn(&f.to_face, v), wide));
    let mut plane: Vec<f64> = ride.iter().flat_map(|r| [r[0], r[2], 1.0]).collect();
    let mut follow: Vec<f64> = swing.iter().flatten().copied().collect();
    solve(&mut plane, &mut follow, 3);
    let n0 = cage.len(); // 468..470 jaw, 471 fixed, 472.. tongue
    let mut points = cage.clone();
    points.extend(ride);
    points.push(add(put(lib.jaw_points[2]), [0.0, 200.0, 0.0]));
    points.extend(&grid);
    for (name, moves) in shapes.iter_mut() {
        moves.resize(points.len(), [0.0; 3]);
        if name == "jawOpen" {
            moves[n0..n0 + 3].copy_from_slice(&swing);
            for (m, g) in moves[n0 + 4..].iter_mut().zip(&grid) {
                *m = [0, 1, 2].map(|k| g[0] * follow[k] + g[2] * follow[3 + k] + follow[6 + k]);
            }
        }
    }
    for (name, rows) in [
        ("tongueUp", [[0.0, 0.0, 0.0], [0.0, 18.0, 0.0], [0.0, 74.0, 0.0], [0.0, 142.0, 14.0], [0.0, 74.0, 18.0]]), // tip behind the upper teeth: t d n l
        ("tongueOut", [[0.0, 0.0, 15.0], [0.0, 10.0, 45.0], [0.0, 36.0, 88.0], [0.0, 62.0, 146.0], [0.0, 70.0, 132.0]]), // tip between the teeth: th
        ("tongueBack", [[0.0, 65.0, 0.0], [0.0, 112.0, -12.0], [0.0, 55.0, -45.0], [0.0, -6.0, -70.0], [0.0, -6.0, -70.0]]), // back to the palate: k g ng
        ("tongueHigh", [[0.0, 20.0, 0.0], [0.0, 72.0, 8.0], [0.0, 96.0, 12.0], [0.0, 34.0, 6.0], [0.0, 30.0, 6.0]]), // high and forward: ee y
    ] {
        let mut moves = vec![[0.0; 3]; n0 + 4];
        rows.iter().for_each(|&r| moves.extend([r; 3]));
        shapes.push((name.into(), moves));
    }

    let count = s.triangles.len();
    let at = |r: usize, c: usize| n0 + 4 + 3 * r + c;
    let mut triangles = s.triangles.clone();
    triangles.extend([[n0, n0 + 1, n0 + 2], [n0 + 3; 3]]);
    let cells = || (0..4).flat_map(|r| [(r, 0), (r, 1)]);
    triangles.extend(cells().map(|(r, c)| [at(r, c), at(r, c + 1), at(r + 1, c)]));
    triangles.extend(cells().map(|(r, c)| [at(r, c + 1), at(r + 1, c), at(r + 1, c + 1)]));
    let (u, v) = (sub(ride[1], ride[0]), sub(ride[2], ride[0]));
    let n = cross(u, v);
    for (p, t) in p.iter().zip(&lib.teeth) {
        // the lower teeth hang on the three jaw points, the upper ones never move
        let d = sub(*p, ride[0]);
        let (a, b_) = (dot(cross(d, v), n) / dot(n, n), dot(cross(u, d), n) / dot(n, n));
        b.triangles.push(if upper(t) { count + 1 } else { count });
        b.weights.push(if upper(t) { [1.0, 0.0, 0.0] } else { [1.0 - (a + b_), a, b_] });
    }
    for &i in &keep {
        let r = (us[i] as usize).min(3);
        let (fu, c) = (us[i] - r as f64, (vs[i] >= 0.0) as usize);
        let fv = vs[i] + 1.0 - c as f64;
        let first = fu + fv <= 1.0;
        b.triangles.push(count + 2 + r * 2 + c + if first { 0 } else { 8 });
        b.weights.push(if first { [1.0 - fu - fv, fv, fu] } else { [1.0 - fu, 1.0 - fv, fu + fv - 1.0] });
    }
    b.places = p.into_iter().chain(keep.iter().map(|&i| all[i])).collect();
    hanging_tongue(&mut b, &mut points, &mut triangles, shapes, |c| scale(grey(c), light), chance);
    (b, points, triangles)
}

/// The second tongue has this many control points from back to tip and from side to side, and so many triangles, the last ones of the face.
const HANGING: (usize, usize) = (8, 5);
pub const HANGING_TRIANGLES: usize = 2 * (HANGING.0 - 1) * (HANGING.1 - 1);

/// A second tongue, which hangs over the lower lip and fits this person's open grin. It waits below the mouth, where no player shows it, until `tongueShow` moves it out.
#[inline(never)]
fn hanging_tongue(
    b: &mut Block, points: &mut Vec<V3>, triangles: &mut Vec<[usize; 3]>, shapes: &mut Vec<(String, Vec<V3>)>, tint: impl Fn(V3) -> V3, chance: &mut Chance,
) {
    let pull = |name: &str, i: usize| shapes.iter().find(|s| s.0 == name).unwrap().1[i];
    let grin = |i: usize| add(add(points[i], scale(pull("jawOpen", i), 0.5)), scale(add(pull("smileL", i), pull("smileR", i)), 0.8));
    let (inner, lip, low, jaw) = (grin(14), grin(16), grin(17), pull("jawOpen", 17));
    let (front, wide) = (inner[2].max(lip[2]), 0.235 * (points[291][0] - points[61][0]));
    // its middle from back to tip: height, depth, half width
    let rows = [
        [inner[1] + 75.0, inner[2] - 190.0, 0.9 * wide],
        [inner[1] + 55.0, front - 50.0, 0.97 * wide],
        [inner[1] + 26.0, front + 42.0, wide],
        [low[1] + 15.0, front + 58.0, 0.98 * wide],
        [low[1] - 85.0, front + 18.0, 0.66 * wide],
    ];
    let place = |u: f64, v: f64| -> V3 {
        let at = (u * 4.0).min(3.0).floor();
        let (t, i) = (u * 4.0 - at, at as usize);
        let [y, z, w] = [0, 1, 2].map(|k| {
            let [a, b, c, d] = [rows[i.saturating_sub(1)][k], rows[i][k], rows[i + 1][k], rows[(i + 2).min(4)][k]];
            b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
        });
        let (tip, side) = ((u - 0.55).max(0.0) / 0.45, v * v);
        [inner[0] + v * w, y + tip * tip * (14.0 * side + 44.0 * side * side) - 8.0 * side, z - 30.0 * side - 8.0 * exp(-side / 0.06)]
    };
    let hidden = |p: V3| add(sub(p, scale(jaw, 0.5)), [0.0, -350.0, -240.0]);

    let (first, corner) = (triangles.len(), points.len());
    let (long, across) = (HANGING.0 - 1, HANGING.1 - 1);
    let at = |r: usize, c: usize| corner + r * HANGING.1 + c;
    for r in 0..long {
        for c in 0..across {
            triangles.extend([[at(r, c), at(r, c + 1), at(r + 1, c)], [at(r, c + 1), at(r + 1, c), at(r + 1, c + 1)]]);
        }
    }
    let mut out = vec![[0.0; 3]; corner];
    out[corner - 15..].fill([0.0, -450.0, -100.0]); // the tongue for talking makes room
    for r in 0..=long {
        points.extend((0..=across).map(|c| hidden(place(r as f64 / long as f64, 2.0 * c as f64 / across as f64 - 1.0))));
    }
    out.resize(points.len(), [0.0, 350.0, 240.0]);
    for (name, moves) in shapes.iter_mut() {
        moves.resize(points.len(), if name == "jawOpen" { jaw } else { [0.0; 3] });
    }
    shapes.push(("tongueShow".into(), out));

    const TRIES: usize = 14000;
    let us = chance.parts(TRIES);
    let vs: Vec<f64> = (0..TRIES).map(|_| chance.between(-1.0, 1.0)).collect();
    let all: Vec<V3> = us.iter().zip(&vs).map(|(&u, &v)| place(u, v)).collect();
    for i in spread_out(&all, &[13.5; TRIES]) {
        let (u, v, e) = (us[i], vs[i], 5e-3);
        let n = unit(cross(sub(place((u + e).min(1.0), v), place((u - e).max(0.0), v)), sub(place(u, v + e), place(u, v - e))));
        let n = if n[1] + n[2] < 0.0 { scale(n, -1.0) } else { n };
        let shade = 0.44 + 0.48 * n[2] + 0.42 * n[1] - 0.2 * v * v * v * v - 0.3 * exp(-v * v / 0.04); // darker at the sides and along the middle
        let deep = 0.62 + 0.38 * (u / 0.36).min(1.0);
        b.colours.push(scale(tint([246.0, 120.0, 122.0]), shade.clamp(0.3, 1.1) * deep * chance.between(0.93, 1.05)));
        b.normals.push(n);
        b.sizes.push(0.85);
        b.places.push(hidden(all[i]));
        let (r, c) = (((u * long as f64) as usize).min(long - 1), (((v + 1.0) * 0.5 * across as f64) as usize).min(across - 1));
        let (fu, fv) = (u * long as f64 - r as f64, (v + 1.0) * 0.5 * across as f64 - c as f64);
        let near = fu + fv <= 1.0;
        b.triangles.push(first + 2 * (r * across + c) + !near as usize);
        b.weights.push(if near { [1.0 - fu - fv, fv, fu] } else { [1.0 - fu, 1.0 - fv, fu + fv - 1.0] });
    }
}

/// Height of the upper teeth's edge if the photo shows them, in the final frame.
#[inline(never)]
fn teeth_in_photo(s: &Surface, f: &Frame) -> Option<f64> {
    let p = |i: usize| s.points[i];
    let pairs = [(82, 87), (13, 14), (312, 317)];
    if pairs.iter().any(|&(u, l)| p(l)[1] - p(u)[1] < 8.0) {
        return None;
    }
    let lab: Floats = lab(&s.colours, [1.0; 3]);
    let skin: Vec<usize> = (0..s.face.d.len()).filter(|&i| s.face.d[i] && !s.mouth.d[i]).collect();
    let usual = |k: usize| median(&mut skin.iter().map(|&i| lab.d[i * 3 + k] as f64).collect::<Vec<_>>());
    let pale = 0.62 * hypot(usual(1), usual(2)) + 6.0;
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for (u, l) in pairs {
        let (x, top, end) = (p(u)[0], p(u)[1] + 0.5, p(l)[1] - 0.25);
        let rows: Vec<f64> = (0..).map(|i| top + i as f64 * 0.25).take_while(|&y| y < end).collect();
        let c: Vec<V3> = rows
            .iter()
            .map(|&y| {
                let five = [-1.5, -0.75, 0.0, 0.75, 1.5].map(|d| s.pixel(x + d, y));
                [0, 1, 2].map(|k| five.iter().map(|&i| lab.d[i * 3 + k] as f64).sum::<f64>() / 5.0)
            })
            .collect();
        let most = c.iter().fold(0.0f64, |m, c| m.max(c[0]));
        let tooth: Vec<bool> = c.iter().map(|c| c[0] > (most * 0.72).max(45.0) && hypot(c[1], c[2]) < pale).collect();
        if tooth.iter().filter(|&&t| t).count() * 4 < tooth.len() {
            continue;
        }
        let first = tooth.iter().position(|&t| t)?;
        let run = tooth[first..].iter().position(|&t| !t).map_or(tooth.len(), |n| first + n);
        xs.push(x);
        ys.push(rows[run - 1]);
    }
    if xs.len() < 2 {
        return None;
    }
    // teeth do not move with an expression: straighten the point, but don't take the expression out of it
    Some(f.straight(f.in_sight([median(&mut xs), median(&mut ys), p(13)[2]]))[1])
}
