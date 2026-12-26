//! Loads a `.masc` file and draws a living face made of dots.
//!
//! ```no_run
//! use mascaron::{Face, Mode, Player};
//!
//! # fn main() -> Result<(), mascaron::Error> {
//! let mut player = Player::new(Face::load("ana.masc")?);
//! player.mode = Mode::Photo;
//! player.express("smile")?;
//! player.mime("Hello!", "en")?;
//!
//! // for every frame
//! let mut pixels = vec![0; 600 * 600 * 4];
//! player.step(1.0 / 60.0);
//! player.paint(600, 600, &mut pixels);
//! # Ok(())
//! # }
//! ```
//!
//! For ready-made views see `mascaron-egui`, `mascaron-iced` and `mascaron-slint`.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(test)]
mod check;
mod face;
mod json;
mod language;
mod player;
mod reader;

pub use face::Face;
pub use player::{Color, Dot, Mode, Player, Side};
pub use reader::Sound;

/// What went wrong, in words: a file that can't be read, a name that doesn't exist, a language that isn't loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}

/// `Ok`, or an [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn ramp(t: f64, a: f64, b: f64) -> f64 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

pub(crate) fn open(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error::new(format!("Can't open {}: {e}", path.display())))
}
