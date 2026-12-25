//! What every part of the overlay shares: chats, limits, prices and times. No part of it reads files or draws.
mod cap;
pub mod json;
pub mod price;
pub mod time;
mod snapshot;
pub use cap::*;
pub use price::Price;
pub use snapshot::*;
use std::fmt;

/// Something that went wrong, in words for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble(pub String);
impl Trouble { pub fn new(words: impl Into<String>) -> Self { Trouble(words.into()) } }
impl fmt::Display for Trouble { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(&self.0) } }
impl std::error::Error for Trouble {}

/// The apps the overlay can sit on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum App { #[default] Claude, Antigravity }
impl App { pub fn name(self) -> &'static str { match self { App::Claude => "Claude", App::Antigravity => "Antigravity" } } }

/// Reads the chats and limits of one app. Called every few seconds on one background thread, so a call with nothing new must be cheap.
pub trait Provider: Send {
    fn app(&self) -> App;
    /// `others`: the lists other PCs sent, already merged (see the net crate). Providers without that ignore them.
    fn read(&mut self, others: &[serde_json::Value]) -> Snapshot;
}

/// 950, 12k, 3.4M. Halves go to the even number, as in the C# version.
pub fn tokens(n: i64) -> String {
    if n < 1000 { n.to_string() } else if n < 999_500 { format!("{}k", (n as f64 / 1000.0).round_ties_even()) } else { format!("{:.1}M", (n as f64 / 100_000.0).round() / 10.0) }
}

/// What a new project is told, until the person writes their own. The choices of the menu are never in it: they are added when it is sent.
pub const PROJECT_PROMPT: &str = "Start this project with me, and keep the work sorted from day one.

- If I don't say below what I want to make, ask me that first.
- Each task gets its own thread, named after the task in a few words, so I can see what is being worked on. If you can't start threads, tell me when to open a new chat and what to name it, and list the tasks in TASKS.md: to do, doing, done.
- Test each new feature before you call it done.
- If the folder you work in holds something else already, ask me where this project goes.
- Keep these rules in the project's instructions. If you can't change those, write them in AGENTS.md, with the line `@AGENTS.md` in CLAUDE.md, so new chats follow them too.

Set this up, show me the tasks, then start on the first.";

/// Words on one line: line ends and runs of spaces become one space.
pub fn one_line(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

/// The name and address of this project. Another name: change them here, and keep the old address below, as people may still have it saved.
pub const NAME: &str = "Agent Usability Overlay";
pub const HOME: &str = "https://github.com/UskBlue/agent-usability-overlay";
/// Where people send in ideas and problems.
pub const ISSUES: &str = "https://github.com/UskBlue/agent-usability-overlay/issues";
/// Its addresses under earlier names. GitHub sends these on.
pub const HOMES_BEFORE: &[&str] = &["https://github.com/UskBlue/claude-usability-overlay"];
