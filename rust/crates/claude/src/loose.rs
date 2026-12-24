//! JSON read as leniently as the C# version did: the last of two equal keys wins, and signs that are not valid text do not stop a line.
use serde::de::{self, IgnoredAny, MapAccess, Visitor};
use serde_json::{value::RawValue, Deserializer, Value};
use std::{borrow::Cow, fmt};

/// A key as bytes, so that an odd one is no error.
struct Key<'a>(Cow<'a, [u8]>);
impl<'de> de::Deserialize<'de> for Key<'de> {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Key<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("a key") }
            fn visit_borrowed_bytes<E>(self, b: &'de [u8]) -> Result<Key<'de>, E> { Ok(Key(Cow::Borrowed(b))) }
            fn visit_bytes<E>(self, b: &[u8]) -> Result<Key<'de>, E> { Ok(Key(Cow::Owned(b.to_vec()))) }
            fn visit_borrowed_str<E>(self, s: &'de str) -> Result<Key<'de>, E> { Ok(Key(Cow::Borrowed(s.as_bytes()))) }
            fn visit_str<E>(self, s: &str) -> Result<Key<'de>, E> { Ok(Key(Cow::Owned(s.as_bytes().to_vec()))) }
        }
        d.deserialize_bytes(V)
    }
}

/// Goes through the keys of one object, with each value as it is written. Anything but an object has no keys. False when it is not JSON:
/// then some keys may have been told already.
pub fn fields<'a>(json: &'a str, each: impl FnMut(&[u8], &'a str)) -> bool {
    struct Map<F>(F);
    impl<'de, F: FnMut(&[u8], &'de str)> Visitor<'de> for Map<F> {
        type Value = ();
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("an object") }
        fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
            while let Some(key) = map.next_key::<Key>()? { (self.0)(&key.0, map.next_value::<&'de RawValue>()?.get()); }
            Ok(())
        }
    }
    let mut d = Deserializer::from_str(json);
    let is_read = if json.trim_start().starts_with('{') { de::Deserializer::deserialize_map(&mut d, Map(each)).is_ok() } else { <IgnoredAny as de::Deserialize>::deserialize(&mut d).is_ok() };
    is_read && d.end().is_ok()
}

/// The text of a string; None for any other value.
pub fn text(json: &str) -> Option<Cow<'_, str>> {
    let inner = json.strip_prefix('"')?.strip_suffix('"')?;
    if memchr::memchr(b'\\', inner.as_bytes()).is_none() { return Some(Cow::Borrowed(inner)); }
    serde_json::from_str(json).or_else(|_| serde_json::from_str(&mend(json))).ok().map(Cow::Owned)
}
/// A string, or "" for no or another value.
pub fn string(json: Option<&str>) -> Cow<'_, str> { json.and_then(text).unwrap_or_default() }
/// A number, or 0.
pub fn number(json: Option<&str>) -> f64 { json.filter(|j| j.starts_with(|c: char| c == '-' || c.is_ascii_digit())).and_then(|j| j.parse().ok()).unwrap_or(0.0) }
pub fn is_true(json: Option<&str>) -> bool { json == Some("true") }

/// Half a surrogate pair, such as \ud83d alone, becomes the sign for an unreadable letter, and a bare control character in a string its escape.
pub fn mend(json: &str) -> String {
    let b = json.as_bytes();
    let half = |at: usize| -> Option<u32> { (b.get(at) == Some(&b'\\') && b.get(at + 1) == Some(&b'u')).then(|| json.get(at + 2..at + 6)).flatten().and_then(|h| u32::from_str_radix(h, 16).ok()) };
    let (mut out, mut from, mut at, mut is_in) = (String::with_capacity(json.len() + 16), 0, 0, false);
    while at < b.len() {
        match b[at] {
            b'"' => { is_in = !is_in; at += 1; }
            b'\\' => match half(at) {
                Some(0xD800..=0xDBFF) if matches!(half(at + 6), Some(0xDC00..=0xDFFF)) => at += 12,
                Some(0xD800..=0xDFFF) => { out += &json[from..at]; out += "\\ufffd"; at += 6; from = at; }
                _ => at += 2,
            },
            c if c < 32 && is_in => { out += &json[from..at]; out += &format!("\\u{c:04x}"); at += 1; from = at; }
            _ => at += 1,
        }
    }
    out += &json[from..];
    out
}

/// A whole file as JSON. An empty one is null, as in the C# version; None when it is broken, such as while it is being written.
pub fn whole(bytes: &[u8]) -> Option<Value> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if text.trim().is_empty() { return Some(Value::Null); }
    serde_json::from_str(text).or_else(|_| serde_json::from_str(&mend(text))).ok()
}

/// A number written without decimals when it has none, as .NET does.
pub fn plain(n: f64) -> Value { if n.fract() == 0.0 && n.abs() < 9e15 { Value::from(n as i64) } else { Value::from(n) } }
