//! Key combinations that work while the app is in front.
use crate::api::{Held, Key};
use std::fmt;

pub const ACTIONS: [&str; 11] = ["GalleryWalk", "Continue with New", "Save point", "Sync", "Logistics", "Usage", "My overlay button 1", "My overlay button 2", "My overlay button 3", "New project", "Progress report"];
/// Ctrl+Alt with digits, E or M types signs like @ and € on many keyboards, so those are not used here.
pub const FIRST: [&str; 11] = ["Ctrl+Alt+G", "Ctrl+Alt+N", "Ctrl+Alt+S", "Ctrl+Alt+Y", "Ctrl+Alt+L", "Ctrl+Alt+U", "Ctrl+Shift+F1", "Ctrl+Shift+F2", "Ctrl+Shift+F3", "Ctrl+Alt+P", "Ctrl+Alt+R"];

/// Only good ones can be made. As text it is what choices.json holds: "D1" is what Windows calls the 1 key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Combo { ctrl: bool, alt: bool, shift: bool, key: Key }

impl Combo {
    /// None when it is no good combination.
    pub fn new(held: Held, key: Key) -> Option<Self> {
        let Held { ctrl, alt, shift } = held;
        let is_key = match key { Key::Letter(c) => c.is_ascii_uppercase(), Key::Digit(d) => d < 10, Key::F(n) => (1..=12).contains(&n), _ => false };
        // One of these with a letter alone, such as Ctrl+C, would take that key away from the app.
        let is_enough = ctrl && alt || (ctrl || alt) && shift;
        let is_sign = ctrl && alt && !shift && matches!(key, Key::Digit(_) | Key::Letter('E' | 'M' | 'Q'));
        (is_key && is_enough && !is_sign).then_some(Combo { ctrl, alt, shift, key })
    }
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let last = parts.pop()?;
        let mut held = Held::default();
        for p in parts { match p { "Ctrl" => held.ctrl = true, "Alt" => held.alt = true, "Shift" => held.shift = true, _ => return None } }
        let number = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<u8>().ok()).flatten();
        let key = match last.as_bytes() {
            [c @ b'A'..=b'Z'] => Key::Letter(*c as char),
            [b'D', d @ b'0'..=b'9'] => Key::Digit(d - b'0'),
            [b'F', ..] => Key::F(number(&last[1..])?),
            _ => return None,
        };
        Combo::new(held, key)
    }
    pub fn held(&self) -> Held { Held { ctrl: self.ctrl, alt: self.alt, shift: self.shift } }
    pub fn key(&self) -> Key { self.key }
    /// As it is shown to the person: Ctrl+Shift+1.
    pub fn show(&self) -> String { let s = self.to_string(); match self.key { Key::Digit(d) => format!("{}{d}", &s[..s.len() - 2]), _ => s } }
}
impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (is_held, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] { if is_held { f.write_str(name)?; } }
        match self.key { Key::Letter(c) => write!(f, "{c}"), Key::Digit(d) => write!(f, "D{d}"), Key::F(n) => write!(f, "F{n}"), _ => Ok(()) }
    }
}

/// The combination of each action, "" for off, from the "keys" of choices.json. The newer name of an action wins over its name in the first version.
pub fn chosen(map: &serde_json::Value) -> [String; 11] {
    std::array::from_fn(|i| {
        let told = [ACTIONS[i].to_string(), ACTIONS[i].replace("My overlay", "My")].iter().find_map(|n| map.get(n).filter(|v| !v.is_null())).and_then(|v| v.as_str());
        told.filter(|v| v.is_empty() || Combo::parse(v).is_some()).unwrap_or(FIRST[i]).to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_first_version() {
        let old = chosen(&serde_json::json!({ "My button 2": "Ctrl+Alt+K", "My button 3": "", "Sync": "Ctrl+Alt+B" }));
        assert_eq!([&old[7], &old[8], &old[3], &old[6]], ["Ctrl+Alt+K", "", "Ctrl+Alt+B", "Ctrl+Shift+F1"], "keys picked in the first version are kept");
        assert_eq!(chosen(&serde_json::json!({ "My button 2": "Ctrl+Alt+K", "My overlay button 2": "Ctrl+Alt+J" }))[7], "Ctrl+Alt+J", "newer ones win");
        assert_eq!(chosen(&serde_json::json!({ "Sync": "Ctrl+C", "Usage": 5 })), FIRST.map(String::from));
    }
    #[test]
    fn good_ones() {
        for good in FIRST.iter().chain(&["Ctrl+Shift+D1", "Alt+Shift+Q", "Ctrl+Alt+Shift+E", "Ctrl+Alt+F12"]) { assert_eq!(Combo::parse(good).map(|c| c.to_string()).as_deref(), Some(*good)); }
        for bad in ["", "G", "Ctrl+C", "Shift+F1", "Ctrl+Alt+D2", "Ctrl+Alt+E", "Ctrl+Alt+M", "Ctrl+Alt+Q", "Ctrl+Alt+F13", "Ctrl+Alt+F0", "Ctrl+Alt+F+1", "Win+Alt+G", "Ctrl+Alt+g", "Ctrl+Alt+Escape", "Ctrl+Alt+é"] { assert_eq!(Combo::parse(bad), None, "{bad}"); }
        assert_eq!(Combo::parse("Ctrl+Shift+D1").unwrap().show(), "Ctrl+Shift+1");
    }
}
