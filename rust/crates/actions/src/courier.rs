//! Hands a prompt to the usage mod in one chat, which says in its own record that it took it.
use crate::paths::{read, Paths};
use overlay_model::time;
use serde_json::json;
use std::{fs, hash::{BuildHasher, Hasher}, io::{self, ErrorKind}, path::PathBuf};

/// The mod takes no longer one, in letters as JavaScript counts them.
pub const MOST_PROMPT: usize = 6000;

/// "own" is for the words of the person's own buttons, and of Sync; the mod takes the other kind only when they begin with "GalleryWalk: ".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Walk, Own }

#[derive(Debug)]
pub struct Courier { file: PathBuf, stores: PathBuf, number: Option<String> }

impl Courier {
    pub fn new(paths: &Paths) -> Courier {
        let claude = paths.home.join(".claude");
        Courier { file: claude.join("usage-button").join("request.json"), stores: claude.join("plugins").join("store"), number: None }
    }

    /// `chat` is the chat's id. Fails at once for words the mod would never take.
    pub fn send(&mut self, chat: &str, text: &str, kind: Kind) -> io::Result<()> {
        self.number = None;
        if text.trim().is_empty() || text.encode_utf16().count() > MOST_PROMPT { return Err(ErrorKind::InvalidInput.into()); }
        let number = new_number();
        if let Some(dir) = self.file.parent() { fs::create_dir_all(dir)?; }
        let next = self.file.with_extension("json.new");
        fs::write(&next, json!({ "number": number, "chat": chat, "kind": if kind == Kind::Own { "own" } else { "walk" }, "at": time::now(), "text": text }).to_string())?;
        fs::rename(next, &self.file)?;
        self.number = Some(number);
        Ok(())
    }
    pub fn cancel(&self) -> io::Result<()> { match fs::remove_file(&self.file) { Err(e) if e.kind() != ErrorKind::NotFound => Err(e), _ => Ok(()) } }
    pub fn is_taken(&self) -> bool { self.number.as_ref().is_some_and(|n| self.holds(&[n])) }
    /// Taken by the mod, but then refused by Claude Code.
    pub fn has_failed(&self) -> bool { self.number.as_ref().is_some_and(|n| self.holds(&[&format!("\"failed\":\"{n}"), &format!("\"failed\": \"{n}")])) }

    /// What the usage mod leaves, under its name now or its first one.
    fn holds(&self, any: &[&str]) -> bool {
        fs::read_dir(&self.stores).into_iter().flatten().flatten().any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.ends_with(".json") && (name.starts_with("usage-button-feed_") || name.starts_with("activity-dropdown_"))
                && read(&e.path()).is_ok_and(|t| { let t = String::from_utf8_lossy(&t); any.iter().any(|a| t.contains(a)) })
        })
    }
}

/// The wait for the mod after send(): look once a second.
#[derive(Debug, Default)]
pub struct Wait { turns: u32, was_taken: bool }
impl Wait {
    /// None while it is not known; then whether the chat took the words. The request is taken away then.
    pub fn look(&mut self, courier: &Courier) -> Option<bool> {
        let is_taken = courier.is_taken();
        // The mod takes nothing older than 8 seconds, so past 12 it can no longer arrive.
        if !is_taken { self.turns += 1; if self.turns < 12 { return None; } }
        if is_taken && !self.was_taken { self.was_taken = true; return None; } // One more look, whether it was refused after all.
        let is_sent = is_taken && !courier.has_failed();
        let _ = courier.cancel();
        Some(is_sent)
    }
}

/// A number no other press has, in the form of a GUID. The hasher's keys are random.
pub(crate) fn new_number() -> String {
    let some = || { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_i64(time::now()); h.finish() };
    let (a, b) = (some(), some());
    format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, a >> 16 & 0xFFFF, a & 0xFFF, b >> 48 & 0x3FFF | 0x8000, b & 0xFFFF_FFFF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use overlay_model::json::{num, str};
    use serde_json::Value;

    #[test]
    fn a_prompt_goes_and_is_taken() {
        let paths = Paths::below(&test_dir("courier"));
        let (store, req) = (paths.home.join(".claude/plugins/store"), paths.home.join(".claude/usage-button/request.json"));
        fs::create_dir_all(&store).unwrap();
        let mut k = Courier::new(&paths);
        assert!(!k.is_taken() && !k.has_failed());
        k.send("chat", "GalleryWalk: hi", Kind::Walk).unwrap();
        assert!(!k.is_taken());
        fs::write(store.join("other_1.json"), fs::read(&req).unwrap()).unwrap();
        assert!(!k.is_taken(), "another mod's store does not count");
        fs::write(store.join("usage-button-feed_test-1.json"), fs::read(&req).unwrap()).unwrap();
        assert!(k.is_taken());
        k.send("chat", "GalleryWalk: again", Kind::Walk).unwrap();
        assert!(!k.is_taken());
        k.cancel().unwrap(); k.cancel().unwrap();
        assert!(!req.exists());

        let odd = "say \"hi\" 100% \\n\r\nnew \u{1F600} <b>&amp; \u{2028}";
        k.send("chat", odd, Kind::Own).unwrap();
        let row: Value = serde_json::from_slice(&fs::read(&req).unwrap()).unwrap();
        assert_eq!((str(&row, "text"), str(&row, "chat"), str(&row, "kind"), str(&row, "number").len()), (odd, "chat", "own", 36));
        assert!((num(&row, "at") - time::now() as f64).abs() < 5000.0 && row["at"].is_i64());
        assert!(k.send("chat", &"å".repeat(6001), Kind::Own).is_err() && k.send("chat", " \n", Kind::Own).is_err() && k.send("chat", &"å".repeat(6000), Kind::Own).is_ok(), "what the mod never takes is not sent");
    }

    #[test]
    fn the_wait() {
        let paths = Paths::below(&test_dir("wait"));
        let store = paths.home.join(".claude/plugins/store"); fs::create_dir_all(&store).unwrap();
        let mut k = Courier::new(&paths);
        k.send("c", "x", Kind::Own).unwrap();
        let mut w = Wait::default();
        assert_eq!((0..12).map(|_| w.look(&k)).collect::<Vec<_>>(), [[None; 11].as_slice(), &[Some(false)]].concat());
        for (end, is_sent) in [("", true), ("failed", false)] {
            k.send("c", "x", Kind::Own).unwrap();
            let n = k.number.clone().unwrap();
            fs::write(store.join("activity-dropdown_1.json"), format!("{{\"taken\":\"{n}\",\"failed\":\"{}\"}}", if end.is_empty() { "" } else { &n })).unwrap();
            let mut w = Wait::default();
            assert_eq!((w.look(&k), w.look(&k), k.file.exists()), (None, Some(is_sent), false));
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_store_is_passed_over() {
        use std::os::windows::fs::OpenOptionsExt;
        let paths = Paths::below(&test_dir("stores"));
        let store = paths.home.join(".claude/plugins/store"); fs::create_dir_all(&store).unwrap();
        let mut k = Courier::new(&paths);
        k.send("c", "x", Kind::Own).unwrap();
        let (a, b) = (store.join("activity-dropdown_a.json"), store.join("usage-button-feed_b.json"));
        fs::write(&a, "{}").unwrap(); fs::write(&b, format!("{{\"taken\":\"{}\"}}", k.number.clone().unwrap())).unwrap();
        { let _held = fs::File::options().read(true).write(true).share_mode(0).open(&a).unwrap(); assert!(k.is_taken()); }
        { let _held = fs::File::options().write(true).share_mode(3).open(&b).unwrap(); assert!(k.is_taken(), "also while it is written"); }
        let me = std::env::var("USERNAME").unwrap();
        let acl = |args: [&str; 2]| std::process::Command::new("icacls").arg(&a).args(args).output().unwrap().status.success();
        assert!(acl(["/deny", &format!("{me}:(RD)")]));
        assert!(read(&a).is_err() && k.is_taken(), "one that may not be read");
        assert!(acl(["/remove:d", &me]));
    }
}
