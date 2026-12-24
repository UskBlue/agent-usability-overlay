//! JSON as .NET's JavaScriptSerializer reads and writes it, as the other PCs may still run the C# version. It takes some things that are not
//! strictly JSON, such as NaN and single quotes, and escapes a few more signs.
use serde_json::{Map, Number, Value};

const DEEPEST: usize = 100;

/// None when it makes no sense, or is longer than `most` UTF-16 units. An empty text is null.
pub fn parse(text: &str, most: usize) -> Option<Value> {
    if text.len() > most && text.encode_utf16().count() > most { return None; }
    let mut p = Parser { s: text, at: 0 };
    let v = p.value(0)?;
    p.space();
    (p.at == text.len()).then_some(v)
}

struct Parser<'a> { s: &'a str, at: usize }
impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> { self.s[self.at..].chars().next() }
    fn next(&mut self) -> Option<char> { let c = self.peek()?; self.at += c.len_utf8(); Some(c) }
    fn space(&mut self) { while self.peek().is_some_and(char::is_whitespace) { self.next(); } }
    /// The next sign that is not a space, without taking it.
    fn ahead(&mut self) -> Option<char> { self.space(); self.peek() }

    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth >= DEEPEST { return None; }
        match self.ahead() {
            None => Some(Value::Null),
            Some('{') => self.map(depth + 1),
            Some('[') => self.list(depth + 1),
            Some('"' | '\'') => self.text().map(Value::String),
            _ => plain(self.word()),
        }
    }
    fn list(&mut self, depth: usize) -> Option<Value> {
        self.next();
        let mut all = Vec::new();
        if self.ahead()? == ']' { self.next(); return Some(Value::Array(all)); }
        loop {
            all.push(self.value(depth)?);
            self.space();
            match self.next()? { ']' => return Some(Value::Array(all)), ',' if self.ahead()? != ']' => {} _ => return None }
        }
    }
    fn map(&mut self, depth: usize) -> Option<Value> {
        self.next();
        let mut all = Map::new();
        if self.ahead()? == '}' { self.next(); return Some(Value::Object(all)); }
        loop {
            let name = match self.ahead()? { '"' | '\'' => self.text()?, ':' => return None, _ => self.word().to_string() };
            self.space();
            if self.next()? != ':' { return None; }
            let v = self.value(depth)?;
            all.insert(name, v);
            self.space();
            match self.next()? { '}' => return Some(Value::Object(all)), ',' if self.ahead()? != '}' => {} _ => return None }
        }
    }
    fn word(&mut self) -> &'a str {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '+')) { self.next(); }
        &self.s[from..self.at]
    }
    fn text(&mut self) -> Option<String> {
        let end = self.next()?;
        let mut all = String::new();
        loop {
            let c = self.next()?;
            if c == end { return Some(all); }
            if c != '\\' { all.push(c); continue; }
            all.push(match self.next()? {
                c @ ('"' | '\'' | '\\' | '/') => c,
                'b' => '\u{8}', 'f' => '\u{c}', 'n' => '\n', 'r' => '\r', 't' => '\t',
                'u' => {
                    let first = self.hex()?;
                    match char::from_u32(first) {
                        Some(c) => c,
                        None => {
                            // Two halves make one sign. A half by itself is none.
                            let back = self.at;
                            let pair = (self.next() == Some('\\') && self.next() == Some('u')).then(|| self.hex()).flatten()
                                .and_then(|low| char::decode_utf16([first as u16, low as u16]).next()?.ok()).filter(|c| *c as u32 > 0xFFFF);
                            if pair.is_none() { self.at = back; }
                            pair.unwrap_or('\u{FFFD}')
                        }
                    }
                }
                _ => return None,
            });
        }
    }
    fn hex(&mut self) -> Option<u32> { let mut n = 0; for _ in 0..4 { n = n * 16 + self.next()?.to_digit(16)?; } Some(n) }
}

/// A value without quotes. Numbers that are none, or without end, become ones that can be counted with.
fn plain(word: &str) -> Option<Value> {
    match word {
        "null" | "NaN" => return Some(Value::Null),
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        "Infinity" => return Some(f64::MAX.into()),
        "-Infinity" => return Some(f64::MIN.into()),
        _ => {}
    }
    if !word.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.')) || !word.contains(|c: char| c.is_ascii_digit()) { return None; }
    if let Ok(n) = word.parse::<i64>() { return Some(n.into()); }
    word.parse::<f64>().ok().and_then(Number::from_f64).map(Value::Number)
}

/// As the C# version writes it, sign for sign, apart from how numbers with decimals look.
pub fn write(v: &Value) -> String { let mut to = String::new(); put(v, &mut to); to }
fn put(v: &Value, to: &mut String) {
    match v {
        Value::String(s) => put_text(s, to),
        Value::Array(all) => {
            to.push('[');
            for (i, v) in all.iter().enumerate() { if i > 0 { to.push(','); } put(v, to); }
            to.push(']');
        }
        Value::Object(all) => {
            to.push('{');
            for (i, (k, v)) in all.iter().enumerate() { if i > 0 { to.push(','); } put_text(k, to); to.push(':'); put(v, to); }
            to.push('}');
        }
        // 5 and not 5.0, which is how .NET writes it.
        Value::Number(n) => match n.as_f64() { Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 => to.push_str(&(f as i64).to_string()), _ => to.push_str(&n.to_string()) },
        _ => to.push_str(&v.to_string()),
    }
}
fn put_text(s: &str, to: &mut String) {
    to.push('"');
    for c in s.chars() {
        match c {
            '"' => to.push_str("\\\""), '\\' => to.push_str("\\\\"), '\n' => to.push_str("\\n"), '\r' => to.push_str("\\r"), '\t' => to.push_str("\\t"), '\u{8}' => to.push_str("\\b"), '\u{c}' => to.push_str("\\f"),
            '\0'..='\u{1f}' | '\'' | '<' | '>' | '&' | '\u{85}' | '\u{2028}' | '\u{2029}' => to.push_str(&format!("\\u{:04x}", c as u32)),
            _ => to.push(c),
        }
    }
    to.push('"');
}
