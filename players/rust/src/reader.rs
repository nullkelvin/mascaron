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

    pub fn cues(&self, face: &Face, ipa: &str, rate: f64) -> Line {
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
                _ => s.push(c),
            }
        }
        let mut line = Line::default();
        let (mut t, mut stress, mut fresh) = (0.0, false, true);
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
        line
    }
}
