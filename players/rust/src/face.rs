//! The .masc file: see spec/masc-format.md.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use crate::json::Json;
use crate::language::Language;
use crate::{Error, Result};

/// What a `.masc` file holds: the dots, the mesh they sit on, and how it moves.
pub struct Face {
    pub(crate) name: String,
    pub(crate) count: usize,
    pub(crate) positions: Vec<f64>,
    pub(crate) colors: Vec<f64>,
    pub(crate) normals: Vec<f64>,
    pub(crate) sizes: Vec<f64>,
    /// For every dot: its triangle and two weights.
    pub(crate) bind: Vec<(usize, f64, f64)>,
    pub(crate) points: Vec<f64>,
    pub(crate) triangles: Vec<[usize; 3]>,
    /// The triangles of the tongue and the shape that sticks it out. Faces from before 0.2 have none.
    pub(crate) tongue: Option<(std::ops::Range<usize>, usize)>,
    /// For every shape: the control points that it moves, and by how much.
    pub(crate) pull: Vec<Vec<(usize, [f64; 3])>>,
    pub(crate) eyes: [Eye; 2],
    pub(crate) lids: [Group; 2],
    pub(crate) skin: Group,
    pub(crate) rig: Rig,
    /// Right eye, left eye, mouth: the dots behind the opening, and its edge.
    pub(crate) openings: [(Group, Vec<usize>); 3],
    pub(crate) shapes: Vec<String>,
    pub(crate) mouth: Vec<bool>,
    pub(crate) expressions: Vec<(String, Expression)>,
    pub(crate) moves: Vec<(String, Move)>,
    pub(crate) habits: Vec<Habit>,
    pub(crate) visemes: Vec<MouthShape>,
    pub(crate) tour: Vec<(String, f64)>,
    pub(crate) ipa: HashMap<Vec<char>, Sound>,
    pub(crate) names: HashMap<String, usize>,
    pub(crate) languages: Vec<Arc<Language>>,
    pub(crate) text: String,
}

/// The first dot and how many there are.
pub(crate) type Group = (usize, usize);
/// Pairs of a shape and its strength.
pub(crate) type Pose = Vec<(usize, f64)>;

/// A ball that turns behind the lids. The first dots of its group are the shadow of the lid, the last ones the clean eyeball under it.
pub(crate) struct Eye {
    pub group: Group,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub shadow: usize,
    pub under: usize,
}
/// The shapes that the player moves by itself. Pairs are left, right.
pub(crate) struct Rig {
    pub blink: [usize; 2],
    pub wide: [usize; 2],
    pub smile: [usize; 2],
    pub sneer: [usize; 2],
    pub inner: [usize; 2],
    pub outer: [usize; 2],
    pub lids_up: usize,
    pub lids_down: usize,
    pub mouth_close: usize,
    pub jaw_open: usize,
    pub lips_shut: usize,
    pub lower_lip_up: usize,
}
pub(crate) struct Habit {
    pub often: f64,
    pub from: f64,
    pub to: f64,
    pub left: Pose,
    pub right: Pose,
    pub sided: bool,
    pub rest: bool,
}
pub(crate) struct MouthShape {
    pub hold: f64,
    pub pose: Pose,
    pub to: Pose,
}
pub(crate) struct Sound {
    pub viseme: usize,
    pub strength: f64,
    pub seconds: f64,
}

fn pose(v: &Json) -> Pose {
    v.numbers().chunks_exact(2).map(|p| (p[0] as usize, p[1])).collect()
}

// ---- Small programs for movement ----

fn calc(what: usize, a: f64, b: f64) -> f64 {
    match what {
        0 => a + b,
        1 => a - b,
        2 => a * b,
        3 => a / b,
        4 => a.min(b),
        5 => a.max(b),
        6 => a.abs(),
        7 => a.floor(),
        8 => a.sqrt(),
        9 => a.sin(),
        10 => a.cos(),
        11 => a.exp(),
        12 => a.max(0.0).powf(b),
        _ => f64::from(u8::from(a < b)),
    }
}

pub(crate) struct Program {
    constants: Vec<f64>,
    once: Vec<usize>,
    /// Where each result is, if there is one.
    pub out: Vec<Option<usize>>,
}
impl Program {
    fn new(v: &Json) -> Self {
        let out = v["out"].wholes::<i64>().into_iter().map(|n| usize::try_from(n).ok()).collect();
        Self { constants: v["constants"].numbers(), once: v["once"].wholes(), out }
    }
    /// Whether every step uses numbers that are there by then.
    fn fits(&self, inputs: usize) -> bool {
        let ready = inputs + self.constants.len();
        self.once.chunks_exact(3).enumerate().all(|(i, o)| o[1] < ready + i && o[2] < ready + i)
    }
    /// How many numbers there are in the end.
    fn size(&self, inputs: usize) -> usize {
        inputs + self.constants.len() + self.once.len() / 3
    }
    /// Plain numbers: the inputs, then the constants, then one result after another.
    pub fn run(&self, inputs: &[f64]) -> Vec<f64> {
        let mut v = [inputs, &self.constants].concat();
        for o in self.once.chunks_exact(3) {
            v.push(calc(o[0], v[o[1]], v[o[2]]));
        }
        v
    }
}
pub(crate) struct Expression {
    pub program: Program,
    pub moving: bool,
    pub shapes: Vec<usize>,
}
impl Expression {
    fn fits(&self, shapes: usize) -> bool {
        let (p, n) = (&self.program, self.shapes.len());
        p.fits(1)
            && p.out.len() >= n + 5
            && p.out[..n].iter().all(Option::is_some)
            && p.out.iter().flatten().all(|&i| i < p.size(1))
            && self.shapes.iter().all(|&s| s < shapes)
    }
}
pub(crate) struct Move {
    pub program: Program,
    pub group: String,
    pub seconds: f64,
    pub view: bool,
    pub lanes: usize,
    each: Vec<usize>,
}
impl Move {
    fn fits(&self) -> bool {
        let p = &self.program;
        let known = |e: &[usize]| if e[0] == 14 { e[1] < self.lanes && e[2] < p.size(4) } else { e[1..].iter().all(|&l| l < self.lanes) };
        p.fits(4)
            && p.out.len() >= 15
            && p.out.iter().flatten().all(|&l| l < self.lanes)
            && (13..1000).contains(&self.lanes)
            && self.each.chunks_exact(4).all(known)
    }
    /// The same for every dot, whole lists of n numbers at a time.
    pub fn all(&self, v: &[f64], lanes: &mut [f64], n: usize) {
        let cells = Cell::from_mut(lanes).as_slice_of_cells();
        let lane = |i: usize| &cells[i * n..][..n];
        for e in self.each.chunks_exact(4) {
            let to = lane(e[1]);
            if e[0] == 14 {
                to.iter().for_each(|d| d.set(v[e[2]]));
                continue;
            }
            let from = to.iter().zip(lane(e[2]).iter().zip(lane(e[3])));
            match e[0] {
                0 => from.for_each(|(d, (a, b))| d.set(a.get() + b.get())),
                1 => from.for_each(|(d, (a, b))| d.set(a.get() - b.get())),
                2 => from.for_each(|(d, (a, b))| d.set(a.get() * b.get())),
                what => from.for_each(|(d, (a, b))| d.set(calc(what, a.get(), b.get()))),
            }
        }
    }
}

// ---- The file ----

impl Face {
    /// Loads a `.masc` file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        Self::read(&crate::open(path.as_ref())?)
    }

    /// Reads the bytes of a `.masc` file, for example from `include_bytes!`.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        Self::content(&unpack(bytes, "MASC", ".masc")?).ok_or_else(|| Error::new("This .masc file is damaged"))
    }

    /// The name that the file was made with.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// How many dots the face has.
    pub fn count(&self) -> usize {
        self.count
    }

    pub(crate) fn shape(&self, name: &str) -> Option<usize> {
        self.shapes.iter().position(|s| s == name)
    }
    pub(crate) fn expression(&self, name: &str) -> Option<usize> {
        self.expressions.iter().position(|e| e.0 == name)
    }

    pub(crate) fn content(b: &[u8]) -> Option<Self> {
        let mut parts = HashMap::new();
        let mut rest = b;
        while !rest.is_empty() {
            let size = u32_at(rest, 4)?;
            parts.insert(rest.get(..4)?, rest.get(8..8 + size)?);
            rest = &rest[8 + size..];
        }
        let json = |name: &str| Json::parse(parts.get(name.as_bytes())?);
        let numbers = |name: &str, scale: f64| {
            let p = parts.get(name.as_bytes())?;
            let (n, wide) = (u32_at(p, 0)?, usize::from(*p.get(4)?));
            if n > p.len() {
                return None;
            }
            let mut out = vec![0.0; n * wide];
            for c in 0..wide {
                let lane = p.get(5 + c * (2 * n + 1)..)?.get(..2 * n + 1)?;
                let (steps, low, high) = (lane[0] == 1, &lane[1..=n], &lane[n + 1..]);
                let mut v = 0u16;
                for i in 0..n {
                    let x = u16::from_le_bytes([low[i], high[i]]);
                    v = if steps { v.wrapping_add(x) } else { x };
                    out[i * wide + c] = f64::from(v as i16) / scale;
                }
            }
            Some(out)
        };
        let (meta, m) = (json("META")?, json("MOVE")?);
        let group = |name: &str| {
            let g = meta["groups"][name].wholes::<usize>();
            Some((*g.first()?, *g.get(1)?))
        };
        let contour = |name: &str| meta["contours"][name].wholes::<usize>();
        let eye = |name: &str, side: &str| {
            let e = &meta["eyes"][side];
            let ball = e["ball"].numbers();
            Some(Eye {
                group: group(name)?,
                x: *ball.first()?,
                y: *ball.get(1)?,
                radius: *ball.get(2)?,
                shadow: e["shadow"].whole(),
                under: e["under"].whole(),
            })
        };
        let mut all = numbers("SHPS", 1.0)?.into_iter();
        let mut pull = Vec::new();
        for n in numbers("SHPN", 1.0)? {
            let flat: Vec<f64> = all.by_ref().take(n as usize * 4).collect();
            pull.push(flat.chunks_exact(4).map(|c| (c[0] as usize, [c[1], c[2], c[3]])).collect());
        }
        let shapes = m["shapes"].texts();
        let one = |name: &str| shapes.iter().position(|s| s == name);
        let two = |name: &str| Some([one(&format!("{name}L"))?, one(&format!("{name}R"))?]);
        let rig = Rig {
            blink: two("blink")?,
            wide: two("eyeWide")?,
            smile: two("smile")?,
            sneer: two("sneer")?,
            inner: two("browInner")?,
            outer: two("browOuter")?,
            lids_up: one("lidsUp")?,
            lids_down: one("lidsDown")?,
            mouth_close: one("mouthClose")?,
            jaw_open: one("jawOpen")?,
            lips_shut: one("lipsShut")?,
            lower_lip_up: one("lowerLipUp")?,
        };
        let own = meta["tongue"].wholes::<usize>();
        let tongue = match (own.as_slice(), one("tongueShow")) {
            (&[first, n], Some(shape)) => Some((first..first.checked_add(n)?, shape)),
            _ => None,
        };
        let face = Self {
            tongue,
            name: meta["name"].text().to_string(),
            count: meta["count"].whole(),
            positions: numbers("DOTP", 1000.0)?,
            colors: numbers("DOTC", 255.0)?,
            normals: numbers("DOTN", 100.0)?,
            sizes: numbers("DOTS", 100.0)?,
            bind: numbers("BIND", 1.0)?.chunks_exact(3).map(|b| (b[0] as usize, b[1] / 100.0, b[2] / 100.0)).collect(),
            points: numbers("MESH", 1000.0)?,
            triangles: numbers("TRIS", 1.0)?.chunks_exact(3).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect(),
            pull,
            eyes: [eye("eyeR", "R")?, eye("eyeL", "L")?],
            lids: [group("lidR")?, group("lidL")?],
            skin: group("skin")?,
            openings: [(group("eyeR")?, contour("eyeR")), (group("eyeL")?, contour("eyeL")), (group("mouth")?, contour("mouth"))],
            shapes,
            mouth: m["mouth"].wholes::<u8>().into_iter().map(|x| x == 1).collect(),
            expressions: m["expressions"]
                .map()
                .iter()
                .map(|(k, v)| (k.clone(), Expression { program: Program::new(v), moving: v["moving"].yes(), shapes: v["shapes"].wholes() }))
                .collect(),
            moves: m["moves"]
                .map()
                .iter()
                .map(|(k, v)| {
                    let (group, each) = (v["group"].text().to_string(), v["each"].wholes());
                    (
                        k.clone(),
                        Move { program: Program::new(v), group, seconds: v["seconds"].number(), view: v["view"].yes(), lanes: v["slots"].whole(), each },
                    )
                })
                .collect(),
            habits: m["habits"]
                .list()
                .iter()
                .map(|h| Habit {
                    often: h["often"].number(),
                    from: h["from"].number(),
                    to: h["to"].number(),
                    left: pose(&h["left"]),
                    right: pose(&h["right"]),
                    sided: h["sided"].yes(),
                    rest: h["rest"].yes(),
                })
                .collect(),
            visemes: m["visemes"].list().iter().map(|v| MouthShape { hold: v["hold"].number(), pose: pose(&v["pose"]), to: pose(&v["to"]) }).collect(),
            tour: m["tour"].list().iter().map(|t| (t[0].text().to_string(), t[1].number())).collect(),
            ipa: m["ipa"]
                .map()
                .iter()
                .map(|(k, v)| (k.chars().collect(), Sound { viseme: v[0].whole(), strength: v[1].number(), seconds: v[2].number() }))
                .collect(),
            names: m["names"].map().iter().map(|(k, v)| (k.clone(), v.whole())).collect(),
            text: m["text"].text().to_string(),
            languages: m["reading"].map().iter().map(|(_, v)| Arc::new(Language::new(v))).collect(),
            rig,
        };
        face.fits().then_some(face)
    }

    /// Whether everything in the file points at something that is there.
    fn fits(&self) -> bool {
        let (n, points, shapes) = (self.count, self.points.len() / 3, self.shapes.len());
        let inside = |g: &Group| g.0.checked_add(g.1).is_some_and(|end| end <= n);
        let known = |p: &Pose| p.iter().all(|&(s, _)| s < shapes);
        n > 0
            && self.sizes.len() == n
            && [&self.positions, &self.colors, &self.normals].iter().all(|v| v.len() == n * 3)
            && self.bind.len() == n
            && self.bind.iter().all(|b| b.0 < self.triangles.len())
            && self.triangles.iter().flatten().all(|&p| p < points)
            && self.tongue.iter().all(|(t, _)| t.end <= self.triangles.len())
            && self.pull.len() == shapes
            && self.mouth.len() == shapes
            && self.pull.iter().flatten().all(|p| p.0 < points)
            && self.eyes.iter().all(|e| inside(&e.group) && e.shadow <= e.group.1 && e.under <= e.group.1)
            && self.lids.iter().chain([&self.skin]).all(inside)
            && self.openings.iter().all(|(g, ring)| inside(g) && !ring.is_empty() && ring.iter().all(|&p| p < points))
            && self.expressions.iter().all(|(_, e)| e.fits(shapes))
            && self.moves.iter().all(|(_, m)| m.fits())
            && self.habits.iter().all(|h| known(&h.left) && known(&h.right))
            && self.visemes.iter().all(|v| known(&v.pose) && known(&v.to))
            && self.ipa.values().all(|s| s.viseme < self.visemes.len())
            && !self.tour.is_empty()
            && self.tour.iter().map(|t| t.0.as_str()).chain(["neutral"]).all(|t| t == "talk" || self.expression(t).is_some())
            && self.habits.iter().any(|h| !h.rest)
            && self.languages.iter().any(|l| l.code == "en")
    }
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Face").field("name", &self.name).field("count", &self.count).finish_non_exhaustive()
    }
}

fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// The content of a .masc or .lang file.
pub(crate) fn unpack(b: &[u8], sign: &str, kind: &str) -> Result<Vec<u8>> {
    if b.len() < 12 || !b.starts_with(sign.as_bytes()) {
        return Err(Error::new(format!("This is not a {kind} file")));
    }
    if b[4] != 1 {
        return Err(Error::new(format!("This {kind} file has version {}. This player reads version 1", b[4])));
    }
    let size = u32_at(b, 8).unwrap_or(0);
    if size > 64_000_000 {
        return Err(Error::new(format!("This {kind} file is too large")));
    }
    inflate(&b[12..], size).ok_or_else(|| Error::new(format!("This {kind} file is damaged")))
}

// ---- Raw DEFLATE ----

struct Bits<'a> {
    s: &'a [u8],
    at: usize,
    hold: u32,
    have: u32,
}
impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<usize> {
        while self.have < n {
            self.hold |= u32::from(*self.s.get(self.at)?) << self.have;
            self.at += 1;
            self.have += 8;
        }
        let v = self.hold & ((1 << n) - 1);
        self.hold >>= n;
        self.have -= n;
        Some(v as usize)
    }
}

struct Codes {
    counts: [usize; 16],
    symbols: Vec<usize>,
}
impl Codes {
    fn new(lengths: &[usize]) -> Self {
        let mut counts = [0; 16];
        lengths.iter().for_each(|&l| counts[l] += 1);
        counts[0] = 0;
        let mut first = [0; 16];
        for i in 1..16 {
            first[i] = first[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0; lengths.len()];
        for (i, &l) in lengths.iter().enumerate().filter(|(_, &l)| l > 0) {
            symbols[first[l]] = i;
            first[l] += 1;
        }
        Self { counts, symbols }
    }
    fn next(&self, bits: &mut Bits) -> Option<usize> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in &self.counts[1..] {
            code |= bits.take(1)?;
            if code < first + count {
                return self.symbols.get(index + code.checked_sub(first)?).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

fn inflate(s: &[u8], size: usize) -> Option<Vec<u8>> {
    const LENGTH: [usize; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const EXTRA: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const BACK: [usize; 30] =
        [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut out = Vec::with_capacity(size);
    let mut bits = Bits { s, at: 0, hold: 0, have: 0 };
    loop {
        let last = bits.take(1)? == 1;
        let (letters, steps) = match bits.take(2)? {
            0 => {
                (bits.hold, bits.have) = (0, 0);
                let n = usize::from(u16::from_le_bytes(s.get(bits.at..bits.at + 2)?.try_into().ok()?));
                out.extend_from_slice(s.get(bits.at + 4..bits.at + 4 + n)?);
                bits.at += 4 + n;
                if last || out.len() > size {
                    return (out.len() == size).then_some(out);
                }
                continue;
            }
            1 => {
                let mut l = [8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (Codes::new(&l), Codes::new(&[5; 30]))
            }
            2 => {
                let (a, b, c) = (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
                let mut l = [0; 19];
                for &i in &ORDER[..c] {
                    l[i] = bits.take(3)?;
                }
                let (codes, mut all) = (Codes::new(&l), Vec::with_capacity(a + b));
                while all.len() < a + b {
                    let (value, times) = match codes.next(&mut bits)? {
                        16 => (*all.last()?, 3 + bits.take(2)?),
                        17 => (0, 3 + bits.take(3)?),
                        18 => (0, 11 + bits.take(7)?),
                        k => (k, 1),
                    };
                    all.resize(all.len() + times, value);
                }
                (Codes::new(&all[..a]), Codes::new(&all[a..a + b]))
            }
            _ => return None,
        };
        loop {
            match letters.next(&mut bits)? {
                k @ 0..=255 => out.push(k as u8),
                256 => break,
                k => {
                    let length = LENGTH.get(k - 257)? + bits.take(EXTRA[k - 257])?;
                    let d = steps.next(&mut bits)?;
                    let from = out.len().checked_sub(BACK.get(d)? + bits.take((d as u32 / 2).saturating_sub(1))?)?;
                    (from..from + length).for_each(|i| out.push(out[i]));
                }
            }
            if out.len() > size {
                return None;
            }
        }
        if last {
            return (out.len() == size).then_some(out);
        }
    }
}
