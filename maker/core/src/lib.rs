#![doc = include_str!("../readme.md")]
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)] // numbers that index several lists at once read better this way

mod chance;
mod cheeks;
mod decode;
mod expression;
mod eyes;
mod finder;
mod front;
mod img;
mod library;
mod marks;
mod masc;
mod math;
mod net;
mod outline;
mod photo;
mod rig;
mod sheet;
mod skin;
mod surface;
mod tree;

use std::sync::OnceLock;

/// Dots on a face when nothing else is asked for.
const USUAL: u32 = 14_000;

/// What the face should be like. `Options::default()` is right for most photos.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Name of the face.
    pub name: String,
    /// Which face, if the photo has several; 1 is the biggest.
    pub face: u32,
    /// `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5`. As in the photo if there is none.
    pub eyes: Option<String>,
    /// Size of the nose in small steps from -6 to 6: -2 is a bit smaller, 2 a bit bigger.
    pub nose: i32,
    /// Roughly how many visible dots, from 4,000 to 60,000. Some more hide behind lids and lips.
    pub dots: u32,
    /// Don't paint skin over hair that falls on the face.
    pub keep_hair: bool,
    /// Keep the photo's expression as the resting face.
    pub keep_expression: bool,
    /// Go on even if the photo doesn't look suitable.
    pub force: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { name: "face".into(), face: 1, eyes: None, nose: 0, dots: USUAL, keep_hair: false, keep_expression: false, force: false }
    }
}

/// A finished face.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// The bytes of a .masc file: save them, or hand them to a player.
    pub masc: Vec<u8>,
    /// How many dots there are.
    pub dots: u32,
    /// Height of the face in the photo, in pixels. 300 or more looks best.
    pub height: u32,
    /// What was done to the photo, such as "took out the smile".
    pub changes: Vec<String>,
    /// What could be better, for whoever chose the photo.
    pub notes: Vec<String>,
}

/// Why a photo can't be turned into a face, in words for whoever chose the photo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    text: String,
    unsuitable: bool,
}

impl Trouble {
    pub(crate) fn new(text: &str) -> Self {
        Trouble { text: text.to_owned(), unsuitable: false }
    }
    /// Whether [`Options::force`] would make a face anyway.
    pub fn can_force(&self) -> bool {
        self.unsuitable
    }
}
impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
impl std::error::Error for Trouble {}

/// Turn a photo into a face. `photo`: the bytes of a JPEG, PNG or WebP file. The same photo always gives the same face.
pub fn make(photo: &[u8], options: &Options) -> Result<Face, Trouble> {
    check(options)?;
    work(decode::photo(photo)?, options)
}

/// Turn a photo that is already unpacked into a face: 4 bytes for each pixel (red, green, blue, alpha), row by row,
/// upright and in sRGB.
pub fn make_from_pixels(rgba: &[u8], width: u32, height: u32, options: &Options) -> Result<Face, Trouble> {
    check(options)?;
    work(decode::pixels(width as usize, height as usize, rgba)?, options)
}

fn check(o: &Options) -> Result<(), Trouble> {
    if !(4000..=60_000).contains(&o.dots) {
        return Err(Trouble::new("The number of dots must be between 4000 and 60000."));
    }
    if !(-6..=6).contains(&o.nose) {
        return Err(Trouble::new("The nose must be between -6 and 6."));
    }
    if o.eyes.as_deref().is_some_and(|e| rig::eye_colour(e).is_none()) {
        return Err(Trouble::new("Unknown eye colour. Use blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5."));
    }
    Ok(())
}

fn finder() -> &'static finder::Finder {
    static FINDER: OnceLock<finder::Finder> = OnceLock::new();
    FINDER.get_or_init(|| finder::Finder::new(&unpack(include_bytes!("../data/models.z"))))
}

/// The maker's own data lies packed in it.
fn unpack(z: &[u8]) -> Vec<u8> {
    miniz_oxide::inflate::decompress_to_vec(z).unwrap()
}

fn work(img: img::Bytes, o: &Options) -> Result<Face, Trouble> {
    use marks::*;
    let mut notes = Vec::new();
    let mut stop = |text: String| {
        if !o.force {
            return Err(Trouble { text, unsuitable: true });
        }
        notes.push(text);
        Ok(())
    };
    let finder = finder();
    let found = photo::find_faces(finder, &img);
    if found.is_empty() {
        return Err(Trouble::new("No face found. Use a photo that shows one face from the front."));
    }
    let Some(&this) = found.get((o.face as usize).wrapping_sub(1)) else {
        return Err(Trouble::new(&format!("The photo has {} face{}, so there is no face {}.", found.len(), if found.len() == 1 { "" } else { "s" }, o.face)));
    };
    let raw = photo::find_landmarks(finder, &img, this)?;
    let photo::Canvas { colours, inside, points, photo_px } = photo::standardise(&img, &raw)?;
    drop(img);
    let height = photo::FACE_H * photo_px;
    if height < 70.0 {
        stop(format!("The face is only {height:.0} pixels tall; it needs at least 70, and 300 or more looks best."))?;
    }
    let open = |up: [usize; 7], low: [usize; 7], ends: [usize; 2]| {
        let gap = up.iter().zip(low).map(|(&u, l)| points[l][1] - points[u][1]).sum::<f64>() / 7.0;
        gap / (points[ends[0]][0] - points[ends[1]][0]).abs()
    };
    if open(EYE_R_UP, EYE_R_LOW, [33, 133]).min(open(EYE_L_UP, EYE_L_LOW, [263, 362])) < 0.11 {
        stop("An eye looks closed. The photo needs both eyes open.".into())?;
    }

    let points = outline::follow_jaw(&colours, &inside, &points);
    let face = img::wear(&skin::shape(&points, &library::library().oval, 1.0), &skin::brush(1.5), false);
    let covered = inside.and(&face).count() as f64 / face.count().max(1) as f64;
    if covered < 0.8 {
        stop(format!("The photo cuts off {:.0}% of the face.", 100.0 - covered * 100.0))?;
    }
    let (colours, hair) = skin::clean(colours, &inside, &points, &face, o.keep_hair);
    let (hollow, colours) = cheeks::find_cheeks(colours, &points, &face); // before the next step makes both cheeks alike
    let front::Front { colours, points, hollow, angles, .. } = front::face_front(colours, points, hollow, &face);
    let yaw = angles[0].abs(); // looking up or down can't be measured reliably from one photo
    if yaw > 30.0 {
        stop("The face is turned too far to the side. Use a photo from the front.".into())?;
    }
    let made = rig::build(&surface::Surface::new(colours, points, o.nose, &hollow), o);

    if found.len() > 1 && o.face == 1 {
        notes.push(format!("{} faces found; this is the biggest. The option \"face\" picks another.", found.len()));
    }
    if (70.0..160.0).contains(&height) {
        notes.push(format!("The face is only {height:.0} pixels tall, so eyes and lips will be soft. 300 or more looks best."));
    }
    if hair > 0.3 && !o.keep_hair {
        notes.push(format!("Hair or shadow covers about {:.0}% of the face; that part is painted in and may look plain.", hair * 100.0));
    }
    if yaw > 14.0 && yaw <= 30.0 {
        notes.push("The face is turned to the side, so the cheek the camera didn't see is a copy of the other one. A photo from the front looks best.".into());
    }
    let mut changes = Vec::new();
    if yaw > 3.0 {
        changes.push(format!("turned it {yaw:.0} degrees to face forward"));
    }
    let much = |n: &str| made.expression.get(n).copied().unwrap_or(0.0);
    if much("mouthSmile_L").max(much("mouthSmile_R")) > 0.2 {
        changes.push("took out the smile".into());
    } else if made.expression.values().any(|&v| v > 0.15) {
        changes.push("closed the mouth".into());
    }
    if hair > 0.01 && !o.keep_hair {
        changes.push(format!("painted skin over hair ({:.0}% of the face)", hair * 100.0));
    }
    if covered < 0.995 {
        changes.push(format!("filled in the {:.0}% that the photo cuts off", 100.0 - covered * 100.0));
    }
    let dots = made.blocks.iter().map(|b| b.places.len() as u32).sum();
    Ok(Face { masc: masc::write(&o.name, &made), dots, height: math::round(height) as u32, changes, notes })
}
