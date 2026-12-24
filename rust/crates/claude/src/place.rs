//! Which project a chat belongs to.
use crate::tally::{fold, Tally};
use overlay_model::Chat;
use std::collections::{HashMap, HashSet};

/// The folder a chat belongs to: for a worktree, the project it was made from. "" for one the app made up for a chat without a folder.
fn home(folder: &str, is_windows: bool) -> String {
    // Both signs are one byte, so a place in the one is a place in the other.
    let same = folder.replace('/', "\\");
    let same = same.trim_end_matches('\\');
    let low = same.to_ascii_lowercase();
    if low.contains("\\scratch-workspaces\\") { return String::new(); }
    let end = low.find("\\.claude\\worktrees\\").filter(|at| *at > 0).unwrap_or(same.len());
    if is_windows { &same[..end] } else { &folder[..end] }.into()
}
fn name_of(home: &str) -> &str { home.rsplit(['\\', '/']).next().unwrap_or("") }

/// Puts a chat under its Claude project, or else under the folder it was started in. `app_folder` is what the app tells, or "". Returns the
/// name and what tells it apart.
pub fn of(app_folder: &str, tally: Option<&Tally>) -> (String, String) {
    if let Some(p) = tally.and_then(|t| t.project.clone()).filter(|p| !p.0.is_empty()) { return p; }
    let folder = if app_folder.is_empty() { tally.and_then(|t| t.folder.as_deref()).unwrap_or("") } else { app_folder };
    let home = home(folder, cfg!(windows));
    (name_of(&home).into(), home)
}

/// Two folders with one name get the folder they are in behind it. For the chats of this PC.
pub fn tell_apart(chats: &mut [Chat]) {
    let mut ids: HashMap<String, HashSet<String>> = HashMap::new();
    for c in &*chats { ids.entry(fold(c.project.as_deref().unwrap_or(""))).or_default().insert(fold(c.project_id.as_deref().unwrap_or(""))); }
    for c in chats {
        let (Some(project), Some(id)) = (&mut c.project, &c.project_id) else { continue };
        if project.is_empty() || ids[&fold(project)].len() < 2 { continue; }
        if let Some(end) = id.rfind(['\\', '/']).filter(|end| *end > 0) { *project += &format!(" ({})", name_of(&id[..end])); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn homes() {
        for (folder, windows, other) in [
            ("C:\\Shop\\.claude\\worktrees\\new-look", "C:\\Shop", "C:\\Shop"), ("C:/Shop/", "C:\\Shop", "C:/Shop"), ("/home/me/shop/.claude/worktrees/a/b", "\\home\\me\\shop", "/home/me/shop"),
            ("/home/me/x/scratch-workspaces/y/scratch-1", "", ""), ("", "", ""), ("/", "", ""), ("C:\\\u{e5}\u{130}\\.CLAUDE\\Worktrees\\x", "C:\\\u{e5}\u{130}", "C:\\\u{e5}\u{130}")] {
            assert_eq!((home(folder, true).as_str(), home(folder, false).as_str()), (windows, other), "{folder}");
        }
        assert_eq!([name_of("C:\\a\\b"), name_of("/home/me/shop"), name_of("C:"), name_of("")], ["b", "shop", "C:", ""]);
        let chat = |id: &str| Chat { project: Some(name_of(id).into()), project_id: Some(id.into()), ..Default::default() };
        let mut all = [chat("/a/Shop"), chat("/b/shop"), chat("/c/else"), chat("/Shop")];
        tell_apart(&mut all);
        assert_eq!(all.map(|c| c.project.unwrap()), ["Shop (a)", "shop (b)", "else", "Shop"]);
    }
}
