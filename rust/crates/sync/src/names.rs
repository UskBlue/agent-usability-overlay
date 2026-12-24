//! Names that count as the same in capitals and small letters, as Windows does with files.
use std::collections::HashMap;

/// A name in capitals, letter by letter, the way Windows compares file names.
#[cfg(windows)]
pub fn fold(name: &str) -> String {
    #[link(name = "ntdll")]
    extern "system" { fn RtlUpcaseUnicodeChar(c: u16) -> u16; }
    if name.is_ascii() { return name.to_ascii_uppercase(); }
    // SAFETY: takes and gives a plain number.
    String::from_utf16_lossy(&name.encode_utf16().map(|c| unsafe { RtlUpcaseUnicodeChar(c) }).collect::<Vec<_>>())
}
#[cfg(not(windows))]
pub fn fold(name: &str) -> String {
    name.chars().map(|c| { let mut up = c.to_uppercase(); match (up.next(), up.next()) { (Some(one), None) => one, _ => c } }).collect()
}

/// What tells two files apart: on Linux, a.txt and A.txt are two.
pub fn place(name: &str) -> String { if cfg!(windows) { fold(name) } else { name.to_string() } }

/// A map that keeps the order in which names were added, and how they were first written.
#[derive(Clone)]
pub struct Names<V> { how: fn(&str) -> String, at: HashMap<String, usize>, items: Vec<Option<(String, V)>> }

impl<V> Names<V> {
    pub fn of_parts() -> Self { Names { how: fold, at: HashMap::new(), items: Vec::new() } }
    pub fn of_files() -> Self { Names { how: place, at: HashMap::new(), items: Vec::new() } }
    pub fn get(&self, name: &str) -> Option<&V> { self.items[*self.at.get(&(self.how)(name))?].as_ref().map(|i| &i.1) }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut V> { self.items[*self.at.get(&(self.how)(name))?].as_mut().map(|i| &mut i.1) }
    pub fn has(&self, name: &str) -> bool { self.at.contains_key(&(self.how)(name)) }
    pub fn set(&mut self, name: &str, value: V) {
        if let Some(old) = self.get_mut(name) { *old = value; return; }
        self.at.insert((self.how)(name), self.items.len());
        self.items.push(Some((name.to_string(), value)));
    }
    pub fn remove(&mut self, name: &str) { if let Some(i) = self.at.remove(&(self.how)(name)) { self.items[i] = None; } }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> { self.items.iter().flatten().map(|i| (i.0.as_str(), &i.1)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters() {
        assert_eq!(fold("å é я.txt"), "Å É Я.TXT");
        let mut n = Names::of_parts();
        n.set("Src/", 1); n.set("b", 2); n.set("SRC/", 3); n.remove("B"); n.set("c", 4);
        assert_eq!(n.iter().collect::<Vec<_>>(), [("Src/", &3), ("c", &4)]);
    }
    /// Or a file could pass for another than .mcp.json, and yet become it on the disk.
    #[test]
    #[cfg(windows)]
    fn no_other_letter_becomes_a_plain_one() {
        for c in (128..=0xFFFFu32).filter_map(char::from_u32) { assert!(!fold(&c.to_string()).is_ascii(), "{c:?}"); }
    }
}
