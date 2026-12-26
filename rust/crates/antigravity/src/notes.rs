//! What Antigravity itself tells through the overlay's plugin: its hooks run the overlay's program at the start of a chat, before each call of a
//! model and at the end, and say which chat it is and where that is saved. Each chat gets a small note in the overlay's own folder.
//! Only chats that were told of are ever read. See docs/ANTIGRAVITY.md for why.
use overlay_model::{json, time::{Ms, DAY}};
use serde_json::{json, Value};
use std::{fs, io, path::{Path, PathBuf}, time::{Duration, SystemTime}};

const KEEP: Duration = Duration::from_millis(30 * DAY as u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Note { pub id: String, /// The chat it was started for by an agent, or itself.
    pub root: String, pub workspace: Option<String>, pub transcript: PathBuf, pub is_running: bool, pub at: Ms }

fn is_id(s: &str) -> bool { !s.is_empty() && s.len() <= 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }
/// The app's own file of one chat on this PC, and nothing else.
fn is_transcript(p: &Path) -> bool {
    let s = p.to_string_lossy();
    p.file_name().is_some_and(|n| n == "transcript.jsonl") && p.is_absolute() && !s.starts_with("\\\\") && !s.starts_with("//")
}

impl Note {
    /// From what a hook gets. None when it is not about a chat that can be read.
    pub fn of(asked: &str, now: Ms) -> Option<Note> {
        let v: Value = serde_json::from_str(asked).ok()?;
        let (id, root) = (json::str(&v, "conversationId"), json::str(&v, "rootConversationId"));
        let is_running = match json::str(&v, "hookEventName") { "PreInvocation" => true, "SessionStart" | "Stop" => false, _ => return None };
        let transcript = PathBuf::from(json::str(&v, "transcriptPath"));
        let workspace = json::items(&v, "workspacePaths").iter().find_map(|w| crate::transcript::path_of(w.as_str()?));
        (is_id(id) && is_transcript(&transcript)).then(|| Note { id: id.into(), root: if is_id(root) { root } else { id }.into(), workspace, transcript, is_running, at: now })
    }
    fn read(file: &Path) -> Option<Note> {
        let v: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        let (id, root, transcript) = (json::str(&v, "id"), json::str(&v, "root"), PathBuf::from(json::str(&v, "transcript")));
        (is_id(id) && is_id(root) && is_transcript(&transcript)).then(|| Note { id: id.into(), root: root.into(), workspace: Some(json::str(&v, "workspace").to_string()).filter(|w| !w.is_empty()), transcript, is_running: json::flag(&v, "running"), at: json::num(&v, "at") as Ms })
    }
    /// Whole or not at all, as the overlay can be reading it. Notes of chats that were not used for a month go.
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let to = folder.join(format!("{}.json", self.id));
        if !to.exists() { clear(folder, KEEP); }
        let new = folder.join(format!("{}.{}.new", self.id, std::process::id()));
        fs::write(&new, json!({ "id": self.id, "root": self.root, "workspace": self.workspace, "transcript": self.transcript, "running": self.is_running, "at": self.at }).to_string())?;
        fs::rename(&new, to).inspect_err(|_| { let _ = fs::remove_file(&new); })
    }
}

fn files(folder: &Path) -> impl Iterator<Item = PathBuf> { fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) }
fn clear(folder: &Path, older: Duration) {
    for f in files(folder).filter(|f| f.extension().is_some_and(|e| e == "json" || e == "new")) {
        let age = fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|m| SystemTime::now().duration_since(m).ok());
        if age.is_some_and(|a| a > older) { let _ = fs::remove_file(f); }
    }
}
pub fn all(folder: &Path) -> Vec<Note> { files(folder).filter(|f| f.extension().is_some_and(|e| e == "json")).filter_map(|f| Note::read(&f)).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_chat_that_was_told_of() {
        let dir = std::env::temp_dir().join(format!("agy-notes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("brain").join("a").join("transcript.jsonl");
        let of = |id: &str, event: &str, path: &Path| Note::of(&json!({ "conversationId": id, "rootConversationId": "", "workspacePaths": ["", "file:///home/me/Shop"], "transcriptPath": path, "hookEventName": event, "lastUserInput": "secret" }).to_string(), 5);
        let note = of("a", "PreInvocation", &path).unwrap();
        assert_eq!((note.root.as_str(), note.workspace.as_deref(), note.is_running), ("a", Some("/home/me/Shop"), true));
        assert!(!of("a", "Stop", &path).unwrap().is_running);
        for (id, event, path) in [("", "Stop", path.as_path()), ("../a", "Stop", &path), ("a", "PreToolUse", &path), ("a", "Stop", Path::new("transcript.jsonl")), ("a", "Stop", &dir.join("other.txt")), ("a", "Stop", Path::new("//pc/x/transcript.jsonl"))] { assert_eq!(of(id, event, path), None, "{id} {event} {path:?}"); }
        assert_eq!((Note::of("", 5), Note::of("[]", 5)), (None, None));
        note.save(&dir.join("notes")).unwrap();
        fs::write(dir.join("notes").join("b.json"), "{ half").unwrap();
        assert_eq!(all(&dir.join("notes")), [note.clone()]);
        assert!(!fs::read_to_string(dir.join("notes").join("a.json")).unwrap().contains("secret"), "nothing the person typed is kept");
        clear(&dir.join("notes"), KEEP);
        assert_eq!(all(&dir.join("notes")).len(), 1);
        std::thread::sleep(Duration::from_millis(20));
        clear(&dir.join("notes"), Duration::ZERO);
        assert!(all(&dir.join("notes")).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
