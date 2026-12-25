//! How a language is read aloud: the content of a .lang file, see spec/lang-format.md.

use std::collections::{HashMap, HashSet};

use crate::json::Json;

type Text = Vec<char>;

pub(crate) struct Language {
    pub code: String,
    pub name: String,
    common: HashSet<Text>,
    rules: HashMap<char, Vec<Rule>>,
    swap: HashMap<Text, Text>,
    /// What a digit in a rule stands for.
    kinds: HashMap<char, char>,
    words: HashMap<Text, Text>,
    longest: usize,
    solid: bool,
    accent: i32,
    numbers: Numbers,
}

struct Rule {
    left: Text,
    right: Text,
    sounds: Text,
}

struct Numbers {
    small: Vec<String>,
    hundreds: Vec<String>,
    units: Vec<(u64, Vec<String>)>,
    years: Vec<String>,
    joiner: String,
    point: String,
    percent: String,
    and: String,
    gap: &'static str,
}

const VOWELS: &str = "aɑæʌɐɔɒɛeɜɪioøœʊuyʏʉɯɤɝɚɨ";

fn chars(s: &str) -> Text {
    s.chars().collect()
}

impl Language {
    pub fn new(d: &Json) -> Self {
        let solid = d["solid"].yes();
        let n = &d["numbers"];
        let text = |key: &str| n[key].text().to_string();
        let words: HashMap<_, _> = d["words"].text().split(' ').filter_map(|w| w.split_once(':')).map(|(w, sounds)| (chars(w), chars(sounds))).collect();
        let rule = |r: &str| {
            let (around, sounds) = r.split_once('=')?;
            let (left, right) = around.split_once('_')?;
            Some(Rule { left: chars(left), right: chars(right), sounds: chars(sounds) })
        };
        Self {
            code: d["code"].text().to_string(),
            name: d["name"].text().to_string(),
            common: d["common"].text().split(' ').map(chars).collect(),
            rules: d["rules"].map().iter().filter_map(|(k, v)| Some((k.chars().next()?, v.text().split('|').filter_map(rule).collect()))).collect(),
            swap: d["swap"].map().iter().map(|(k, v)| (chars(k), chars(v.text()))).collect(),
            kinds: d["kinds"].map().iter().flat_map(|(k, v)| v.text().chars().filter_map(|c| Some((c, k.chars().next()?)))).collect(),
            longest: words.keys().map(Vec::len).max().unwrap_or(0),
            words,
            solid,
            accent: d["accent"].whole(),
            numbers: Numbers {
                small: n["small"].texts(),
                hundreds: n["hundreds"].texts(),
                units: n["units"].list().iter().map(|u| (u[0].whole(), u.list().iter().skip(1).map(|x| x.text().to_string()).collect())).collect(),
                years: n["years"].texts(),
                joiner: text("joiner"),
                point: text("point"),
                percent: text("percent"),
                and: text("and"),
                gap: if solid || d["glued"].yes() { "" } else { " " },
            },
        }
    }

    pub fn knows(&self, c: char) -> bool {
        self.rules.contains_key(&c)
    }

    /// Capitals, marks and signs become the letters that the rules know.
    pub fn tidy(&self, text: &[char]) -> Text {
        let mut out = Text::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            let hit = (1..=rest.len().min(3)).rev().find_map(|n| Some((n, self.swap.get(&rest[..n])?)));
            match hit {
                Some((n, to)) => {
                    out.extend(to);
                    rest = &rest[n..];
                }
                None => {
                    out.push(rest[0]);
                    rest = &rest[1..];
                }
            }
        }
        out
    }

    /// Text with its numbers and signs written out.
    pub fn plain(&self, text: &[char]) -> Text {
        let n = &self.numbers;
        let (digit, mark) = (char::is_ascii_digit, |c: &char| matches!(c, '.' | ','));
        let tidy = self.tidy(text);
        // 1,234,567 loses the signs between its thousands
        let s: Text = (0..tidy.len()).filter(|&i| !(i > 0 && mark(&tidy[i]) && digit(&tidy[i - 1]) && thousands(&tidy[i + 1..]))).map(|i| tidy[i]).collect();
        // Percent signs, with the number before them, and &
        let mut shares = Text::new();
        let mut i = 0;
        while i < s.len() {
            let row = s[i..].iter().take_while(|c| digit(c) || mark(c)).count();
            let end = i + row;
            let sign = end + usize::from(s.get(end) == Some(&' '));
            if row > 0 && digit(&s[end - 1]) && s.get(sign) == Some(&'%') {
                let number: String = s[i..end].iter().collect();
                shares.extend(format!(" {} ", n.percent.replace('*', &number)).chars());
                i = sign + 1;
            } else if row > 0 {
                shares.extend(&s[i..end]);
                i = end;
            } else {
                match s[i] {
                    '%' => shares.extend(format!(" {} ", n.percent.replace('*', "")).chars()),
                    '&' => shares.extend(format!(" {} ", n.and).chars()),
                    c => shares.push(c),
                }
                i += 1;
            }
        }
        // 3.14 is read as three point one four, then every number becomes words
        let s = shares;
        let mut out = String::new();
        let mut i = 0;
        while i < s.len() {
            let row = s[i..].iter().take_while(|c| digit(c)).count();
            if row == 0 {
                out.push(s[i]);
                i += 1;
                continue;
            }
            out += &format!(" {} ", n.number(&s[i..i + row]));
            i += row;
            let part = s.get(i + 1..).map_or(0, |r| r.iter().take_while(|c| digit(c)).count());
            if part > 0 && mark(&s[i]) {
                out += &format!(" {}", n.point);
                for c in &s[i + 1..=i + part] {
                    out += &format!("  {} ", n.number(&[*c]));
                }
                i += part + 1;
                // A second sign after the digits is a sign like any other: 1.2.3
                if s.get(i).is_some_and(mark) {
                    out.push(s[i]);
                    i += 1;
                }
            }
        }
        chars(&out)
    }

    /// The sounds of letters by the rules alone.
    fn read(&self, word: &[char], out: &mut Text) {
        let s = [&['#'; 3], word, &['#'; 3]].concat();
        for i in 3..word.len() + 3 {
            let fits = |r: &&Rule| self.fits(&r.right, &s[i + 1..]) && i.checked_sub(r.left.len()).is_some_and(|from| self.fits(&r.left, &s[from..]));
            if let Some(r) = self.rules.get(&s[i]).and_then(|all| all.iter().find(fits)) {
                out.extend(&r.sounds);
            }
        }
    }
    /// Whether a rule's surroundings match. A digit in them stands for a kind of letter.
    fn fits(&self, pattern: &[char], s: &[char]) -> bool {
        pattern.len() <= s.len() && pattern.iter().zip(s).all(|(p, c)| p == c || self.kinds.get(c) == Some(p))
    }

    /// The sounds of a word, or of a whole phrase in a language without spaces.
    pub fn word(&self, w: &[char]) -> Text {
        let mut out = Text::new();
        if let Some(ready) = self.words.get(w) {
            out.extend(ready);
        } else if self.solid {
            // Known words first, the longest that starts at each place. The rules read what is left in between.
            let (mut start, mut i) = (0, 0);
            while i < w.len() {
                let hit = (2..=self.longest.min(w.len() - i)).rev().find_map(|n| Some((n, self.words.get(&w[i..i + n])?)));
                if let Some((n, sounds)) = hit {
                    self.read(&w[start..i], &mut out);
                    out.extend(sounds);
                    i += n;
                    start = i;
                } else {
                    i += 1;
                }
            }
            self.read(&w[start..], &mut out);
        } else {
            self.read(w, &mut out);
        }
        if !out.contains(&'ˈ') {
            let vowel = |i: usize| VOWELS.contains(out[i]);
            let starts: Vec<usize> = (0..out.len()).filter(|&i| vowel(i) && (i == 0 || !vowel(i - 1))).collect();
            let which = if self.accent > 0 { 0 } else { starts.len().saturating_sub(self.accent.unsigned_abs() as usize) };
            if let Some(&at) = starts.get(which) {
                out.insert(at, 'ˈ');
            }
        }
        out
    }

    /// How well a text fits this language.
    pub fn score(&self, text: &[char]) -> usize {
        let t = self.tidy(text);
        t.split(|&c| !self.knows(c))
            .map(|word| word.iter().map(|c| if c.is_ascii() { 1 } else { 4 }).sum::<usize>() + if self.common.contains(word) { 4 * word.len() } else { 0 })
            .sum()
    }
}

/// Groups of two digits, then three digits and no more.
fn thousands(mut s: &[char]) -> bool {
    loop {
        let row = s.iter().take_while(|c| c.is_ascii_digit()).count();
        if row != 2 || s.get(2) != Some(&',') {
            return row == 3;
        }
        s = &s[3..];
    }
}

impl Numbers {
    fn number(&self, digits: &[char]) -> String {
        let small = |n: u64| self.small.get(n as usize).map_or("", String::as_str);
        if digits.len() > 12 || (digits.len() > 1 && digits[0] == '0') {
            return digits.iter().map(|c| small(u64::from(c.to_digit(10).unwrap_or(0)))).collect::<Vec<_>>().join(" ");
        }
        let n = digits.iter().fold(0, |n, c| n * 10 + u64::from(c.to_digit(10).unwrap_or(0)));
        if let ([oh, hundred], 1100..=2099, 100..) = (&self.years[..], n, n % 1000) {
            let rest = match n % 100 {
                0 => hundred.clone(),
                e @ 1..=9 => format!("{oh} {}", small(e)),
                e => small(e).to_string(),
            };
            return format!("{} {rest}", small(n / 100));
        }
        self.say(n)
    }
    fn say(&self, n: u64) -> String {
        let small = |n: u64| self.small.get(n as usize).map_or("", String::as_str);
        if n < 100 {
            return small(n).to_string();
        }
        if n < 1000 {
            let h = self.hundreds.get(n as usize / 100 - 1).map_or("", String::as_str);
            let (alone, before) = h.split_once('/').unwrap_or((h, h));
            return if n % 100 == 0 { alone.to_string() } else { format!("{before}{}{}", self.joiner, small(n % 100)) };
        }
        let Some((value, forms)) = self.units.iter().find(|u| u.0 > 1 && n >= u.0) else { return String::new() };
        let (count, rest) = (n / value, n % value);
        let many = count % 100 > 19 || count % 100 == 0;
        let form = match count {
            1 => 0,
            2 => 1,
            _ if many && forms.len() > 3 => 3,
            _ => 2,
        };
        let mut out = forms.get(form).cloned().unwrap_or_default();
        if count > 2 {
            out = out.replace('*', &self.say(count));
        }
        if rest > 0 {
            out += self.gap;
            out += &self.say(rest);
        }
        out
    }
}
