//! Text to sounds, and sounds to mouth shapes.

use std::sync::Arc;

use crate::face::{unpack, Face};
use crate::json::Json;
use crate::language::Language;
use crate::{Error, Result};

/// One mouth shape of a line.
pub(crate) struct Cue {
    pub id: usize,
    pub strength: f64,
    /// 1 on a stressed vowel, 2 on the first one of a phrase.
    pub stress: u8,
    pub from: f64,
    pub to: f64,
}
#[derive(Default)]
pub(crate) struct Line {
    pub list: Vec<Cue>,
    pub length: f64,
    /// A stress that waits for its vowel, and whether a phrase has had one already. The next piece has to know.
    pub mood: (bool, bool),
}

impl Line {
    fn one(id: usize, mood: (bool, bool)) -> Line {
        Line { list: vec![Cue { id, strength: 1.0, stress: 0, from: 0.0, to: 1.0 }], length: 1.0, mood }
    }
    /// Without the pause at the end.
    fn trim(&mut self) {
        while self.list.last().is_some_and(|c| c.id == 0) {
            self.list.pop();
        }
    }
    /// Makes the line last as long as its voice.
    pub fn fit(mut self, seconds: f64) -> Line {
        if seconds > 0.0 {
            self.trim();
            let k = self.list.last().map_or(1.0, |c| seconds / c.to);
            for c in &mut self.list {
                (c.from, c.to) = (c.from * k, c.to * k);
            }
            self.length = seconds + 0.18;
        }
        self
    }
}

/// One sound for [`Player::speak`](crate::Player::speak): the number of a mouth shape (`usize`), or its name or phonetic text (`&str` or `String`).
pub trait Sound {
    /// The number, or the text.
    fn sound(&self) -> std::result::Result<usize, &str>;
}
impl Sound for usize {
    fn sound(&self) -> std::result::Result<usize, &str> {
        Ok(*self)
    }
}
impl Sound for &str {
    fn sound(&self) -> std::result::Result<usize, &str> {
        Err(self)
    }
}
impl Sound for String {
    fn sound(&self) -> std::result::Result<usize, &str> {
        Err(self)
    }
}

pub(crate) struct Reader {
    pub languages: Vec<Arc<Language>>,
}

impl Reader {
    /// Adds a language from the bytes of a .lang file.
    pub fn learn(&mut self, bytes: &[u8]) -> Result<String> {
        let content = Json::parse(&unpack(bytes, "MASL", ".lang")?).ok_or_else(|| Error::new("This .lang file is damaged"))?;
        let language = Arc::new(Language::new(&content));
        let code = language.code.clone();
        match self.languages.iter_mut().find(|l| l.code == code) {
            Some(old) => *old = language,
            None => self.languages.push(language),
        }
        Ok(code)
    }

    /// Text to sounds, written in the phonetic alphabet.
    pub fn ipa(&self, text: &str, lang: &str) -> Result<String> {
        let text: Vec<char> = text.chars().collect();
        let find = |code: &str| self.languages.iter().find(|l| l.code == code);
        let english = find("en");
        let own = if lang == "auto" { self.guess(&text) } else { find(lang) };
        let Some(own) = own else {
            return Err(Error::new(format!(
                "The language \"{lang}\" isn't loaded. Load {lang}.lang with learn(), or pass phonetic text with the language \"ipa\""
            )));
        };
        let latin = |c: char| english.is_some_and(|en| matches!(en.tidy(&[c])[..], [x] if en.knows(x)));
        let t = own.plain(&text);
        let mut out = String::new();
        let (mut strange, mut said) = (false, false);
        let mut i = 0;
        while i < t.len() {
            let c = t[i];
            let row = |fits: &dyn Fn(char) -> bool| t[i..].iter().take_while(|&&c| fits(c)).count();
            let mut n = row(&|c| own.knows(c));
            let mut word = Vec::new();
            if n > 0 {
                word = own.word(&t[i..i + n]);
            } else if ".!?…".contains(c) {
                out.push('.');
            } else if ",;:–—".contains(c) {
                out.push(',');
            } else if latin(c) {
                // a word in Latin letters, in a language that has others
                n = row(&|c| !own.knows(c) && latin(c));
                word = english.map_or_else(Vec::new, |en| en.word(&en.tidy(&t[i..i + n])));
            } else if matches!(c, '\u{370}'..='\u{1fff}' | '\u{3040}'..='\u{d7ff}') {
                strange = true;
            }
            if !word.is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.extend(word);
                said = true;
            }
            i += n.max(1);
        }
        if strange && !said {
            return Err(Error::new(format!(
                "{} can't be read in this alphabet. Choose another language, or pass phonetic text with the language \"ipa\"",
                own.name
            )));
        }
        Ok(out)
    }

    /// The loaded language that fits a text best. The first one wins a draw.
    fn guess(&self, text: &[char]) -> Option<&Arc<Language>> {
        self.languages.iter().rev().max_by_key(|l| l.score(text))
    }

    /// Sounds to mouth shapes in time.
    pub fn cues(&self, face: &Face, ipa: &str, rate: f64) -> Line {
        Self::go_on(face, ipa, rate, (false, false))
    }

    /// The same, going on from the piece before.
    fn go_on(face: &Face, ipa: &str, rate: f64, mood: (bool, bool)) -> Line {
        let mut s: Vec<char> = Vec::new();
        for c in ipa.chars() {
            match c {
                'ã' => s.push('a'),
                'õ' => s.push('o'),
                'ẽ' => s.push('e'),
                'ĩ' => s.push('i'),
                'ũ' => s.push('u'),
                '\u{327}' if s.last() == Some(&'c') => *s.last_mut().unwrap_or(&mut ' ') = 'ç',
                '\u{361}' | '\u{35c}' => {}
                // Kokoro has letters of its own for some sounds
                'A' => s.extend(['e', 'ɪ']),
                'I' => s.extend(['a', 'ɪ']),
                'O' => s.extend(['o', 'ʊ']),
                'W' => s.extend(['a', 'ʊ']),
                'Y' => s.extend(['ɔ', 'ɪ']),
                'Q' => s.extend(['ə', 'ʊ']),
                'ᵊ' => s.push('ə'),
                'ᵻ' => s.push('ɪ'),
                _ => s.push(c),
            }
        }
        let mut line = Line::default();
        let (mut t, mut stress, mut fresh) = (0.0, mood.0, !mood.1);
        let mut i = 0;
        while i < s.len() {
            let n = (2..=3).rev().find(|n| s.get(i..i + n).is_some_and(|key| face.ipa.contains_key(key))).unwrap_or(1);
            let key = &s[i..i + n];
            i += n;
            let mut cue = Cue { id: 0, strength: 1.0, stress: 0, from: t, to: 0.0 };
            let seconds = if let Some(sound) = face.ipa.get(key) {
                let strong = stress && (1..=11).contains(&sound.viseme) && !matches!(key, ['j' | 'w' | 'ɥ']);
                cue.id = sound.viseme;
                cue.strength = sound.strength * if strong { 1.12 } else { 1.0 };
                if strong {
                    cue.stress = if fresh { 2 } else { 1 };
                    (stress, fresh) = (false, false);
                }
                sound.seconds * if s.get(i) == Some(&'ː') { 1.45 } else { 1.0 } * if strong { 1.2 } else { 1.0 }
            } else {
                match key[0] {
                    'ˈ' | '\'' => {
                        stress = true;
                        continue;
                    }
                    '.' if s.get(i..=i).is_some_and(|next| face.ipa.contains_key(next)) => continue, // it only parts syllables
                    '.' | '!' | '?' | '…' | '‖' => {
                        fresh = true;
                        0.5
                    }
                    ',' | ';' | ':' | '|' | '–' | '—' => {
                        fresh = true;
                        cue.strength = 0.8;
                        0.26
                    }
                    _ => continue,
                }
            };
            t += seconds / rate;
            cue.to = t;
            line.list.push(cue);
        }
        line.length = t + 0.18;
        line.mood = (stress, !fresh);
        line
    }

    /// One sound with a time. The line is empty for marks alone, such as a stress.
    fn piece(face: &Face, sound: &impl Sound, mood: (bool, bool)) -> Result<Line> {
        let text = match sound.sound() {
            Ok(id) if id < face.visemes.len() => return Ok(Line::one(id, mood)),
            Ok(id) => return Err(Error::new(format!("Unknown viseme {id}"))),
            Err(text) => text,
        };
        if let Some(&id) = face.names.get(&text.to_lowercase()) {
            return Ok(Line::one(id, mood));
        }
        let mut line = Self::go_on(face, text, 1.0, mood);
        let pause = !line.list.is_empty() || text.trim().is_empty();
        line.trim();
        Ok(if line.list.is_empty() && pause { Line::one(0, line.mood) } else { line })
    }

    /// Sounds with their times to mouth shapes in time.
    pub fn timed(face: &Face, sounds: &[(impl Sound, f64)], length: f64) -> Result<Line> {
        let (mut parts, mut mood) = (Vec::new(), (false, false));
        for (sound, at) in sounds {
            let line = Self::piece(face, sound, mood)?;
            mood = line.mood;
            if let Some(own) = line.list.last().map(|c| c.to) {
                parts.push((line.list, own, *at));
            }
        }
        let next: Vec<f64> = parts.iter().skip(1).map(|p| p.2).collect();
        let mut out = Line::default();
        for (i, (list, own, at)) in parts.into_iter().enumerate() {
            let many = list.len() > 1;
            let mut end = next.get(i).copied().unwrap_or_else(|| length.max(at + if many { own } else { 0.14 }));
            if many || list[0].id != 0 {
                end = end.min(at + if many { 1.5 * own } else { 0.45 }); // a shape never lingers: after a long gap the mouth relaxes
            }
            out.list.extend(list.into_iter().map(|c| Cue { from: at + c.from / own * (end - at), to: at + c.to / own * (end - at), ..c }));
        }
        out.length = length.max(out.list.last().map_or(0.0, |c| c.to) + 0.18);
        Ok(out)
    }
}
