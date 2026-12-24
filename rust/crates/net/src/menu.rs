//! What a click in the "My PCs" menu does, without the drawing. NET.md tells what the menu shows.
use crate::{Link, Pcs};
use overlay_model::Trouble;

/// `words` is the line under Connect. `is_asked`: New code was pressed once and asks whether that is sure. Both start afresh when the menu opens.
#[derive(Debug, Clone, Default)]
pub struct Menu { pub words: String, pub is_asked: bool }

pub const CONNECTING: &str = "Connecting...";

impl Menu {
    /// The words on the button for a code.
    pub fn code_button(&self, pcs: &Pcs) -> &'static str { if pcs.code().is_empty() { "Make a code" } else if self.is_asked { "Sure? The old one stops working" } else { "New code" } }
    pub fn press_code(&mut self, pcs: &Pcs) {
        if !pcs.code().is_empty() && !self.is_asked { self.is_asked = true; return; }
        self.is_asked = false;
        pcs.set_code(&Pcs::new_code());
        self.words = "Windows may ask about your network. Press Allow for private networks.".into();
    }
    pub fn copied(&mut self, worked: bool) { self.words = if worked { "Copied. Paste it here on the other PC, under Sync, My PCs." } else { "Couldn't copy it. Try again" }.into(); }
    /// The code box is left: one that is not complete is not kept.
    pub fn keep_code(pcs: &Pcs, typed: &str) { if typed.trim().is_empty() || Pcs::clean_code(typed).is_some() { pcs.set_code(typed); } }
    /// True when the address is to be added now, on another thread, with `connected` after that.
    pub fn press_connect(&mut self, pcs: &Pcs, code: &str) -> bool {
        if !code.trim().is_empty() && Pcs::clean_code(code).is_none() { self.words = "That code isn't complete. Copy it from your other PC.".into(); return false; }
        Menu::keep_code(pcs, code);
        if self.words == CONNECTING { return false; }
        self.words = CONNECTING.into();
        true
    }
    pub fn connected(&mut self, how: Result<String, Trouble>) { self.words = how.unwrap_or_else(|t| t.0); }
    pub fn press_remove(&mut self, pcs: &Pcs, id: u64) { pcs.remove(id); self.words = "Removed. To cut that PC off for good, make a new code.".into(); }
}

/// The line under the Tailscale switch.
pub fn tailscale_words(link: &Link) -> String {
    let found = link.found();
    if !link.is_on() { "For PCs on your own Tailscale. Nothing to fill in.".into() } else if found.is_empty() { "On, for PCs signed in to the same Tailscale account. None found yet.".into() } else { format!("Found: {}", found.join(", ")) }
}

/// Whether the person connected PCs in either way, so the usage list says whose chats it shows.
pub fn is_shared(link: Option<&Link>, pcs: Option<&Pcs>) -> bool { link.is_some_and(|l| l.is_on() && !l.found().is_empty()) || pcs.is_some_and(|p| !p.code().is_empty() || !p.all().is_empty()) }
