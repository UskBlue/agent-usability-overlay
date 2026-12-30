//! How each overlay talks with its own app. Every app has its own best way, and only this file knows which:
//! a new app, or a better way to reach one, is a new `Talk` here, and nothing else in the overlay changes.
use overlay_actions::{courier::{Kind, Wait}, menu::Page, Courier, Paths};
use overlay_menus::Caps;
use overlay_model::App;
use std::io;

pub(crate) trait Talk {
    /// The buttons that can work with this app.
    fn caps(&self) -> Caps;
    /// Hands words to this chat. Fails when the app has no way for that: then the person gets them to paste.
    fn send(&mut self, chat: &str, words: &str, kind: Kind) -> io::Result<()>;
    /// Whether the chat took what was sent last; None while that is not known. Asked once a second.
    fn is_taken(&self, wait: &mut Wait) -> Option<bool>;
    /// The app's own link to a chat.
    fn link_to(&self, _chat: &str) -> Option<Page> { None }
    fn has_links(&self) -> bool { false }
    /// Whether the app has projects with a main chat, which its window can be read for and typed in.
    fn has_projects(&self) -> bool { false }
    /// Whether the overlay can tell which chat is on screen.
    fn knows_open_chat(&self) -> bool { false }
    /// What a button says without an open chat.
    fn no_chat(&self) -> &'static str { "Open a chat first" }
}

pub(crate) fn of(app: App, paths: &Paths) -> Box<dyn Talk> { match app { App::Claude => Box::new(Claude(Courier::new(paths))), App::Antigravity => Box::new(Antigravity) } }

/// Through the overlay's mod in Claude Code, Claude's own links, and the window of a project.
struct Claude(Courier);
impl Talk for Claude {
    fn caps(&self) -> Caps { Caps::ALL }
    fn send(&mut self, chat: &str, words: &str, kind: Kind) -> io::Result<()> { self.0.send(chat, words, kind) }
    fn is_taken(&self, wait: &mut Wait) -> Option<bool> { wait.look(&self.0) }
    /// The id is checked, as it comes from a file.
    fn link_to(&self, chat: &str) -> Option<Page> {
        let is_id = chat.strip_prefix("local_").is_some_and(|i| i.len() == 36 && i.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'));
        is_id.then(|| Page::Web(format!("claude://claude.ai/epitaxy/{chat}")))
    }
    fn has_links(&self) -> bool { true }
    fn has_projects(&self) -> bool { true }
    fn knows_open_chat(&self) -> bool { true }
    fn no_chat(&self) -> &'static str { "Open a Code chat first" }
}

/// Through the overlay's plugin there, which tells of the chats and stops one at its max. It takes no prompts: see docs/ANTIGRAVITY.md.
struct Antigravity;
impl Talk for Antigravity {
    /// Which chat is open is not known, so nothing is done with a chat's folder.
    fn caps(&self) -> Caps { Caps { walk: false, handoff: false, project: false, report: false, pcs: false, saves: false, projects: false, ..Caps::ALL } }
    fn send(&mut self, _: &str, _: &str, _: Kind) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
    fn is_taken(&self, _: &mut Wait) -> Option<bool> { Some(false) }
}
