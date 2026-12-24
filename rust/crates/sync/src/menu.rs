//! What the Sync menu says and does, without drawing it.
use crate::{is_home, is_ours, uses_git, GitSync, Outcome, Part, Repo, HOME};

/// The parts of another project to choose from, before anything is taken from it. For that folder and link only.
#[derive(Debug, Clone, Default)]
pub struct Choice { pub parts: Vec<Part>, pub folder: String, pub url: String }
impl Choice {
    pub fn is_for(&self, folder: &str, url: &str) -> bool { !folder.is_empty() && folder == self.folder && url == self.url }
    /// False when GitHub does not show what is in the project.
    pub fn is_known(&self) -> bool { self.parts.iter().any(|p| p.files > 0) }
    pub fn has_new(&self) -> bool { self.parts.iter().any(|p| p.is_new) }
    /// Whether there is something to sync, so the button works.
    pub fn is_any(&self) -> bool { !self.is_known() || self.parts.iter().any(|p| p.is_taken) }
    pub fn go_words(&self) -> &'static str { if self.is_any() { "Sync what is on" } else { "Turn on at least one" } }
    pub fn intro(&self) -> String {
        let (owner, name) = Repo::parse(&self.url).map_or_else(Default::default, |r| (r.owner, r.name));
        format!("The link goes to {owner}/{name}. Choose what Sync may put in your folder \"{}\".", folder_name(&self.folder))
    }
    /// The two groups: title, words, and where their parts are in `parts`. One without parts is not shown.
    pub fn groups(&self) -> Vec<(&'static str, &'static str, Vec<usize>)> {
        let of = |is: bool| self.parts.iter().enumerate().filter(|p| p.1.is_for_claude() == is).map(|p| p.0).collect::<Vec<_>>();
        [("Things Claude acts on", "These can make Claude run things on your PC, so skills, agents and commands start off. Only take them from people you trust.", of(true)), ("The project's files", "Everything else in the project.", of(false))]
            .into_iter().filter(|g| !g.2.is_empty()).collect()
    }
}

impl Part {
    /// "3 files", or "" when that is not known.
    pub fn count_words(&self) -> String { match self.files { 0 => String::new(), 1 => "1 file".into(), n => format!("{n} files") } }
    /// The dim line under the name; "" for none.
    pub fn names_line(&self) -> String { if self.is_for_claude() || self.key.is_empty() { some(&self.names, 12, ", ") } else { String::new() } }
    /// What shows while the pointer is on the row; "" for nothing.
    pub fn tip(&self) -> String { if self.files > 0 { some(&self.names, 30, "\n") } else { String::new() } }
}
fn some(names: &[String], most: usize, between: &str) -> String { names[..names.len().min(most)].join(between) + &if names.len() > most { format!("{between}...") } else { String::new() } }

/// The last name of a folder, with / or \ in it.
pub fn folder_name(folder: &str) -> &str { let f = folder.trim_end_matches(['/', '\\']); f.rsplit(['/', '\\']).next().unwrap_or(f) }

/// The link in the box: a project without its own has the overlay's.
pub fn shown_link(sync: &GitSync, folder: Option<&str>) -> String { Some(sync.url_for(folder.unwrap_or(""))).filter(|u| Repo::parse(u).is_some()).unwrap_or_else(|| HOME.into()) }
pub fn title(folder: Option<&str>, url: &str) -> String { match folder { Some(f) if !is_home(url) => format!("Sync from GitHub: {}", folder_name(f)), _ => "Sync the overlay".into() } }
/// "Leaves out: ...", with "Choose parts" beside it; None before the first choice.
pub fn left_out_words(sync: &GitSync, folder: Option<&str>, url: &str) -> Option<String> {
    let left = sync.left_out(folder?).filter(|_| !is_home(url))?;
    Some(if left.is_empty() { "Takes everything".into() } else { format!("Leaves out: {}", left.join(", ")) })
}
/// Keeps the link that was typed. The overlay's own is what a project without a link has, so it is never kept for one.
pub fn keep(sync: &GitSync, folder: Option<&str>, typed: &str) {
    if let Some(f) = folder.filter(|_| typed.trim().is_empty() || Repo::parse(typed).is_some()) { sync.set_url(f, if is_home(typed) { "" } else { typed }); }
}
/// Why "Sync now" can't go on with what was typed.
pub fn wrong_link(folder: Option<&str>, typed: &str) -> Option<&'static str> {
    if typed.trim().is_empty() { None }
    else if Repo::parse(typed).is_none() { Some("That isn't a GitHub project link. It looks like github.com/name/project") }
    else if folder.is_none() && !is_home(typed) { Some("Open a Code chat first, so I know which folder it goes in.") }
    else { None }
}
/// "Left out for safety: ..."; None when nothing was.
pub fn unsafe_words(done: &Outcome) -> Option<String> { (!done.unsafes.is_empty()).then(|| format!("Left out for safety: {}", done.unsafes[..done.unsafes.len().min(5)].join(", "))) }

/// What a press on Sync leads to. The caller has looked that nothing else goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// No link of its own: update the overlay.
    Update,
    /// The choice of parts is still to be answered.
    ShowParts,
    /// Send GitSync::words to the chat.
    TellClaude,
    /// GitSync::look, then show the parts it gives, or else TellClaude.
    Look,
    Run { asks: bool },
}
/// `picks`: the person wants to choose the parts anew.
pub fn step(sync: &GitSync, folder: Option<&str>, picks: bool, waiting: Option<&Choice>) -> Step {
    let folder = folder.unwrap_or("");
    let url = sync.url_for(folder);
    if Repo::parse(&url).is_none() { return Step::Update; }
    if waiting.is_some_and(|c| c.is_for(folder, &url)) { return Step::ShowParts; }
    let (asks, git) = (!is_ours(&url), uses_git(folder));
    if git && !asks { Step::TellClaude } else if git || picks { Step::Look } else { Step::Run { asks } }
}

/// What the button in the bar says after a sync. When it went wrong, it says "Didn't work" and the menu the trouble.
pub fn button_words(done: &Outcome) -> String {
    if done.failed > 0 { format!("{} {} not updated", done.failed, if done.failed == 1 { "file" } else { "files" }) }
    else if !done.is_up_to_date() { format!("{} updated", done.new + done.changed + done.removed) }
    else if !done.kept.is_empty() { format!("{} not updated", done.kept.len()) } else { "Up to date".into() }
}
/// And what the menu says.
pub fn menu_words(done: &Outcome) -> String {
    if done.is_up_to_date() { return "Nothing new to get.".into(); }
    format!("{} new, {} changed, {} removed{}.", done.new, done.changed, done.removed, if done.failed > 0 { format!(", {} could not be written", done.failed) } else { String::new() })
}
