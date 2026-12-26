//! Moves a face over time and draws it.

use std::hash::{BuildHasher, Hasher};
use std::path::Path;
use std::sync::Arc;

use crate::face::{Face, Group, Pose};
use crate::reader::{Line, Reader, Sound};
use crate::{ramp, Error, Result};

/// The colours of the dots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// One colour: [`Player::mono`].
    #[default]
    Mono,
    /// Those of the photo.
    Photo,
    /// By depth, from [`Player::near`] to [`Player::far`], through [`Player::mid`] if there is one.
    Depth,
}

/// An eye, as the person sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Side {
    Left,
    Right,
    Both,
}

/// Red, green and blue, from 0 to 1.
pub type Color = [f64; 3];

/// A dot of the picture. Sizes are in pixels, the opacity goes from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct Dot {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub color: Color,
    pub opacity: f64,
}

type Two = [f64; 2];
type Turn = [f64; 9];
/// How far the sound is, in seconds.
type Clock = Box<dyn FnMut() -> f64 + Send>;

struct Lid {
    side: Side,
    hold: f64,
    at: f64,
}
/// An animation that runs.
#[derive(Clone, Copy)]
struct Act {
    index: usize,
    enters: bool,
    exits: bool,
    length: f64,
    t: f64,
    clock: f64,
    speed: f64,
}
/// One of the small movements that a person does now and then.
struct Small {
    habit: usize,
    right: bool,
    hold: f64,
    rise: f64,
    fall: f64,
    size: f64,
    nod: f64,
    at: f64,
}

const LOOK: Two = [0.46, 0.4];

/// Moves a face over time. Call [`step`](Player::step) for every frame, then [`paint`](Player::paint).
pub struct Player {
    /// The colours of the dots.
    pub mode: Mode,
    /// The colour of [`Mode::Mono`].
    pub mono: Color,
    /// The colour of what is near, for [`Mode::Depth`].
    pub near: Color,
    /// The colour of what is far, for [`Mode::Depth`].
    pub far: Color,
    /// A colour halfway between them, for [`Mode::Depth`]. Without it they blend directly.
    pub mid: Option<Color>,
    /// Without a background, the picture is see-through.
    pub background: Option<Color>,
    /// The size of the face in the picture.
    pub zoom: f64,
    /// The size of the dots.
    pub dot_size: f64,
    /// How much the face moves by itself: 0 is not at all.
    pub idle: f64,
    /// Whether the head turns slowly from side to side, until you turn it.
    pub sway: bool,
    /// Whether the eyes blink by themselves.
    pub blinks: bool,
    /// Whether the eyes wander by themselves.
    pub glances: bool,

    face: Arc<Face>,
    reader: Reader,
    seed: i64,

    // The dots as they are now, and the control points of the mesh under them
    pos: Vec<f64>,
    visible: Vec<f64>,
    light: Vec<f64>,
    turned_by: Turn,
    points: Vec<f64>,
    light_at_rest: Vec<f64>,
    base: Vec<f64>,
    weights: Vec<f64>,

    // What was asked for
    expression: usize,
    since: f64,
    custom: Option<Vec<f64>>,
    held: Option<Vec<f64>>,
    line: Option<Line>,
    line_at: f64,
    sound: Option<Clock>,
    heard: f64,
    quiet: f64,
    hearing: bool,
    repeats: bool,
    tour: Option<usize>,
    tour_left: f64,
    look_at: Option<Two>,
    spot: Option<Two>,
    lids: Vec<Lid>,
    act: Option<Act>,
    waiting: Option<Act>,
    gone: bool,
    covered: bool,

    // Head and eyes
    yaw: f64,
    pitch: f64,
    back: Option<Two>,
    touched: bool,
    clock: f64,
    head: [f64; 3],
    eyes: [f64; 3],
    swayed: Two,
    glance: Two,
    next_blink: f64,
    next_glance: f64,

    // Small movements
    life_t: f64,
    life_next: f64,
    life_shift: f64,
    phase: [f64; 12],
    seat: [f64; 3],
    at: [f64; 3],
    speed: [f64; 3],
    running: Vec<Small>,

    // For drawing
    aspect: f64,
    middle: [f64; 3],
    apart: f64,
    lift: f64,
    own: Vec<f64>,
    flat: Vec<Two>,
    lanes: Vec<f64>,
    found: Vec<Dot>,
    depth: Vec<f64>,
    sorted: Vec<Dot>,
}

/// # What you can tell it
impl Player {
    /// A player for a face. Several players can share one, in an [`Arc`].
    pub fn new(face: impl Into<Arc<Face>>) -> Self {
        let any = std::collections::hash_map::RandomState::new().build_hasher().finish();
        Self::with_seed(face, any as u32)
    }

    /// The same seed gives the same blinks and small movements.
    pub fn with_seed(face: impl Into<Arc<Face>>, seed: u32) -> Self {
        let face: Arc<Face> = face.into();
        let (n, shapes) = (face.count, face.shapes.len());
        let c = &face.colors;
        let own: Vec<f64> = (0..n).map(|i| c[i * 3] * 0.3 + c[i * 3 + 1] * 0.59 + c[i * 3 + 2] * 0.11).collect();
        let mut bright: Vec<f64> = own[..face.skin.1].iter().step_by(7).copied().collect();
        bright.sort_by(f64::total_cmp);
        let lift = bright.get((bright.len() as f64 * 0.8) as usize).map_or(1.0, |b| (0.66 / b.max(0.05)).clamp(0.85, 2.6));
        let [r, l] = &face.eyes;
        let mut player = Self {
            mode: Mode::Mono,
            mono: [0.80, 0.93, 0.92],
            near: [1.0, 0.80, 0.62],
            far: [0.16, 0.36, 0.44],
            mid: None,
            background: None,
            zoom: 1.0,
            dot_size: 1.0,
            idle: 1.0,
            sway: true,
            blinks: true,
            glances: true,
            reader: Reader { languages: face.languages.clone() },
            seed: i64::from(seed % 2_147_483_646).max(1),
            pos: face.positions.clone(),
            visible: vec![1.0; n],
            light: vec![1.0; n],
            turned_by: rotation(0.0, 0.0, 0.0),
            points: face.points.clone(),
            light_at_rest: lit(&face, &face.points),
            base: vec![0.0; shapes],
            weights: vec![0.0; shapes],
            expression: face.expression("neutral").unwrap_or(0),
            since: 0.0,
            custom: None,
            held: None,
            line: None,
            line_at: 0.0,
            sound: None,
            heard: 0.0,
            quiet: 0.0,
            hearing: false,
            repeats: false,
            tour: None,
            tour_left: 0.0,
            look_at: None,
            spot: None,
            lids: Vec::new(),
            act: None,
            waiting: None,
            gone: false,
            covered: false,
            yaw: 0.0,
            pitch: 0.0,
            back: None,
            touched: false,
            clock: 0.0,
            head: [0.0; 3],
            eyes: [0.0; 3],
            swayed: [0.0; 2],
            glance: [0.0; 2],
            next_blink: 1.8,
            next_glance: 1.2,
            life_t: 0.0,
            life_next: 0.0,
            life_shift: 0.0,
            phase: [0.0; 12],
            seat: [0.0; 3],
            at: [0.0; 3],
            speed: [0.0; 3],
            running: Vec::new(),
            aspect: 1.0,
            middle: [(r.x + l.x) / 2000.0, (r.y + l.y) / 2000.0, 0.35],
            apart: (l.x - r.x) / 2000.0,
            lift,
            own,
            flat: flatten(&face),
            lanes: Vec::new(),
            found: Vec::new(),
            depth: Vec::new(),
            sorted: Vec::new(),
            face,
        };
        for i in 0..12 {
            #[allow(clippy::approx_constant)] // the same number as in the other players
            let phase = player.between(0.0, 6.28);
            player.phase[i] = phase;
        }
        player.life_next = player.between(0.8, 1.8);
        player.life_shift = player.between(1.5, 3.0);
        player
    }

    /// The face that this player moves.
    pub fn face(&self) -> &Arc<Face> {
        &self.face
    }
    /// The names that [`express`](Player::express) takes.
    pub fn expressions(&self) -> impl Iterator<Item = &str> {
        self.face.expressions.iter().map(|e| e.0.as_str())
    }
    /// The names for [`enter`](Player::enter), [`exit`](Player::exit) and [`animate`](Player::animate).
    pub fn animations(&self) -> impl Iterator<Item = &str> {
        self.face.moves.iter().map(|m| m.0.as_str())
    }

    /// An expression: see [`expressions`](Player::expressions). It stays until the next one, also while the face talks.
    pub fn express(&mut self, name: &str) -> Result<()> {
        let index = self.face.expression(name).ok_or_else(|| Error::new(format!("Unknown expression \"{name}\"")))?;
        if self.tour.is_some() || self.repeats {
            self.stop();
        }
        self.begin(index);
        Ok(())
    }

    /// Shows what the face can do: `auto` goes through everything, `talk` repeats a sample speech.
    pub fn demo(&mut self, name: &str) -> Result<()> {
        match name {
            "auto" => {
                self.stop();
                self.tour = Some(0);
                self.perform();
            }
            "talk" => {
                self.stop();
                self.speech();
            }
            _ => return Err(Error::new(format!("Unknown demo \"{name}\""))),
        }
        Ok(())
    }

    /// Your own mix of shapes, such as `[("smile", 0.6), ("browOuterL", 1.0)]`.
    pub fn shape<N: AsRef<str>>(&mut self, mix: impl IntoIterator<Item = (N, f64)>) -> Result<()> {
        let mut custom = vec![0.0; self.weights.len()];
        for (name, k) in mix {
            let name = name.as_ref();
            let find = |end: &str| self.face.shape(&format!("{name}{end}"));
            let which = find("").map_or([find("L"), find("R")], |i| [Some(i), None]);
            if which == [None; 2] {
                return Err(Error::new(format!("Unknown shape \"{name}\"")));
            }
            which.into_iter().flatten().for_each(|i| custom[i] += k);
        }
        self.calm();
        self.custom = Some(custom);
        Ok(())
    }

    /// Closes and opens both eyes.
    pub fn blink(&mut self) {
        self.lids.push(Lid { side: Side::Both, hold: 0.05, at: 0.0 });
    }
    /// Left or right, as the person sees it.
    pub fn wink(&mut self, side: Side) {
        self.lids.push(Lid { side, hold: 0.28, at: 0.0 });
    }

    /// Turns the eyes: right and up, -1 to 1.
    pub fn look(&mut self, x: f64, y: f64) {
        self.spot = None;
        self.look_at = Some([x.clamp(-1.2, 1.2), y.clamp(-1.2, 1.2)]);
        self.since = 0.0;
    }
    /// Eyes and head follow a point of the picture: -1 to 1, right and up. Call it again when the point moves.
    pub fn follow(&mut self, x: f64, y: f64) {
        self.look_at = None;
        self.spot = Some([x, y]);
    }
    /// The eyes wander by themselves again, after [`look`](Player::look) or [`follow`](Player::follow).
    pub fn look_around(&mut self) {
        if self.look_at.take().is_some() {
            self.since = 0.0;
        }
        self.spot = None;
    }

    /// Holds one of the 22 mouth shapes, for live speech. The strength is normally 1.
    pub fn viseme(&mut self, id: usize, strength: f64) -> Result<()> {
        self.known(id)?;
        if self.tour.is_some() || self.repeats {
            self.calm();
        }
        self.hush();
        self.since = 0.0;
        let v = &self.face.visemes[id];
        let mut held = vec![0.0; self.weights.len()];
        add(&mut held, &v.pose, strength * if v.to.is_empty() { 1.0 } else { 0.5 });
        add(&mut held, &v.to, strength * 0.5);
        self.held = Some(held);
        Ok(())
    }
    /// Lets go of the mouth shape.
    pub fn release_mouth(&mut self) {
        self.held = None;
    }
    /// The number of a mouth shape from a name such as `PP` or a phonetic letter.
    pub fn viseme_of(&self, name: &str) -> Result<usize> {
        let sound = || self.face.ipa.get(&name.chars().collect::<Vec<_>>()).map(|s| s.viseme);
        self.face.names.get(&name.to_lowercase()).copied().or_else(sound).ok_or_else(|| Error::new(format!("Unknown viseme \"{name}\"")))
    }

    /// Moves the lips together with a voice: sounds with their times in seconds, as speech synthesizers give them, in order.
    /// A sound is a mouth shape, 0 to 21 or a name such as `PP`, or phonetic text: one letter, a whole word, or marks and pauses between them.
    /// The clock says how far your sound is, in seconds. The lips follow it, wait for it, and pause and end with it.
    /// The last shape ends with the length, if you know it.
    ///
    /// ```no_run
    /// # let mut player = mascaron::Player::new(mascaron::Face::load("ana.masc").unwrap());
    /// let shapes = [(21, 0.0), (2, 0.09), (19, 0.22)];
    /// let start = std::time::Instant::now(); // or ask your sound
    /// player.speak(&shapes, None, move || start.elapsed().as_secs_f64()).unwrap();
    /// player.speak(&[("həˈloʊ", 0.1), ("wɜːld", 0.6)], None, move || start.elapsed().as_secs_f64()).unwrap();
    /// ```
    pub fn speak(&mut self, timed: &[(impl Sound, f64)], length: impl Into<Option<f64>>, clock: impl FnMut() -> f64 + Send + 'static) -> Result<()> {
        self.say(timed, length.into().unwrap_or(0.0), Some(Box::new(clock)))
    }
    /// Like [`speak`](Player::speak), without a sound to follow: the lips start now and take their own time. With a length, that is at least so many seconds.
    pub fn speak_alone(&mut self, timed: &[(impl Sound, f64)], length: impl Into<Option<f64>>) -> Result<()> {
        self.say(timed, length.into().unwrap_or(0.0), None)
    }

    /// Adds a language to [`mime`](Player::mime), from a `.lang` file. Returns its code.
    pub fn learn(&mut self, path: impl AsRef<Path>) -> Result<String> {
        self.learn_bytes(&crate::open(path.as_ref())?)
    }
    /// Adds a language from the bytes of a `.lang` file, for example from `include_bytes!`. Returns its code.
    pub fn learn_bytes(&mut self, file: &[u8]) -> Result<String> {
        self.reader.learn(file)
    }
    /// The languages that [`mime`](Player::mime) can read now. English is always there.
    pub fn languages(&self) -> impl Iterator<Item = &str> {
        self.reader.languages.iter().map(|l| l.code.as_str())
    }

    /// Moves the lips to a text, without a sound. For a voice use [`speak`](Player::speak) or [`mime_along`](Player::mime_along).
    ///
    /// The language is `en` or one from [`learn`](Player::learn), `ipa` for any language in the phonetic alphabet,
    /// or `auto` to guess among those that are loaded.
    pub fn mime(&mut self, text: &str, lang: &str) -> Result<()> {
        self.mime_at(text, lang, 1.0)
    }
    /// Like [`mime`](Player::mime), faster or slower. 1 is the normal speed.
    pub fn mime_at(&mut self, text: &str, lang: &str, rate: f64) -> Result<()> {
        let line = self.read(text, lang, rate)?;
        self.talk(line);
        Ok(())
    }
    /// Like [`mime`](Player::mime), along with a voice that doesn't tell the times that [`speak`](Player::speak) needs:
    /// the length of the sound in seconds, if you know it, and a clock as for [`speak`](Player::speak).
    pub fn mime_along(&mut self, text: &str, lang: &str, length: impl Into<Option<f64>>, clock: impl FnMut() -> f64 + Send + 'static) -> Result<()> {
        let line = self.read(text, lang, 1.0)?.fit(length.into().unwrap_or(0.0));
        self.talk(line);
        self.sound = Some(Box::new(clock));
        Ok(())
    }
    /// Like [`mime`](Player::mime), in so many seconds.
    pub fn mime_for(&mut self, text: &str, lang: &str, seconds: f64) -> Result<()> {
        let line = self.read(text, lang, 1.0)?.fit(seconds);
        self.talk(line);
        Ok(())
    }
    fn read(&self, text: &str, lang: &str, rate: f64) -> Result<Line> {
        Ok(if lang == "ipa" { self.reader.cues(&self.face, text, rate) } else { self.reader.cues(&self.face, &self.ipa(text, lang)?, rate) })
    }
    /// How [`mime`](Player::mime) reads a text, written in the phonetic alphabet.
    pub fn ipa(&self, text: &str, lang: &str) -> Result<String> {
        self.reader.ipa(text, lang)
    }

    /// Ends the speech, a held mouth shape or a demo.
    pub fn stop(&mut self) {
        self.hush();
        self.held = None;
        self.tour = None;
    }
    /// Whether the face talks now.
    pub fn speaking(&self) -> bool {
        self.line.is_some()
    }
    /// How far the mouth is open now: 0 is closed, a wide "ah" about 0.45, a yawn 1. For a glow or a ring that moves with the face.
    pub fn mouth_open(&self) -> f64 {
        let now = |name| self.face.shape(name).map_or(0.0, |i| self.weights[i]);
        (now("jawOpen") - now("mouthClose")).clamp(0.0, 1.0)
    }
    /// How strong a shape is now, by the names that [`shape`](Player::shape) takes. Without `L` or `R` it is the average of both sides.
    pub fn weight(&self, name: &str) -> Result<f64> {
        let find = |end: &str| self.face.shape(&format!("{name}{end}")).map(|i| self.weights[i]);
        find("").or_else(|| Some((find("L")? + find("R")?) / 2.0)).ok_or_else(|| Error::new(format!("Unknown shape \"{name}\"")))
    }

    /// Turns the head smoothly: left and right, up and down, in radians.
    pub fn turn(&mut self, yaw: f64, pitch: f64) {
        self.back = Some(self.touch(yaw, pitch));
    }
    /// Turns the head at once, for example while it is dragged.
    pub fn turn_now(&mut self, yaw: f64, pitch: f64) {
        [self.yaw, self.pitch] = self.touch(yaw, pitch);
        self.back = None;
    }

    /// The dots arrive: see [`animations`](Player::animations). Without seconds, it takes its own time.
    pub fn enter(&mut self, name: &str, seconds: impl Into<Option<f64>>) -> Result<()> {
        self.start(name, "enter", seconds.into())
    }
    /// The dots leave.
    pub fn exit(&mut self, name: &str, seconds: impl Into<Option<f64>>) -> Result<()> {
        let act = self.prepare(name, "exit", seconds.into())?;
        if !self.leaving() {
            self.launch(act);
        }
        Ok(())
    }
    /// The dots play in place. This takes the names for arriving and leaving too.
    pub fn animate(&mut self, name: &str, seconds: impl Into<Option<f64>>) -> Result<()> {
        let group = self.face.moves.iter().find(|m| m.0 == name).map_or("fun", |m| &m.1.group).to_string();
        let act = self.prepare(name, &group, seconds.into())?;
        if group != "enter" && self.leaving() {
            self.start("dissolve", "enter", Some(0.5))?;
        }
        self.launch(act);
        Ok(())
    }

    /// Moves everything on by some seconds.
    pub fn step(&mut self, dt: f64) {
        if let Some(a) = &mut self.act {
            a.t += dt * a.speed;
            a.clock += dt;
            if a.t >= a.length {
                self.act = None;
                if let Some(next) = self.waiting.take() {
                    self.run(next);
                }
            }
        }
        if self.sway && !self.touched {
            self.clock += dt;
            let k = (dt * 3.0).min(1.0);
            self.yaw += ((self.clock * 0.55).sin() * 0.5 - self.yaw) * k;
            self.pitch += ((self.clock * 0.37).sin() * 0.1 - self.pitch) * k;
        } else if let Some([yaw, pitch]) = self.back {
            let k = 1.0 - (-dt * 5.0).exp();
            self.yaw += (yaw - self.yaw) * k;
            self.pitch += (pitch - self.pitch) * k;
            if (yaw - self.yaw).abs() + (pitch - self.pitch).abs() < 1e-3 {
                self.back = None;
            }
        }
        let face = Arc::clone(&self.face);
        self.behave(&face, dt);
        self.deform(&face, 1.0 - (-dt * 45.0).exp());
    }
}

/// # The picture
impl Player {
    /// The dots as they are now for a picture of this size, to draw them yourself. Those at the back come first.
    pub fn dots(&mut self, width: usize, height: usize) -> &[Dot] {
        self.found.clear();
        self.depth.clear();
        self.sorted.clear();
        if width == 0 || height == 0 {
            return &self.sorted;
        }
        let (width, height) = (width as f64, height as f64);
        self.aspect = width / height;
        if !self.gone || self.act.is_some() {
            let face = Arc::clone(&self.face);
            self.find(&face, width, height);
            self.sort();
        }
        &self.sorted
    }

    /// Draws the face into a picture: 4 bytes per pixel, red, green, blue, opacity, with the colours already multiplied by the opacity.
    ///
    /// # Panics
    /// If `pixels` has less than `width * height * 4` bytes.
    pub fn paint(&mut self, width: usize, height: usize, pixels: &mut [u8]) {
        let pixels = &mut pixels[..width * height * 4];
        let fill = self.background.map_or([0; 4], |[r, g, b]| [byte(r * 255.0), byte(g * 255.0), byte(b * 255.0), 255]);
        pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&fill));
        for d in self.dots(width, height) {
            let half = d.size / 2.0;
            let rgba = [d.color[0] * 255.0, d.color[1] * 255.0, d.color[2] * 255.0, 255.0];
            // Numbers below 0 become 0 here
            let span = |at: f64, end: usize| ((at - half).floor() as usize, ((at + half).ceil() + 1.0).max(0.0) as usize, end);
            let ((x0, x1, _), (y0, y1, _)) = (span(d.x, width), span(d.y, height));
            for v in y0..y1.min(height) {
                let dy = (v as f64 + 0.5 - d.y) / half;
                for u in x0..x1.min(width) {
                    let dx = (u as f64 + 0.5 - d.x) / half;
                    let q = dx * dx + dy * dy;
                    if q >= 1.0 {
                        continue;
                    }
                    let a = if q < 0.6084 { d.opacity } else { d.opacity * (1.0 - ramp(q.sqrt(), 0.78, 1.0)) };
                    let at = (v * width + u) * 4;
                    for (p, c) in pixels[at..at + 4].iter_mut().zip(rgba) {
                        *p = byte(c * a + f64::from(*p) * (1.0 - a));
                    }
                }
            }
        }
    }

    /// Where the dots are now: x, y, z for each. This is before the head turns, see [`turned_by`](Player::turned_by).
    pub fn positions(&self) -> &[f64] {
        &self.pos
    }
    /// How much of each dot shows, from 0 to 1.
    pub fn visible(&self) -> &[f64] {
        &self.visible
    }
    /// The light on each dot. 1 is that of the photo.
    pub fn light(&self) -> &[f64] {
        &self.light
    }
    /// How the head is turned: a rotation matrix, column by column.
    pub fn turned_by(&self) -> [f64; 9] {
        self.turned_by
    }

    fn find(&mut self, face: &Face, width: f64, height: f64) {
        let n = face.count;
        let half = self.mid.unwrap_or_else(|| std::array::from_fn(|j| (self.near[j] + self.far[j]) / 2.0));
        let fit = (self.aspect / 0.98).min(1.0);
        let tall = 1.0 / (0.76 * self.zoom * fit);
        let px = 0.92 * fit * self.zoom * height * self.dot_size;
        let scale = 0.76 * fit * self.zoom;
        let r = self.turned_by;
        let (pos, normals) = (&self.pos, &face.normals);
        let act = self.act.map(|a| (a, &face.moves[a.index].1));
        let viewed = act.is_some_and(|(_, m)| m.view);

        // An animation gives every dot its own place, size and light. What it leaves alone stays as it is.
        let mut from: [Option<&[f64]>; 15] = [None; 15];
        if let Some((a, m)) = act {
            let k = if a.length > 0.0 { (a.t / a.length).min(1.0) } else { 1.0 };
            let v = m.program.run(&[if a.enters { 1.0 - k } else { k }, a.clock, tall * self.aspect, tall]);
            if self.lanes.len() < m.lanes * n {
                self.lanes.resize(m.lanes * n, 0.0);
            }
            for i in 0..n {
                let p = [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]];
                let f = [normals[i * 3], normals[i * 3 + 1], normals[i * 3 + 2]];
                let ([x, y, z], [a, b, c]) = if m.view { (rotate(&r, p), rotate(&r, f)) } else { (p, f) };
                let (j, [u, v]) = (i as f64, self.flat[i]);
                let start = [x, y, z, a, b, c, p[0], p[1], j * 0.61803398875 % 1.0, j * 0.7548776662 % 1.0, j * 0.5698402910 % 1.0, u, v];
                start.iter().enumerate().for_each(|(lane, &x)| self.lanes[lane * n + i] = x);
            }
            m.all(&v, &mut self.lanes, n);
            for (j, f) in from.iter_mut().enumerate() {
                *f = m.program.out[j].or((j < 6).then_some(j)).map(|lane| &self.lanes[lane * n..][..n]);
            }
        }

        for i in 0..n {
            let (alive, deep) = (self.visible[i], pos[i * 3 + 2]);
            if alive < 0.05 {
                continue;
            }
            let get = |j: usize, plain: f64| from[j].map_or(plain, |lane| lane[i]);
            let mut p = [get(0, pos[i * 3]), get(1, pos[i * 3 + 1]), get(2, deep)];
            let mut f = [get(3, normals[i * 3]), get(4, normals[i * 3 + 1]), get(5, normals[i * 3 + 2])];
            let (fade, glow, grow, loose, dyed, even) = (get(6, 1.0), get(7, 0.0), get(8, 1.0), get(9, 0.0), get(10, 0.0), get(11, 0.0));
            if !viewed {
                (p, f) = (rotate(&r, p), rotate(&r, f));
            }
            let ([x, y, z], [a, b, c]) = (p, f);
            let w = 5.2 - z;
            if w < 0.1 {
                continue;
            }
            let close = 5.2 / w;
            let lum = (self.own[i] * self.lift).min(1.0) * (1.0 - even) + 0.72 * even;
            let facing = (c * w - a * x - b * y) / (x * x + y * y + w * w).sqrt() * (1.0 - loose) + loose;
            let opacity = fade.clamp(0.0, 1.0) * ramp(facing, -0.12, 0.12) * ramp(alive, 0.0, 0.6);
            if opacity < 0.12 {
                continue;
            }
            let bright = (0.72 + 0.28 * ramp(facing, 0.0, 0.8)) * self.light[i] * (1.0 + glow);
            let d = if self.mode == Mode::Depth { ramp(deep, -0.75, 0.8) } else { 0.0 };
            let color = std::array::from_fn(|j| {
                let mut q = match self.mode {
                    Mode::Photo => face.colors[i * 3 + j].powf(0.96) * 1.12 + 0.035,
                    Mode::Mono => self.mono[j] * (0.16 + 1.05 * lum),
                    Mode::Depth => (if d < 0.5 { self.far[j] + (half[j] - self.far[j]) * d * 2.0 } else { half[j] + (self.near[j] - half[j]) * (d * 2.0 - 1.0) }) * (0.5 + 0.75 * lum),
                };
                if dyed != 0.0 {
                    q += (get(12 + j, 1.0) * (0.3 + 0.85 * lum) - q) * dyed;
                }
                (q * bright).clamp(0.0, 1.0)
            });
            self.found.push(Dot {
                x: (x * close * scale / self.aspect + 1.0) * width / 2.0,
                y: (1.0 - y * close * scale) * height / 2.0,
                size: (px * close * grow * face.sizes[i] * (0.0056 + 0.0040 * lum) * (0.5 + 0.5 * alive)).max(1.0),
                color,
                opacity,
            });
            self.depth.push(z);
        }
    }

    /// From back to front, in one pass over 4096 steps of depth. That is much faster than sorting.
    fn sort(&mut self) {
        let low = self.depth.iter().copied().fold(f64::INFINITY, f64::min);
        let high = self.depth.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let k = 4095.0 / (high - low).max(1e-9);
        let step = |z: f64| (((z - low) * k) as usize).min(4095);
        let mut next = [0; 4097];
        self.depth.iter().for_each(|&z| next[step(z) + 1] += 1);
        for i in 0..4096 {
            next[i + 1] += next[i];
        }
        self.sorted.resize(self.found.len(), Dot::default());
        for (dot, &z) in self.found.iter().zip(&self.depth) {
            let place = &mut next[step(z)];
            self.sorted[*place] = *dot;
            *place += 1;
        }
    }
}

// ---- Inside ----

fn byte(v: f64) -> u8 {
    (v + 0.5) as u8
}
fn add(to: &mut [f64], pose: &Pose, k: f64) {
    pose.iter().for_each(|&(i, v)| to[i] += v * k);
}
fn rotate(r: &Turn, [x, y, z]: [f64; 3]) -> [f64; 3] {
    [r[0] * x + r[3] * y + r[6] * z, r[1] * x + r[4] * y + r[7] * z, r[2] * x + r[5] * y + r[8] * z]
}
/// Column by column: tilt, then turn, then nod.
fn rotation(yaw: f64, pitch: f64, roll: f64) -> Turn {
    let ((sy, cy), (sp, cp), (sr, cr)) = (yaw.sin_cos(), pitch.sin_cos(), roll.sin_cos());
    [cy * cr, sp * sy * cr + cp * sr, -cp * sy * cr + sp * sr, -cy * sr, -sp * sy * sr + cp * cr, cp * sy * sr + sp * cr, sy, -sp * cy, cp * cy]
}

/// The light on each control point.
fn lit(face: &Face, c: &[f64]) -> Vec<f64> {
    let at = |i: usize| [c[i * 3], c[i * 3 + 1], c[i * 3 + 2]];
    let mut normals = vec![[0.0; 3]; c.len() / 3];
    for t in &face.triangles {
        let (a, b, d) = (at(t[0]), at(t[1]), at(t[2]));
        let (u, v): ([f64; 3], [f64; 3]) = (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| d[i] - a[i]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let front = if n[2] < 0.0 { -1.0 } else { 1.0 };
        for &i in t {
            (0..3).for_each(|j| normals[i][j] += n[j] * front);
        }
    }
    let light = |[x, y, z]: [f64; 3]| {
        let l = (x * x + y * y + z * z).sqrt();
        (x * -0.42 + y * 0.5 + z * 0.76) / if l == 0.0 { 1.0 } else { l }
    };
    normals.into_iter().map(light).collect()
}

/// For some animations: the face pulled out to a flat square.
fn flatten(face: &Face) -> Vec<Two> {
    let dots = || face.positions.chunks_exact(3).map(|p| (p[0], p[1]));
    let low = dots().map(|p| p.1).fold(1e9, f64::min);
    let high = dots().map(|p| p.1).fold(-1e9, f64::max);
    let up = |y: f64| (y - low) / (high - low);
    let mut rows = [[0.0f64; 2]; 48];
    for (x, y) in dots() {
        let row = &mut rows[((up(y) * 48.0) as usize).min(47)];
        *row = [row[0].min(x), row[1].max(x)];
    }
    dots()
        .map(|(x, y)| {
            let f = (up(y) * 48.0 - 0.5).clamp(0.0, 48.0 - 1.001);
            let r = f as usize;
            let edge = |side: usize| rows[r][side] + (rows[r + 1][side] - rows[r][side]) * (f - r as f64);
            let (a, b) = (edge(0), edge(1));
            [((x - a) / (b - a).max(0.05) * 2.0 - 1.0).clamp(-1.0, 1.0), up(y) * 2.0 - 1.0]
        })
        .collect()
}

impl Player {
    fn random(&mut self) -> f64 {
        self.seed = self.seed * 48271 % 2_147_483_647;
        self.seed as f64 / 2_147_483_647.0
    }
    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + self.random() * (b - a)
    }

    fn known(&self, id: usize) -> Result<()> {
        if id < self.face.visemes.len() {
            Ok(())
        } else {
            Err(Error::new(format!("Unknown viseme {id}")))
        }
    }
    fn begin(&mut self, expression: usize) {
        self.expression = expression;
        self.custom = None;
        self.since = 0.0;
    }
    /// Back to a neutral face, without a demo.
    fn calm(&mut self) {
        if self.tour.is_some() || self.repeats {
            self.stop();
        }
        self.begin(self.face.expression("neutral").unwrap_or(0));
    }
    fn speech(&mut self) {
        self.begin(self.face.expression("neutral").unwrap_or(0));
        self.line = self.ipa(&self.face.text, "en").ok().map(|ipa| self.reader.cues(&self.face, &ipa, 1.0));
        self.line_at = 0.0;
        self.repeats = true;
    }
    fn perform(&mut self) {
        let face = Arc::clone(&self.face);
        let (name, seconds) = &face.tour[self.tour.unwrap_or(0)];
        self.tour_left = *seconds;
        self.hush();
        match face.expression(name) {
            Some(index) if name != "talk" => self.begin(index),
            _ => self.speech(),
        }
    }
    fn say(&mut self, timed: &[(impl Sound, f64)], length: f64, clock: Option<Clock>) -> Result<()> {
        let line = Reader::timed(&self.face, timed, length)?;
        self.talk(line);
        self.sound = clock;
        Ok(())
    }
    fn talk(&mut self, line: Line) {
        if self.tour.is_some() || self.repeats {
            self.calm();
        }
        self.hush();
        self.held = None;
        self.line = Some(line);
        (self.line_at, self.heard, self.quiet) = (0.0, 0.0, 0.0);
    }
    fn hush(&mut self) {
        self.line = None;
        self.sound = None;
        self.repeats = false;
    }
    fn touch(&mut self, yaw: f64, pitch: f64) -> Two {
        self.touched = true;
        self.since = 0.0;
        [yaw.clamp(-1.15, 1.15), pitch.clamp(-0.7, 0.7)]
    }

    fn leaving(&self) -> bool {
        self.waiting.or(self.act).map_or(self.gone, |a| a.exits)
    }
    fn prepare(&self, name: &str, way: &str, seconds: Option<f64>) -> Result<Act> {
        let index = self.face.moves.iter().position(|m| m.0 == name).ok_or_else(|| Error::new(format!("Unknown animation \"{name}\"")))?;
        let length = seconds.unwrap_or(self.face.moves[index].1.seconds);
        Ok(Act { index, enters: way == "enter", exits: way == "exit", length, t: 0.0, clock: 0.0, speed: 1.0 })
    }
    fn start(&mut self, name: &str, way: &str, seconds: Option<f64>) -> Result<()> {
        self.launch(self.prepare(name, way, seconds)?);
        Ok(())
    }
    /// Now, or soon: an animation that still runs hurries up first.
    fn launch(&mut self, next: Act) {
        if let Some(a) = &mut self.act {
            a.speed = a.speed.max((a.length - a.t) / 0.3);
            self.waiting = Some(next);
        } else {
            self.run(next);
        }
    }
    fn run(&mut self, act: Act) {
        self.act = Some(act);
        self.gone = act.exits;
    }

    /// The mouth at a time of the line, and how stressed it is. Neighbouring shapes blend, firm ones win.
    fn mouth_at(&self, face: &Face, line: &Line, t: f64) -> (Vec<f64>, u8) {
        let mut out = vec![0.0; self.weights.len()];
        let (mut total, mut stress) = (0.0, 0);
        for c in line.list.iter().take_while(|c| c.from <= t + 0.16).filter(|c| c.to >= t - 0.16) {
            let v = &face.visemes[c.id];
            let d = if t < c.from { c.from - t } else { (t - c.to).max(0.0) };
            let w = v.hold * (-(d / 0.05) * (d / 0.05)).exp();
            let g = if v.to.is_empty() { 0.0 } else { (((t - c.from) / (c.to - c.from).max(1e-9) - 0.3) / 0.5).clamp(0.0, 1.0) };
            add(&mut out, &v.pose, (1.0 - g) * c.strength * w);
            add(&mut out, &v.to, g * c.strength * w);
            total += w;
            if d == 0.0 && c.stress > 0 {
                stress = c.stress;
            }
        }
        if total < 0.02 {
            out.fill(0.0);
            out[face.rig.lips_shut] = 0.4;
            return (out, 0);
        }
        out.iter_mut().for_each(|v| *v /= total.max(0.6));
        (out, stress)
    }

    fn drift(&self, i: usize) -> f64 {
        let (t, p) = (self.life_t, &self.phase);
        0.55 * (t * 0.43 + p[i]).sin() + 0.3 * (t * 0.97 + p[i + 4]).sin() + 0.15 * (t * 2.2 + p[i + 8]).sin()
    }

    /// Nobody holds still: the head drifts, breathing moves it a little, and now and then something small happens.
    /// Gives how far the head moved, and whether the eyes blink with it.
    fn living(&mut self, face: &Face, dt: f64, strength: f64, busy: bool, target: &mut [f64]) -> ([f64; 3], bool) {
        self.life_t += dt;
        self.life_shift -= dt;
        self.life_next -= dt;
        let mut blinked = false;
        if self.life_shift <= 0.0 {
            let to = [self.between(-0.085, 0.085), self.between(-0.045, 0.05), self.between(-0.06, 0.06)];
            blinked = (to[0] - self.seat[0]).abs() > 0.07 && self.random() < 0.6;
            self.seat = to;
            self.life_shift = self.between(2.2, 6.5);
        }
        for i in 0..3 {
            self.speed[i] += ((self.seat[i] - self.at[i]) * 14.0 - self.speed[i] * 6.4) * dt;
            self.at[i] += self.speed[i] * dt;
        }
        let breath = (self.life_t * 1.55 + 0.35 * (self.life_t * 0.31).sin()).sin();
        if self.life_next <= 0.0 {
            let able = || face.habits.iter().enumerate().filter(|(_, h)| !(busy && h.rest));
            let mut r = self.random() * able().map(|(_, h)| h.often).sum::<f64>();
            let hit = able().find(|(_, h)| {
                r -= h.often;
                r <= 0.0
            });
            if let Some((habit, h)) = hit.or_else(|| able().next()) {
                let (hold, rise, fall, size) = (self.between(h.from, h.to), self.between(0.14, 0.32), self.between(0.3, 0.7), self.between(0.65, 1.2));
                let right = h.sided && self.random() >= 0.5;
                let nod = self.between(-0.012, 0.018);
                self.running.push(Small { habit, right, hold, rise, fall, size, nod, at: 0.0 });
            }
            self.life_next = self.between(0.7, 3.4);
            if self.random() < 0.2 {
                self.life_next += 2.0;
            }
        }
        for k in 0..2 {
            target[face.rig.sneer[k]] += 0.05 * breath.max(0.0) * strength;
            target[face.rig.inner[k]] += (0.05 + 0.05 * self.drift(3)) * strength;
            target[face.rig.outer[k]] += (0.05 + 0.05 * self.drift(2)) * strength;
        }
        let mut nod = 0.0;
        self.running.retain_mut(|h| {
            h.at += dt;
            let end = h.rise + h.hold;
            let k = ramp(h.at, 0.0, h.rise) * (1.0 - ramp(h.at, end, end + h.fall)) * h.size;
            let habit = &face.habits[h.habit];
            add(target, if h.right { &habit.right } else { &habit.left }, k * strength);
            nod += h.nod * k;
            h.at < end + h.fall
        });
        let moved = [
            (self.at[0] + 0.02 * self.drift(0)) * strength,
            (self.at[1] + 0.012 * self.drift(1) + 0.007 * breath + nod) * strength,
            (self.at[2] + 0.014 * self.drift(2)) * strength,
        ];
        (moved, blinked)
    }

    /// How far the line is: by its own time, or as far as its sound.
    fn hear(&mut self, dt: f64) {
        let Some(line) = &self.line else { return };
        self.hearing = true;
        if let Some(sound) = &mut self.sound {
            let now = sound().max(0.0);
            if now != self.heard {
                if now == 0.0 {
                    return self.hush(); // back at the start: the sound has ended
                }
                (self.heard, self.line_at, self.quiet) = (now, now, 0.0);
            } else if now > 0.0 {
                self.quiet += dt;
                if self.quiet < 0.25 {
                    self.line_at += dt; // many players only tell their place now and then
                }
            }
            self.hearing = now > 0.0 && self.quiet < 0.25; // waiting, paused or over: the mouth rests
            if now > 0.0 && !self.hearing && line.list.last().map_or(true, |c| now > c.from - 0.3) {
                return self.hush();
            }
        } else {
            self.line_at += dt;
        }
        if self.line_at >= line.length {
            if self.repeats {
                self.line_at = 0.0;
            } else {
                self.hush();
            }
        }
    }

    fn behave(&mut self, face: &Face, dt: f64) {
        let rig = &face.rig;
        self.since += dt;
        if let Some(tour) = self.tour {
            self.tour_left -= dt;
            if self.tour_left <= 0.0 {
                self.tour = Some((tour + 1) % face.tour.len());
                self.perform();
            }
        }
        let (name, e) = &face.expressions[self.expression];
        let (neutral, eyeroll, bored) = (name == "neutral", name == "eyeroll", name == "bored");
        let moving = e.moving && self.custom.is_none();
        let mut turned = [0.0; 3];
        let mut ahead = None;
        let mut target = match &self.custom {
            Some(custom) => custom.clone(),
            None => {
                let v = e.program.run(&[self.since]);
                let get = |i: usize| e.program.out[i].map(|at| v[at]);
                let mut target = vec![0.0; self.weights.len()];
                e.shapes.iter().enumerate().for_each(|(i, &s)| target[s] = get(i).unwrap_or(0.0));
                let n = e.shapes.len();
                turned = std::array::from_fn(|i| get(n + i).unwrap_or(0.0));
                ahead = get(n + 3).map(|x| [x, get(n + 4).unwrap_or(0.0)]);
                target
            }
        };

        // Speech
        self.hear(dt);
        let talks = self.line.is_some() && self.hearing;
        let busy = talks || self.held.is_some() || self.custom.is_some() || !neutral;
        let mut stress = 0;
        let said = match (&self.line, &self.held) {
            (Some(line), _) if talks => {
                let (said, s) = self.mouth_at(face, line, self.line_at + 0.02);
                stress = s;
                Some(said)
            }
            (_, held) => held.clone(),
        };
        let quick = if said.is_some() {
            55.0
        } else if moving {
            20.0
        } else {
            9.0
        };
        if let Some(said) = said {
            target.iter_mut().zip(said).for_each(|(t, s)| *t = *t * 0.6 + s);
        }
        if talks {
            let (s, beat) = (self.line_at, if stress == 2 { 1.0 } else { 0.0 });
            for k in 0..2 {
                target[rig.outer[k]] += 0.05 + 0.25 * beat;
                target[rig.inner[k]] += 0.05 + 0.18 * beat;
            }
            turned[0] += 0.05 * (s * 1.1).sin() + 0.02 * (s * 2.7).sin();
            turned[1] += 0.035 * (s * 2.1).sin() + if stress > 0 { 0.012 } else { 0.0 };
            turned[2] += 0.03 * (s * 0.8).sin();
        }

        // Small movements
        let mut moved = [0.0; 3];
        if self.idle > 0.0 {
            let calm = neutral || self.custom.is_some();
            let strength = self.idle.min(2.0)
                * if talks {
                    0.7
                } else if moving {
                    0.4
                } else if calm {
                    1.0
                } else {
                    0.75
                };
            let mut extra = vec![0.0; target.len()];
            let blinked;
            (moved, blinked) = self.living(face, dt, strength, busy, &mut extra);
            let tone = if talks { 1.0 } else { 1.0 + 0.07 * strength * self.drift(1) };
            target.iter_mut().zip(extra).for_each(|(t, x)| *t = *t * tone + x);
            (0..3).for_each(|i| turned[i] += moved[i]);
            if blinked && self.blinks {
                self.blink();
                self.next_blink = self.next_blink.max(1.2);
            }
        }

        // Lids
        if self.blinks {
            self.next_blink -= dt;
            if self.next_blink <= 0.0 {
                self.blink();
                self.next_blink = if self.random() < 0.15 { 0.35 } else { 2.0 + self.random() * 3.5 };
            }
        }
        let (mut shut, mut squeeze, mut left) = ([0.0f64; 2], 0.0f64, false);
        self.lids.retain_mut(|l| {
            l.at += dt;
            let end = 0.075 + l.hold;
            let v = if l.at < 0.075 {
                l.at / 0.075
            } else if l.at < end {
                1.0
            } else {
                1.0 - (l.at - end) / 0.15
            };
            if v <= 0.0 && l.at > end {
                return false;
            }
            let k = v * v * (3.0 - 2.0 * v);
            if l.side != Side::Right {
                shut[0] = shut[0].max(k);
            }
            if l.side != Side::Left {
                shut[1] = shut[1].max(k);
            }
            if l.side != Side::Both {
                squeeze = squeeze.max(k);
            }
            left |= l.side == Side::Left;
            true
        });

        // Eyes
        if self.glances {
            self.next_glance -= dt;
            if self.next_glance <= 0.0 {
                let away = self.random() < if talks { 0.45 } else { 0.25 };
                let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
                let (x, y) = (self.random(), self.random());
                self.glance = if away { [side * (0.25 + x * 0.3), (y - 0.4) * 0.4] } else { [(x - 0.5) * 0.1, (y - 0.5) * 0.08] };
                self.next_glance = if away { 0.4 + self.random() * 0.8 } else { 0.7 + self.random() * 2.4 };
            }
        }
        if talks {
            ahead = None;
        }
        let wander = if self.glances { self.glance } else { [0.0; 2] };
        let rolling = eyeroll && ahead.is_some_and(|[x, y]| x.hypot(y) > 0.02);
        let aim = self.spot.filter(|_| !rolling);
        for (s, m) in self.swayed.iter_mut().zip(moved) {
            *s += (m - *s) * (1.0 - (-dt * 5.0).exp());
        }
        let mut gaze: Two;
        let mut meet = 0.0;
        if let Some(spot) = aim {
            let body;
            (gaze, meet, body) = self.eyes_to(spot);
            (0..2).for_each(|i| gaze[i] += wander[i] * 0.06);
            turned[0] += (body[0] * 0.3).clamp(-0.4, 0.4);
            turned[1] -= (body[1] * 0.3).clamp(-0.3, 0.3);
        } else {
            gaze = self.look_at.or(ahead.map(|a| std::array::from_fn(|i| a[i] + wander[i] * 0.15))).unwrap_or(wander);
            if self.look_at.is_none() {
                gaze[0] -= self.swayed[0] / LOOK[0];
                gaze[1] += self.swayed[1] / LOOK[1];
            }
        }
        self.eyes[2] += (meet - self.eyes[2]) * (1.0 - (-dt * 12.0).exp());
        let jump = 1.0 - (-dt * if eyeroll || bored { 16.0 } else { 32.0 }).exp();
        (0..2).for_each(|i| self.eyes[i] += (gaze[i] - self.eyes[i]) * jump);
        if squeeze > 0.0 {
            target[rig.smile[usize::from(!left)]] += 0.4 * squeeze;
        }
        target[rig.lids_up] = self.eyes[1].max(0.0) * 0.9;
        target[rig.lids_down] = (-self.eyes[1]).max(0.0) * if aim.is_some() { 0.42 } else { 0.9 };

        // Every shape on its way to where it should be
        let (ease, soft) = (1.0 - (-dt * quick).exp(), 1.0 - (-dt * 9.0).exp());
        let w = &mut self.weights;
        for (i, to) in target.into_iter().enumerate() {
            let lid = rig.blink.iter().position(|&b| b == i);
            let speed = if i == rig.lids_up || i == rig.lids_down {
                jump
            } else if face.mouth[i] || (lid.is_some() && moving) {
                ease
            } else {
                soft
            };
            self.base[i] += (to - self.base[i]) * speed;
            w[i] = lid.map_or(self.base[i], |side| self.base[i].max(shut[side]));
        }
        w[rig.mouth_close] = w[rig.jaw_open] * w[rig.lips_shut].max(w[rig.lower_lip_up]).clamp(0.0, 1.0); // lips that have to meet do so whatever the jaw is doing
        w[rig.wide[0]] *= 1.0 - shut[0];
        w[rig.wide[1]] *= 1.0 - shut[1];
        w[rig.lids_up] *= 1.0 - shut[0].max(shut[1]);
        w[rig.lids_down] *= 1.0 - w[rig.blink[0]].max(w[rig.blink[1]]).max(0.0);
        let k = 1.0 - (-dt * if moving && self.since > 0.5 { 14.0 } else { 5.0 }).exp();
        (0..3).for_each(|i| self.head[i] += (turned[i] - self.head[i]) * k);
    }

    /// What the eyes do to see a point of the picture: where they look, how much they meet, and where the point is for the body.
    fn eyes_to(&self, p: Two) -> (Two, f64, Two) {
        let fit = (self.aspect / 0.98).min(1.0);
        let s = (5.2 - 1.5) / (5.2 * self.zoom * 0.76 * fit);
        let goal = [p[0] * self.aspect * s, p[1] * s, 1.5];
        let way = |r: Turn| {
            let m = rotate(&r, self.middle);
            let d: [f64; 3] = std::array::from_fn(|i| goal[i] - m[i]);
            let v: [f64; 3] = std::array::from_fn(|i| r[i * 3] * d[0] + r[i * 3 + 1] * d[1] + r[i * 3 + 2] * d[2]);
            let z = v[2].max(0.05);
            [v[0].atan2(z), v[1].atan2(v[0].hypot(z))]
        };
        let soft = |v: f64, m: f64| {
            let k = (v / m).abs();
            (if k < 0.7 { k } else { 0.7 + 0.4 * ((k - 0.7) / 0.4).tanh() }).copysign(v)
        };
        let now = way(rotation(self.yaw + self.head[0], self.pitch + self.head[1], self.head[2]));
        let far = (0..3).map(|i| (goal[i] - self.middle[i]).powi(2)).sum::<f64>().sqrt();
        ([soft(now[0], LOOK[0]), soft(now[1], LOOK[1])], 0.3 * self.apart.atan2(far) / LOOK[0], way(rotation(self.yaw, self.pitch, 0.0)))
    }

    /// The mesh moves, the dots follow.
    fn deform(&mut self, face: &Face, k: f64) {
        let rest = &face.points;
        let c = &mut self.points;
        c.copy_from_slice(rest);
        for (pull, &w) in face.pull.iter().zip(&self.weights).filter(|(_, w)| w.abs() >= 0.002) {
            for (p, by) in pull {
                (0..3).for_each(|j| c[p * 3 + j] += by[j] * w / 1000.0);
            }
        }
        let c = &self.points;
        let now = lit(face, c);
        for (i, &(t, v, q)) in face.bind.iter().enumerate() {
            let [a, b, d] = face.triangles[t];
            let mix = |of: &dyn Fn(usize) -> f64| (1.0 - v - q) * of(a) + v * of(b) + q * of(d);
            for j in 0..3 {
                self.pos[i * 3 + j] = face.positions[i * 3 + j] + mix(&|p| c[p * 3 + j] - rest[p * 3 + j]);
            }
            self.light[i] = (1.0 + 1.1 * mix(&|p| now[p] - self.light_at_rest[p])).clamp(0.5, 1.35);
        }
        self.turn_eye(face, 0, self.eyes[0] + self.eyes[2]);
        self.turn_eye(face, 1, self.eyes[0] - self.eyes[2]);
        for (side, &(from, count)) in face.lids.iter().enumerate() {
            let shut = self.weights[face.rig.blink[1 - side]] + 0.7 * self.weights[face.rig.lids_down];
            self.visible[from..from + count].fill(((shut - 0.15) / 0.5).clamp(0.0, 1.0));
        }

        // Dots behind an opening (eyeballs, teeth, tongue) show only inside it, as seen from the current angle.
        let r = rotation(self.yaw + self.head[0], self.pitch + self.head[1], self.head[2]);
        self.turned_by = r;
        let turned = ((self.eyes[0].hypot(self.eyes[1]) - 0.1) / 0.15).clamp(0.0, 1.0);
        let seen = |a: &[f64], i: usize| {
            let [x, y, z] = rotate(&r, [a[i * 3], a[i * 3 + 1], a[i * 3 + 2]]);
            let s = 5.2 / (5.2 - z);
            [x * s, y * s]
        };
        // The tongue that hangs out shows only while tongueShow pulls it: inside the mouth or in front of the lower lip, where it hides the skin.
        let lips = &face.openings[2].1;
        let low = lips.iter().skip(1).fold(lips[0], |low, &p| if self.points[p * 3 + 1] < self.points[low * 3 + 1] { p } else { low });
        let front = self.points[low * 3 + 2];
        let tongue = face.tongue.as_ref().map(|(t, shape)| (t, self.weights[*shape])).filter(|(_, out)| *out > 0.01);
        for (which, ((from, count), edge)) in face.openings.iter().enumerate() {
            let ring: Vec<Two> = edge.iter().map(|&p| seen(&self.points, p)).collect();
            for i in *from..from + count {
                let hanging = face.tongue.as_ref().is_some_and(|(t, _)| face.bind[i].0 >= t.start);
                let to = if !inside(&ring, seen(&self.pos, i)) && !(hanging && self.pos[i * 3 + 2] > front) {
                    0.0
                } else {
                    match face.eyes.get(which) {
                        Some(e) if i - from < e.shadow => 1.0 - turned,
                        Some(e) if i >= from + count - e.under => turned,
                        _ if hanging => tongue.as_ref().map_or(0.0, |(_, out)| out.min(1.0)),
                        _ => 1.0,
                    }
                };
                self.visible[i] += (to - self.visible[i]) * k;
            }
        }
        let skin = face.skin.0..face.skin.0 + face.skin.1;
        if let Some((t, _)) = &tongue {
            // hides the skin behind the tongue, and a little beyond its edge, which gives it an outline
            let depth = |a: &[f64], i: usize| r[2] * a[i * 3] + r[5] * a[i * 3 + 1] + r[8] * a[i * 3 + 2];
            let corner = |p: usize| (seen(&self.points, p), depth(&self.points, p), self.points[p * 3 + 2]);
            let parts: Vec<_> = face.triangles[(*t).clone()]
                .iter()
                .map(|t| {
                    let [a, b, d] = t.map(corner);
                    let (b, d) = (([b.0[0] - a.0[0], b.0[1] - a.0[1]], b.1 - a.1, b.2 - a.2), ([d.0[0] - a.0[0], d.0[1] - a.0[1]], d.1 - a.1, d.2 - a.2));
                    (a, b, d, b.0[0] * d.0[1] - d.0[0] * b.0[1])
                })
                .filter(|t| t.3.abs() > 1e-9)
                .collect();
            for i in skin {
                let (at, z) = (seen(&self.pos, i), depth(&self.pos, i));
                let hidden = parts.iter().any(|(a, b, d, size)| {
                    let (x, y) = (at[0] - a.0[0], at[1] - a.0[1]);
                    let (v, u) = ((x * d.0[1] - d.0[0] * y) / size, (b.0[0] * y - x * b.0[1]) / size);
                    v >= -0.25 && u >= -0.25 && v + u <= 1.25 && z < a.1 + v * b.1 + u * d.1 && a.2 + v * b.2 + u * d.2 > front
                });
                self.visible[i] += (if hidden { 0.0 } else { 1.0 } - self.visible[i]) * k;
            }
        } else if self.covered {
            self.visible[skin].fill(1.0);
        }
        self.covered = tongue.is_some();
    }

    /// Every eyeball dot sits on a ball that turns behind the lids.
    fn turn_eye(&mut self, face: &Face, side: usize, across: f64) {
        let e = &face.eyes[side];
        let (from, count): Group = e.group;
        let (bx, by, r) = (e.x / 1000.0, e.y / 1000.0, e.radius / 1000.0);
        let ((sa, ca), (sb, cb)) = ((across * LOOK[0]).sin_cos(), (self.eyes[1] * LOOK[1]).sin_cos());
        for (to, p) in self.pos.chunks_exact_mut(3).zip(face.positions.chunks_exact(3)).skip(from).take(count) {
            let (x, y) = ((p[0] - bx) / r, (p[1] - by) / r);
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            let (y1, z1) = (y * cb + z * sb, z * cb - y * sb);
            to[0] = p[0] + r * (x * ca + z1 * sa - x);
            to[1] = p[1] + r * (y1 - y);
            to[2] = p[2] + r * (z1 * ca - x * sa - z);
        }
    }
}

fn inside(ring: &[Two], p: Two) -> bool {
    let mut inside = false;
    let mut b = ring[ring.len() - 1];
    for &a in ring {
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        b = a;
    }
    inside
}

impl std::fmt::Debug for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Player").field("face", &self.face).field("mode", &self.mode).field("speaking", &self.speaking()).finish_non_exhaustive()
    }
}
