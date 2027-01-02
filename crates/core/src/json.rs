//! A small parser, just enough for the JSON of glTF. It is here so as not to ship the `gltf` crate (about 90 KB of gzip).

use crate::array::STEP;

const MAX_DEPTH: u32 = 64;

#[derive(Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

const NULL: Json = Json::Null;

impl Json {
    pub fn parse(text: &[u8]) -> Option<Json> {
        let mut p = Parser { s: text, i: 0 };
        let v = p.value(0)?;
        p.space();
        (p.i == p.s.len()).then_some(v)
    }
    /// A missing key gives `Null`, so that lookups can be chained.
    pub fn get(&self, key: &str) -> &Json {
        match self {
            Json::Obj(o) => o.iter().find(|(k, _)| k == key).map_or(&NULL, |(_, v)| v),
            _ => &NULL,
        }
    }
    pub fn at(&self, i: usize) -> &Json {
        self.items().get(i).unwrap_or(&NULL)
    }
    pub fn items(&self) -> &[Json] {
        match self {
            Json::Arr(a) => a,
            _ => &[],
        }
    }
    pub fn entries(&self) -> &[(String, Json)] {
        match self {
            Json::Obj(o) => o,
            _ => &[],
        }
    }
    pub fn num(&self) -> Option<f32> {
        match self {
            Json::Num(n) => Some(*n as f32),
            _ => None,
        }
    }
    pub fn index(&self) -> Option<usize> {
        match self {
            Json::Num(n) if *n >= 0.0 && n.fract() == 0.0 && *n < 4e9 => Some(*n as usize),
            _ => None,
        }
    }
    pub fn str(&self) -> &str {
        match self {
            Json::Str(s) => s,
            _ => "",
        }
    }
    pub fn is_true(&self) -> bool {
        *self == Json::Bool(true)
    }
    pub fn is_null(&self) -> bool {
        *self == Json::Null
    }
    /// An array of numbers, or `default` when it is too short.
    pub fn floats<const N: usize>(&self, default: [f32; N]) -> [f32; N] {
        let a = self.items();
        if a.len() < N {
            return default;
        }
        std::array::from_fn(|i| a[i].num().unwrap_or(default[i]))
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        while matches!(self.peek(), b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let hit = self.peek() == c;
        self.i += hit as usize;
        hit
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.s[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }
    fn value(&mut self, depth: u32) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.space();
        match self.peek() {
            b'{' => {
                self.i += 1;
                let mut o = vec![];
                if self.eat(b'}') {
                    return Some(Json::Obj(o));
                }
                loop {
                    self.space();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    o.push((k, self.value(depth + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Obj(o));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                if self.eat(b']') {
                    return Some(Json::Arr(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        return Some(Json::Arr(a));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            _ => self.number(),
        }
    }
    /// Not the standard `f64::from_str`: its tables are large. This is precise enough for glTF, whose values end up as f32.
    fn number(&mut self) -> Option<Json> {
        let start = self.i;
        let neg = self.peek() == b'-';
        self.i += neg as usize;
        let digits = self.i;
        let (mut v, mut exp) = (0f64, 0i32);
        while self.peek().is_ascii_digit() {
            v = v * 10.0 + (self.peek() - b'0') as f64;
            self.i += 1;
        }
        if self.i == digits {
            self.i = start;
            return None;
        }
        if self.peek() == b'.' {
            self.i += 1;
            while self.peek().is_ascii_digit() {
                v = v * 10.0 + (self.peek() - b'0') as f64;
                exp -= 1;
                self.i += 1;
            }
        }
        if matches!(self.peek(), b'e' | b'E') {
            self.i += 1;
            let minus = self.peek() == b'-';
            self.i += matches!(self.peek(), b'+' | b'-') as usize;
            let mut e = 0i32;
            while self.peek().is_ascii_digit() {
                e = e
                    .saturating_mul(10)
                    .saturating_add((self.peek() - b'0') as i32);
                self.i += 1;
            }
            exp = exp.saturating_add(if minus { -e } else { e });
        }
        let exp = exp.clamp(-400, 400);
        let scale = 10f64.powi(exp.abs());
        v = if exp < 0 { v / scale } else { v * scale };
        Some(Json::Num(if neg { -v } else { v }))
    }
    fn hex4(&mut self) -> Option<u32> {
        let h = self.s.get(self.i..self.i + 4)?;
        self.i += 4;
        h.iter()
            .try_fold(0, |v, c| Some(v * 16 + (*c as char).to_digit(16)?))
    }
    fn string(&mut self) -> Option<String> {
        if self.peek() != b'"' {
            return None;
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let n = plain(self.s.get(self.i..)?, &mut out)?;
            self.i += n;
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xd800..0xdc00).contains(&u) && self.s[self.i..].starts_with(b"\\u")
                            {
                                self.i += 2;
                                let low = self.hex4()?;
                                u = 0x10000
                                    + ((u - 0xd800) << 10)
                                    + (low.wrapping_sub(0xdc00) & 0x3ff);
                            }
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        c => c as char,
                    };
                    out.push(ch);
                }
                _ if n > 0 => self.i -= 1,
                _ => return None,
            }
        }
    }
}

/// 1 in each byte
const ONES: u64 = u64::MAX / 255;

/// Adds what comes before the next `"` or `\\`, up to some thousand bytes, and gives how many. A file
/// can have all of its data in one string, and a longer loop would stay slow (see `STEP`).
#[inline(never)]
fn plain(s: &[u8], out: &mut String) -> Option<usize> {
    let mut end = s.len().min(STEP);
    // Not within a letter of several bytes
    while end < s.len() && end > 0 && s[end] & 0xc0 == 0x80 {
        end -= 1;
    }
    let special = |b: u8| b == b'"' || b == b'\\';
    let eights = s[..end].as_chunks::<8>().0.iter();
    // The top bit of a byte is set when it is `b`, or when one below it is.
    let is = |eight: u64, b: u8| {
        let same = eight ^ (ONES * u64::from(b));
        same.wrapping_sub(ONES) & !same & (ONES << 7)
    };
    let none = |eight: &&[u8; 8]| {
        let eight = u64::from_le_bytes(**eight);
        is(eight, b'"') | is(eight, b'\\') == 0
    };
    let start = eights.take_while(none).count() * 8;
    let end = (s[start..end].iter().position(|b| special(*b))).map_or(end, |i| start + i);
    out.push_str(std::str::from_utf8(&s[..end]).ok()?);
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values() {
        let text = r#" {"a":[1,-2.5e-1,true,null],"b":{"c":"x\"\u00e9\ud83d\ude00"}} "#;
        let j = Json::parse(text.as_bytes()).unwrap();
        assert_eq!(j.get("a").at(1).num(), Some(-0.25));
        assert_eq!(j.get("b").get("c").str(), "x\"é😀");
        assert!(j.get("none").get("x").is_null());
    }

    #[test]
    fn numbers_match_std_as_f32() {
        for s in [
            "0.1",
            "3.4028234e38",
            "-1.17549435e-38",
            "0.70710678118",
            "123456.789",
            "1e-7",
        ] {
            assert_eq!(
                Json::parse(s.as_bytes()).unwrap().num().unwrap(),
                s.parse::<f32>().unwrap(),
                "{s}"
            );
        }
    }

    #[test]
    fn rejects_broken() {
        for s in ["", "{", "[1,", "{\"a\"}", "[1]x", "\"abc", "-", "tru"] {
            assert!(Json::parse(s.as_bytes()).is_none(), "{s}");
        }
        assert!(Json::parse("[".repeat(100_000).as_bytes()).is_none());
        for s in [&b"\"\xff\""[..], b"\"\xe6\x9c\"", b"\"\x80"] {
            assert!(Json::parse(s).is_none(), "{s:?}");
        }
    }

    #[test]
    fn reads_long_strings() {
        // Three bytes for every letter, so that some are where a piece would end
        for text in ["a木".repeat(5000), "木".repeat(5000), "x\\".repeat(5000)] {
            let json = format!("\"{}\"", text.replace('\\', "\\\\"));
            assert_eq!(Json::parse(json.as_bytes()), Some(Json::Str(text)));
        }
    }
}
