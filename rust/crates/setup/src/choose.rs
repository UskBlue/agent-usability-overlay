//! The AI apps a person can choose from when installing, and what can be said about each on this PC.
use crate::{find, Places};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ai { Claude, Antigravity, ChatGpt }
pub const ALL: [Ai; 3] = [Ai::Claude, Ai::Antigravity, Ai::ChatGpt];

/// The apps Install can connect. Add Antigravity only after a yes from Google to question 1 in docs/ANTIGRAVITY.md, and ChatGPT once it has a reader.
pub const READY: &[Ai] = &[Ai::Claude];

impl Ai {
    pub fn name(self) -> &'static str { match self { Ai::Claude => "Claude", Ai::Antigravity => "Google Antigravity", Ai::ChatGpt => "ChatGPT" } }
    /// As it is typed after --apps.
    pub fn of(word: &str) -> Option<Ai> {
        match word.trim().to_ascii_lowercase().as_str() { "claude" => Some(Ai::Claude), "antigravity" => Some(Ai::Antigravity), "chatgpt" => Some(Ai::ChatGpt), _ => None }
    }
    /// Why it can't be chosen while it is not in READY.
    pub fn not_yet(self) -> &'static str {
        match self {
            Ai::Claude => "Not ready yet.",
            Ai::Antigravity => "Not yet. We are waiting for Google to say that it is allowed.",
            Ai::ChatGpt => "Not yet. The overlay has no add-on for ChatGPT so far.",
        }
    }
}

/// None when one of the words is no app.
pub fn list(words: &str) -> Option<Vec<Ai>> { words.split(',').map(Ai::of).collect() }

/// One line to tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row { pub ai: Ai, pub words: &'static str, pub can: bool, pub is_on: bool }

pub fn rows(p: &Places, ready: &[Ai]) -> Vec<Row> {
    ALL.map(|ai| {
        if !ready.contains(&ai) { return Row { ai, words: ai.not_yet(), can: false, is_on: false }; }
        let (can, is_on, words) = match ai {
            Ai::Claude if find::claude_code(p).is_some() => (true, true, "Shows your limits and chats, and sends the prompts you click."),
            Ai::Claude => (false, false, "Not found. Start one chat in the Code tab of the Claude app, then run Install again."),
            // It changes something in another app, so it is only ticked by itself for who connected it before.
            Ai::Antigravity if find::antigravity(p).is_some() => (true, p.antigravity_plugin().join("hooks.json").is_file(), "Shows the chats you use from now on. Adds a small plugin to Antigravity."),
            Ai::Antigravity => (false, false, "Not found on this PC."),
            Ai::ChatGpt => (false, false, ai.not_yet()),
        };
        Row { ai, words, can, is_on }
    }).into()
}
