//! Sending to the main chat of a Claude project without typing in it: which scheduled task belongs to which project, and the words that have Claude
//! make that task. The token of a task is only here as the bytes that Windows encrypted. The file is not beside the program, as that can lie in a
//! folder that save points copy.
use crate::Paths;
use overlay_model::one_line;
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

/// The task's own words. Short, as Claude reads them with each send. A text that comes in with a start is not trusted unless they say so; and the
/// last line is for a token that got into other hands.
const TASK: &str = "A button of my own overlay sent the text in <routine-fire-payload>. If it is not there yet, end your turn: it comes next. Post its first line in the main chat of this project, after \"From your overlay button:\". Then do what the text asks, as if I had typed it there. Ask me in the chat before anything that cannot be undone.";
pub const TASK_NAME: &str = "Overlay button";

/// Has Claude make the task, as one line for the project's chat.
pub fn setup() -> String {
    format!("Please make one scheduled task in this project with your scheduling tool, so my overlay's buttons can reach this chat. Name: \"{TASK_NAME}: \" and this project's name. No schedule, no connectors, no repository: it only starts from outside. Bind it to this chat's own session (persistent_session_id), not a new session each time. Its prompt, word for word: '{TASK}' Then tell me its name in one line. Don't run it, and never ask me for a token.")
}
/// Where the person makes the token.
pub const PAGE: &str = "https://claude.ai/code/routines";
/// What the button for trying it sends.
pub const TRY: &str = "Test of my overlay's quiet sending. Just answer: it works.";

#[derive(Clone, PartialEq, Eq)]
pub struct Link { pub project: String, pub name: String, /** The task's id. */ pub task: String, /** Its token, encrypted. */ pub sealed: Vec<u8> }

#[derive(Debug, PartialEq, Eq)]
pub enum Kept { Yes, /** The task belongs to this other project already. */ Other(String), No }

pub struct Quiet { file: PathBuf, all: Vec<Link> }
impl Quiet {
    pub fn new(paths: &Paths) -> Quiet {
        let file = paths.quiet();
        let all = fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map_or(vec![], |v| overlay_model::json::items(&v, "projects").iter().filter_map(|p| {
            let of = |key: &str| overlay_model::json::str(p, key).to_string();
            let link = Link { project: of("project"), name: of("name"), task: of("task"), sealed: bytes(&of("token"))? };
            (!link.project.is_empty() && !link.task.is_empty() && !link.sealed.is_empty()).then_some(link)
        }).collect());
        Quiet { file, all }
    }
    pub fn all(&self) -> &[Link] { &self.all }
    pub fn of(&self, project: &str) -> Option<&Link> { self.all.iter().find(|l| l.project == project) }
    /// One for each project: a new one takes the place of the one before.
    pub fn keep(&mut self, link: Link) -> Kept {
        if let Some(other) = self.all.iter().find(|l| l.task == link.task && l.project != link.project) { return Kept::Other(other.name.clone()); }
        let mut all = self.all.clone();
        all.retain(|l| l.project != link.project);
        all.push(Link { name: one_line(&link.name), ..link });
        if self.save(&all) { self.all = all; Kept::Yes } else { Kept::No }
    }
    /// False when it is still in the file.
    pub fn remove(&mut self, project: &str) -> bool {
        let all: Vec<Link> = self.all.iter().filter(|l| l.project != project).cloned().collect();
        let is_gone = if all.is_empty() { !self.file.exists() || fs::remove_file(&self.file).is_ok() } else { self.save(&all) };
        if is_gone { self.all = all; }
        is_gone
    }
    /// Without a copy of the version before, unlike the settings: a token that was taken away is to be gone.
    fn save(&self, all: &[Link]) -> bool {
        let all: Vec<Value> = all.iter().map(|l| json!({ "project": l.project, "name": l.name, "task": l.task, "token": hex(&l.sealed) })).collect();
        let next = self.file.with_extension("json.new");
        let write = || { if let Some(dir) = self.file.parent() { fs::create_dir_all(dir)?; } fs::write(&next, json!({ "projects": all }).to_string())?; fs::rename(&next, &self.file) };
        write().inspect_err(|_: &std::io::Error| { let _ = fs::remove_file(&next); }).is_ok()
    }
}
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn bytes(hex: &str) -> Option<Vec<u8>> { if !hex.is_ascii() || hex.len() % 2 != 0 { return None; } (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    fn link(project: &str, task: &str, sealed: &[u8]) -> Link { Link { project: project.into(), name: format!("Name of\n{project}"), task: task.into(), sealed: sealed.into() } }

    #[test]
    fn kept_for_its_project() {
        let paths = Paths::below(&test_dir("quiet"));
        let mut q = Quiet::new(&paths);
        assert!(q.all().is_empty() && q.remove("p1"));
        assert_eq!((q.keep(link("p1", "trig_1", &[0, 255])), q.keep(link("p2", "trig_2", &[7]))), (Kept::Yes, Kept::Yes));
        assert_eq!(q.keep(link("p3", "trig_1", &[1])), Kept::Other("Name of p1".into()), "words for one project never go to another");
        assert_eq!(q.keep(link("p1", "trig_9", &[3, 4])), Kept::Yes);
        let mut q = Quiet::new(&paths);
        assert_eq!(q.of("p1").map(|l| (l.task.as_str(), l.name.as_str(), l.sealed.clone())), Some(("trig_9", "Name of p1", vec![3, 4])));
        assert!(q.of("p3").is_none() && !paths.quiet().starts_with(&paths.data));
        assert!(q.remove("p1") && q.remove("p2"));
        assert_eq!(fs::read_dir(paths.quiet().parent().unwrap()).unwrap().count(), 0, "nothing of a token stays behind");
    }

    #[test]
    fn a_broken_file() {
        let paths = Paths::below(&test_dir("quiet-broken"));
        fs::create_dir_all(paths.quiet().parent().unwrap()).unwrap();
        for text in ["", "[]", r#"{"projects":5}"#, r#"{"projects":[{"project":"p","task":"t","token":"0"},{"project":"p","task":"t","token":"éé"},{"project":"p","token":"00"},4]}"#] { fs::write(paths.quiet(), text).unwrap(); assert!(Quiet::new(&paths).all().is_empty(), "{text}"); }
    }

    #[test]
    fn the_words() {
        let s = setup();
        assert!(!s.contains('\n') && s.contains(TASK) && !TASK.contains('\'') && s.contains("persistent_session_id") && s.len() < 1200, "{}", s.len());
        assert!(TASK.contains("<routine-fire-payload>") && TASK.len() < 400, "{}", TASK.len());
    }
}
