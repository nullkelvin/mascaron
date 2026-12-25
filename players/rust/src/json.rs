//! The JSON inside .masc and .lang files.

pub(crate) enum Json {
    None,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

static NONE: Json = Json::None;

impl std::ops::Index<&str> for Json {
    type Output = Json;
    fn index(&self, key: &str) -> &Json {
        self.map().iter().find(|(k, _)| k == key).map_or(&NONE, |(_, v)| v)
    }
}
impl std::ops::Index<usize> for Json {
    type Output = Json;
    fn index(&self, i: usize) -> &Json {
        self.list().get(i).unwrap_or(&NONE)
    }
}

impl Json {
    pub fn map(&self) -> &[(String, Json)] {
        if let Json::Map(m) = self {
            m
        } else {
            &[]
        }
    }
    pub fn list(&self) -> &[Json] {
        if let Json::List(l) = self {
            l
        } else {
            &[]
        }
    }
    pub fn text(&self) -> &str {
        if let Json::Text(s) = self {
            s
        } else {
            ""
        }
    }
    pub fn number(&self) -> f64 {
        if let Json::Number(n) = self {
            *n
        } else {
            0.0
        }
    }
    pub fn yes(&self) -> bool {
        matches!(self, Json::Bool(true)) || self.number() != 0.0
    }
    pub fn whole<T: TryFrom<i64> + Default>(&self) -> T {
        T::try_from(self.number().round() as i64).unwrap_or_default()
    }
    pub fn numbers(&self) -> Vec<f64> {
        self.list().iter().map(Json::number).collect()
    }
    pub fn wholes<T: TryFrom<i64> + Default>(&self) -> Vec<T> {
        self.list().iter().map(Json::whole).collect()
    }
    pub fn texts(&self) -> Vec<String> {
        self.list().iter().map(|x| x.text().to_string()).collect()
    }

    /// None if the text is not JSON.
    pub fn parse(bytes: &[u8]) -> Option<Json> {
        let mut p = Parser { s: std::str::from_utf8(bytes).ok()?, i: 0 };
        let value = p.value(0)?;
        p.space();
        (p.i == p.s.len()).then_some(value)
    }
}

struct Parser<'a> {
    s: &'a str,
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.i).copied()
    }
    fn space(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    /// Steps over a sign if it comes next.
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let hit = self.peek() == Some(c);
        self.i += usize::from(hit);
        hit
    }
    fn word(&mut self, word: &str, value: Json) -> Option<Json> {
        self.s[self.i..].starts_with(word).then(|| {
            self.i += word.len();
            value
        })
    }
    fn value(&mut self, deep: usize) -> Option<Json> {
        self.space();
        match self.peek()? {
            _ if deep > 64 => None,
            b'{' => {
                self.i += 1;
                let mut map = Vec::new();
                while !self.eat(b'}') {
                    if !map.is_empty() && !self.eat(b',') {
                        return None;
                    }
                    self.space();
                    let key = self.text()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    map.push((key, self.value(deep + 1)?));
                }
                Some(Json::Map(map))
            }
            b'[' => {
                self.i += 1;
                let mut list = Vec::new();
                while !self.eat(b']') {
                    if !list.is_empty() && !self.eat(b',') {
                        return None;
                    }
                    list.push(self.value(deep + 1)?);
                }
                Some(Json::List(list))
            }
            b'"' => self.text().map(Json::Text),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::None),
            _ => {
                let from = self.i;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(&c)) {
                    self.i += 1;
                }
                self.s[from..self.i].parse().ok().map(Json::Number)
            }
        }
    }
    fn text(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let rest = &self.s[self.i..];
            let n = rest.find(['"', '\\'])?;
            out.push_str(&rest[..n]);
            self.i += n + 1;
            if rest.as_bytes()[n] == b'"' {
                return Some(out);
            }
            let c = self.peek()?;
            self.i += 1;
            out.push(match c {
                b'n' => '\n',
                b't' => '\t',
                b'r' => '\r',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'u' => {
                    let mut unit = self.hex()?;
                    if (0xd800..0xdc00).contains(&unit) {
                        self.word("\\u", Json::None)?;
                        unit = 0x10000 + ((unit - 0xd800) << 10) + self.hex()?.checked_sub(0xdc00)?;
                    }
                    char::from_u32(unit)?
                }
                b'"' | b'\\' | b'/' => c as char,
                _ => return None,
            });
        }
    }
    fn hex(&mut self) -> Option<u32> {
        let n = u32::from_str_radix(self.s.get(self.i..self.i + 4)?, 16).ok()?;
        self.i += 4;
        Some(n)
    }
}
