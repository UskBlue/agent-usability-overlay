//! Key combinations that work while Claude is in front: their names, first choices and rules. The `platform` crate takes them from the system.
use serde_json::{Map, Value};
use std::collections::HashSet;

pub const ACTIONS: [&str; 11] = ["GalleryWalk", "Continue with New", "Save point", "Sync", "Logistics", "Usage", "My overlay button 1", "My overlay button 2", "My overlay button 3", "New project", "Progress report"];
/// Ctrl+Alt with digits, E or M types signs like @ and € on many keyboards, so those are not used here.
const FIRST: [&str; 11] = ["Ctrl+Alt+G", "Ctrl+Alt+N", "Ctrl+Alt+S", "Ctrl+Alt+Y", "Ctrl+Alt+L", "Ctrl+Alt+U", "Ctrl+Shift+F1", "Ctrl+Shift+F2", "Ctrl+Shift+F3", "Ctrl+Alt+P", "Ctrl+Alt+R"];

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action { Walk, New, Save, Sync, Logistics, Usage, Own(usize), Project, Report }

/// By the action's place in ACTIONS, which is also the number of its hot key, less one.
pub fn action(n: usize) -> Option<Action> {
    Some(match n { 0 => Action::Walk, 1 => Action::New, 2 => Action::Save, 3 => Action::Sync, 4 => Action::Logistics, 5 => Action::Usage, 6..=8 => Action::Own(n - 6), 9 => Action::Project, 10 => Action::Report, _ => return None })
}

pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const SHIFT: u32 = 4;

/// Modifiers as Windows' RegisterHotKey takes them, and the key's Windows code: its big letter or digit, or 0x70 and on for F1 to F12.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo { pub mods: u32, pub key: u32 }

impl Combo {
    /// None when it is no good combination.
    pub fn parse(text: &str) -> Option<Combo> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = code(parts.pop()?)?;
        let mut mods = 0;
        for p in parts { mods |= match p { "Ctrl" => CTRL, "Alt" => ALT, "Shift" => SHIFT, _ => return None }; }
        let (is_both, is_digit) = (mods == CTRL | ALT, (0x30..=0x39).contains(&key));
        // One of these with a letter alone, such as Ctrl+C, would take that key away from Claude.
        let is_good = mods & (CTRL | ALT) != 0 && (is_both || mods & SHIFT != 0) && !(is_both && (is_digit || [0x45, 0x4D, 0x51].contains(&key)));
        is_good.then_some(Combo { mods, key })
    }
    /// AltGr comes as Ctrl+Alt, so such a key could be taken away from someone who is writing: the keyboard has to be asked whether it types something.
    pub fn may_type(self) -> bool { self.mods & (CTRL | ALT) == CTRL | ALT }
}

fn code(key: &str) -> Option<u32> {
    match key.as_bytes() {
        [c @ b'A'..=b'Z'] | [b'D', c @ b'0'..=b'9'] => Some(*c as u32),
        [b'F', c @ b'1'..=b'9'] => Some(0x6F + (*c - b'0') as u32),
        [b'F', b'1', c @ b'0'..=b'2'] => Some(0x79 + (*c - b'0') as u32),
        _ => None,
    }
}

/// The words for keys held and pressed; None when it is no good combination. `key` is A to Z, D0 to D9 or F1 to F12.
pub fn name(ctrl: bool, alt: bool, shift: bool, key: &str) -> Option<String> {
    let combo = format!("{}{}{}{key}", if ctrl { "Ctrl+" } else { "" }, if alt { "Alt+" } else { "" }, if shift { "Shift+" } else { "" });
    Combo::parse(&combo).map(|_| combo)
}

/// "D1" is what Windows calls the 1 key.
pub fn show(combo: &str) -> String {
    if combo.is_empty() { return "off".into(); }
    match combo.as_bytes() { [.., b'D', b'0'..=b'9'] => format!("{}{}", &combo[..combo.len() - 2], &combo[combo.len() - 1..]), _ => combo.into() }
}

#[derive(Debug, Clone)]
pub struct Keys {
    chosen: [String; 11],
    /// Those another app has already. By their place in ACTIONS, as all numbers here.
    pub taken: HashSet<usize>,
    /// Those that type a letter or sign on this keyboard, as AltGr+S does in Polish. They are left alone.
    pub typing: HashSet<usize>,
    /// True while a new combination is being pressed.
    pub is_paused: bool,
}

impl Default for Keys { fn default() -> Self { Keys::new(&Value::Null) } }

impl Keys {
    pub fn new(map: &Value) -> Keys {
        let saved = |name: &str| map.get(name).filter(|v| !v.is_null());
        let told: [Option<String>; 11] = ACTIONS.map(|a| {
            let v = saved(a).or_else(|| saved(&a.replace("My overlay", "My")))?.as_str()?; // Their name in the first version.
            (v.is_empty() || Combo::parse(v).is_some()).then(|| v.to_string())
        });
        let mut chosen: [String; 11] = Default::default();
        // One key, one job: a first choice gives way to what the person picked for something else.
        for i in 0..11 { if let Some(v) = &told[i] { if !chosen.contains(v) { chosen[i] = v.clone(); } } }
        for i in 0..11 { if told[i].is_none() && !chosen.iter().any(|c| c == FIRST[i]) { chosen[i] = FIRST[i].into(); } }
        Keys { chosen, taken: HashSet::new(), typing: HashSet::new(), is_paused: false }
    }
    /// "" when it is off.
    pub fn chosen(&self, n: usize) -> &str { self.chosen.get(n).map_or("", |c| c) }
    pub fn combo(&self, n: usize) -> Option<Combo> { Combo::parse(self.chosen(n)) }
    /// Takes the keys away from what had them. "" turns it off.
    pub fn set(&mut self, n: usize, combo: &str) {
        if n >= 11 || !combo.is_empty() && Combo::parse(combo).is_none() { return; }
        for (i, c) in self.chosen.iter_mut().enumerate() { if i == n { *c = combo.into(); } else if c == combo { c.clear(); } }
    }
    pub(crate) fn json(&self) -> Value { Value::Object(ACTIONS.iter().zip(&self.chosen).map(|(a, c)| (a.to_string(), Value::from(c.as_str()))).collect::<Map<_, _>>()) }
    pub(crate) fn of(map: &Value) -> Keys { Keys::new(map.get("keys").unwrap_or(&Value::Null)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn at(name: &str) -> usize { ACTIONS.iter().position(|a| *a == name).unwrap() }
    #[test]
    fn keys_of_the_first_version_are_kept() {
        let old = Keys::new(&json!({"My button 2": "Ctrl+Alt+K", "My button 3": "", "Sync": "Ctrl+Alt+B"}));
        assert_eq!((old.chosen(7), old.chosen(8), old.chosen(at("Sync")), old.chosen(6)), ("Ctrl+Alt+K", "", "Ctrl+Alt+B", "Ctrl+Shift+F1"));
        assert_eq!(Keys::new(&json!({"My button 2": "Ctrl+Alt+K", "My overlay button 2": "Ctrl+Alt+J"})).chosen(7), "Ctrl+Alt+J", "newer ones win");
    }
    #[test]
    fn first_keys_are_all_good() {
        let k = Keys::default();
        for i in 0..11 { assert!(k.combo(i).is_some(), "{}", ACTIONS[i]); }
        assert_eq!((action(5), action(8), action(9), action(10), action(11)), (Some(Action::Usage), Some(Action::Own(2)), Some(Action::Project), Some(Action::Report), None));
    }
    #[test]
    fn keys_you_type_with_stay_yours() {
        for k in ["Ctrl+C", "G", "Shift+G", "Alt+F4", "Ctrl+Alt+D2", "Ctrl+Alt+E", "Ctrl+Alt+M", "Ctrl+Alt+Q", "Ctrl+Alt+Escape", "Win+G", "", "Ctrl+Alt+", "Ctrl+Alt+44", "Ctrl+Alt+F13", "Ctrl+Alt+g"] { assert_eq!(Combo::parse(k), None, "{k}"); }
        assert_eq!(Combo::parse("Ctrl+Shift+D1"), Some(Combo { mods: 6, key: 0x31 }));
        assert_eq!(Combo::parse("Ctrl+Alt+Shift+F12"), Some(Combo { mods: 7, key: 0x7B }));
        assert_eq!(Combo::parse("Alt+Shift+F1").unwrap().key, 0x70);
        assert!(Combo::parse("Ctrl+Alt+G").unwrap().may_type() && !Combo::parse("Ctrl+Shift+E").unwrap().may_type());
        assert_eq!([show("Ctrl+Shift+D1"), show(""), show("Ctrl+Alt+D"), show("Ctrl+Shift+F1")].join(" "), "Ctrl+Shift+1 off Ctrl+Alt+D Ctrl+Shift+F1");
        assert_eq!((name(true, true, false, "K").as_deref(), name(true, false, false, "K")), (Some("Ctrl+Alt+K"), None));
    }
    #[test]
    fn one_key_one_job() {
        let mut k = Keys::default();
        k.set(at("Usage"), "Ctrl+Alt+G");
        assert_eq!((k.chosen(5), k.chosen(0)), ("Ctrl+Alt+G", ""));
        k.set(1, ""); assert_eq!(k.chosen(1), "");
        let k = Keys::new(&json!({"Sync": "Ctrl+Alt+G", "Usage": "Ctrl+Alt+G", "Logistics": 5}));
        assert_eq!((k.chosen(0), k.chosen(3), k.chosen(5), k.chosen(4)), ("", "Ctrl+Alt+G", "", "Ctrl+Alt+L"), "also when the file says so twice");
        let k = Keys::new(&json!({"Sync": "Ctrl+Alt+P"}));
        assert_eq!((k.chosen(3), k.chosen(9)), ("Ctrl+Alt+P", ""), "a newer button does not take the keys someone picked before it was there");
    }
}
