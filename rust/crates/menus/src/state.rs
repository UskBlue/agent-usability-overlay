//! What the menus show, as plain data. The app fills it in; nothing here reads a file or the network.
use overlay_model::{time::{Ms, DAY, HOUR, MINUTE}, App};

pub const COUNTS: [&str; 5] = ["10", "25", "50", "75", "100"];
pub const LEVELS: [&str; 3] = ["Quick", "Normal", "Deep"];
/// What the ideas are about, and how that is put to the app.
pub const STYLES: [(&str, &str); 10] = [
    ("Visual", "how it looks: colors, shapes, icons, type"),
    ("Function", "new things it can do"),
    ("Optimization", "making it faster, lighter and cheaper to run"),
    ("Layout", "where things sit, and what is seen first"),
    ("Ease of use", "fewer clicks, clearer words, easier to learn"),
    ("Automation", "things it could do by itself"),
    ("Motion", "animation, transitions and feedback when something happens"),
    ("Reliability", "fewer errors, and safer when something goes wrong"),
    ("Connections", "working together with other apps, files and devices"),
    ("Cleanup", "what to simplify, merge or take away"),
];
/// How the gallery looks at first.
pub const LOOKS: [&str; 3] = ["Wall", "Minimal", "Slide show"];
/// How many helpers a level has, and on which model.
pub const HELPERS: [&str; 5] = ["0", "2", "4", "6", "8"];
pub const MODELS: [&str; 3] = ["Same", "Sonnet", "Haiku"];
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Help { pub count: String, pub model: String }
pub const SIZES: [&str; 3] = ["Short", "Medium", "Long"];
pub const ACTIONS: [&str; 3] = ["Just catch up", "Next step", "Keep going"];
/// Whether a new project goes on GitHub ("" when nothing is said about it), and where its prompt goes: a project of its own, made in the app.
pub const GITHUBS: [&str; 3] = ["Ask me", "Yes", "No"];
pub const STARTS: [&str; 3] = ["New project", "Open chat", "Copy"];
/// This one is the person's own prompt.
pub const OWN: &str = "My own";
/// How much of the 5-hour limit may be used before a schedule waits.
pub const WAITS: [&str; 4] = ["50%", "75%", "90%", "Never"];
/// The ready-made structures of a progress report, and what each is.
pub const TEMPLATES: [(&str, &str); 7] = [
    ("Sorted", "Done, working on now, next, and what needs you"),
    ("Short", "Three sentences at most"),
    ("Checklist", "Every task on a line, with a mark for how it goes"),
    ("Table", "Every task in a row, with its status and what is left"),
    ("Explained", "Told as a story, for when you lost track"),
    ("Needs me", "Only the questions and steps that wait for you"),
    (OWN, "Your own prompt, sent just as you type it"),
];
/// How often a report is asked for: so many of these. The shortest and longest, too.
pub const UNITS: [(&str, Ms); 3] = [("Minutes", MINUTE), ("Hours", HOUR), ("Days", DAY)];
pub const SHORTEST: Ms = MINUTE;
pub const LONGEST: Ms = 30 * DAY;
/// "every 30 minutes", "every hour", "every 2 days"
pub fn every(ms: Ms) -> String {
    let (name, unit) = UNITS.iter().rev().find(|u| ms % u.1 == 0).unwrap_or(&UNITS[0]);
    match ms / unit { 1 => format!("every {}", name.to_lowercase().trim_end_matches('s')), n => format!("every {n} {}", name.to_lowercase()) }
}
/// What can be left out of the title bar, in the order it has there. The three dots always show, or nothing could be brought back.
pub const PARTS: [&str; 9] = ["Sync", "GalleryWalk", "Continue with New", "New project", "Progress report", "Save point", "My overlay buttons", "Logistics", "Usage"];
pub const KEY_ACTIONS: [&str; 11] = ["GalleryWalk", "Continue with New", "Save point", "Sync", "Logistics", "Usage", "My overlay button 1", "My overlay button 2", "My overlay button 3", "New project", "Progress report"];
/// How the list of keys goes: each beside the button it stands beside in the title bar.
pub const KEY_ORDER: [usize; 11] = [0, 1, 9, 10, 2, 3, 4, 5, 6, 7, 8];
pub const FIRST_KEYS: [&str; 11] = ["Ctrl+Alt+G", "Ctrl+Alt+N", "Ctrl+Alt+S", "Ctrl+Alt+Y", "Ctrl+Alt+L", "Ctrl+Alt+U", "Ctrl+Shift+F1", "Ctrl+Shift+F2", "Ctrl+Shift+F3", "Ctrl+Alt+P", "Ctrl+Alt+R"];
/// The icons for the person's own buttons, in Segoe Fluent Icons.
pub const GLYPHS: [&str; 10] = ["\u{E945}", "\u{E82F}", "\u{E8FB}", "\u{E943}", "\u{E90F}", "\u{E721}", "\u{E8A5}", "\u{E790}", "\u{E734}", "\u{E7FC}"];
pub const MOST_IDEAS: u32 = 200;
pub const MOST_OWN: usize = 12;
pub const LONGEST_NAME: usize = 18;
pub const LONGEST_TEXT: usize = 20_000;
pub use overlay_model::HOME;
/// Name, icon and prompt of the buttons that are offered while there are none.
pub const STARTERS: [(&str, &str, &str); 3] = [
    ("Explain", "\u{E82F}", "Explain what you just did in this chat in simple words, and what it means for me. Keep it short."),
    ("Test it", "\u{E8FB}", "Test what you just made for real, the way I would use it. Tell me what works and what doesn't, and don't fix anything yet."),
    ("Clean up", "\u{E790}", "Look for things in this project that are no longer used or are there twice. Show me the list and wait for my OK before you remove anything."),
];

/// What an app can do. What it lacks is not shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub walk: bool,
    pub handoff: bool,
    pub project: bool,
    pub report: bool,
    pub saves: bool,
    pub own: bool,
    pub keys: bool,
    /// The Sync menu, with the overlay's own updates.
    pub sync: bool,
    /// Sync can also get another project into the chat's folder.
    pub projects: bool,
    pub pcs: bool,
    pub logistics: bool,
    pub usage: bool,
}
impl Caps {
    pub const ALL: Caps = Caps { walk: true, handoff: true, project: true, report: true, saves: true, own: true, keys: true, sync: true, projects: true, pcs: true, logistics: true, usage: true };
    pub fn has(&self, part: &str) -> bool {
        match part {
            "Sync" => self.sync,
            "GalleryWalk" => self.walk,
            "Continue with New" => self.handoff,
            "New project" => self.project,
            "Progress report" => self.report,
            "Save point" => self.saves,
            "Logistics" => self.logistics,
            "Usage" => self.usage,
            _ => self.own,
        }
    }
}
impl Default for Caps { fn default() -> Self { Caps::ALL } }

/// A button the person made: its prompt goes to the open chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnButton { pub name: String, pub icon: String, pub text: String }

/// The keys in the order of KEY_ACTIONS; an empty one is off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    pub chosen: [String; 11],
    /// Another app has it already.
    pub taken: [bool; 11],
    /// It types a letter or sign on this keyboard, so it is left alone.
    pub typing: [bool; 11],
}
impl Default for Keys { fn default() -> Self { Keys { chosen: FIRST_KEYS.map(String::from), taken: [false; 11], typing: [false; 11] } } }
impl Keys {
    /// One key has one job: the action that had it before loses it.
    pub fn set(&mut self, at: usize, combo: &str) {
        if at >= self.chosen.len() { return; }
        if !combo.is_empty() { for c in &mut self.chosen { if c == combo { c.clear(); } } }
        self.chosen[at] = combo.into();
    }
    /// "D1" is what Windows calls the 1 key.
    pub fn show(combo: &str) -> String {
        if combo.is_empty() { return "off".into(); }
        let b = combo.as_bytes();
        if b.len() > 1 && b[b.len() - 2] == b'D' && b[b.len() - 1].is_ascii_digit() { format!("{}{}", &combo[..b.len() - 2], &combo[b.len() - 1..]) } else { combo.into() }
    }
}

/// What the person picked, kept between runs by the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    pub count: String,
    pub level: String,
    /// The styles picked. None means random.
    pub picked: Vec<String>,
    pub walk_extra: String,
    pub is_remembering: bool,
    pub look: String,
    /// Only names first; no big words; the project's own colors.
    pub is_short: bool, pub is_plain: bool, pub has_colors: bool,
    /// In the order of LEVELS.
    pub help: [Help; 3],
    pub detail: String,
    pub agents: String,
    pub action: String,
    pub new_extra: String,
    /// The new project: what it is and is called, the person's own prompt (empty for the usual one), whether it goes on GitHub, and where the prompt goes.
    pub idea: String,
    pub project_name: String,
    pub project_prompt: String,
    pub github: String,
    pub start: String,
    /// The progress report: its structure, what is added, and how often it is asked for on a schedule.
    pub report: String,
    pub report_extra: String,
    pub report_own: String,
    /// A turn is left out when the chat did nothing new.
    pub is_skipping: bool,
    /// One of WAITS.
    pub wait_at: String,
    pub often: String,
    pub unit: String,
    /// On a schedule, only what changed is told.
    pub is_new_only: bool,
    pub own: Vec<OwnButton>,
    pub keys: Keys,
    pub hidden: Vec<String>,
    /// Names of PARTS from left to right, with a "|" between the rows of the title bar. Empty: the order they have at first.
    pub order: Vec<String>,
    /// The buttons in the title bar have no names on them.
    pub is_icons: bool,
    /// As it works now. `touched_auto_sync` tells if the person ever chose it: else it isn't saved.
    pub is_auto_sync: bool,
    pub touched_auto_sync: bool,
}
impl Default for Choices {
    fn default() -> Self {
        Choices {
            count: "50".into(), level: "Normal".into(), picked: vec!["Visual".into(), "Function".into()], walk_extra: String::new(), is_remembering: true,
            look: "Wall".into(), is_short: false, is_plain: false, has_colors: false, help: ["0", "0", "4"].map(|n| Help { count: n.into(), model: "Same".into() }),
            detail: "Medium".into(), agents: "Short".into(), action: "Next step".into(), new_extra: String::new(), idea: String::new(), project_name: String::new(), project_prompt: String::new(), github: "Ask me".into(), start: "New project".into(), report: "Sorted".into(), report_extra: String::new(), report_own: String::new(), is_skipping: true, wait_at: "90%".into(), often: "30".into(), unit: "Minutes".into(), is_new_only: true, own: vec![], keys: Keys::default(), hidden: vec![], order: vec![], is_icons: false,
            is_auto_sync: true, touched_auto_sync: false,
        }
    }
}
impl Choices {
    pub fn shows(&self, part: &str) -> bool { !self.hidden.iter().any(|h| h == part) }
    /// Who helps on the level that is chosen.
    pub fn help(&self) -> &Help { &self.help[LEVELS.iter().position(|l| *l == self.level).unwrap_or(1)] }
    pub fn help_mut(&mut self) -> &mut Help { &mut self.help[LEVELS.iter().position(|l| *l == self.level).unwrap_or(1)] }
    pub fn has_usual_count(&self) -> bool { COUNTS.contains(&self.count.as_str()) }
    /// Takes a typed number for the schedule. Anything else changes nothing.
    pub fn set_often(&mut self, text: &str) -> bool {
        let is_good = text.bytes().all(|b| b.is_ascii_digit()) && text.parse::<u32>().is_ok_and(|n| (1..1000).contains(&n));
        if is_good { self.often = text.trim_start_matches('0').into(); }
        is_good
    }
    /// How often the schedule asks, as it was picked, and no shorter or longer than it can be.
    pub fn picked_every(&self) -> Ms { self.often.parse::<Ms>().unwrap_or(30) * UNITS.iter().find(|u| u.0 == self.unit).map_or(MINUTE, |u| u.1) }
    pub fn every(&self) -> Ms { self.picked_every().clamp(SHORTEST, LONGEST) }
    /// Takes a typed number of ideas, at most 200. Anything else changes nothing.
    pub fn set_count(&mut self, text: &str) -> bool {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) { return false; }
        let Ok(n) = text.parse::<u32>() else { return false };
        if n < 1 { return false; }
        self.count = n.min(MOST_IDEAS).to_string();
        true
    }
}

/// The chat the menus are about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Here {
    pub title: String,
    /// Empty when it has none.
    pub folder: String,
    pub can_take_prompts: bool,
    /// These files are in its folder already.
    pub has_agents: bool,
    pub has_claude: bool,
}

/// A chat that is asked for a report again and again. `next` is by the clock on the wall; `waits`: its time has come, but it waits for this.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asks { pub chat: String, pub title: String, pub every: Ms, pub next: Ms, pub waits: String, pub is_here: bool, /** A scheduled task of Claude, made by version 29 in the main chat of a project. `chat` is the project. */ pub is_by_claude: bool }

/// A chat's to-do list, which the overlay keeps. `is_coming`: Claude was asked for the whole list and it is not there yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Todo { pub chat: String, pub tasks: Vec<Task>, pub is_coming: bool }
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Task { pub number: u32, pub name: String, pub is_done: bool }
impl Todo { pub fn left(&self) -> usize { self.tasks.iter().filter(|t| !t.is_done).count() } }

/// What the person can say of an old idea, and how that is put to the app.
pub const MARKS: [(&str, &str); 3] = [("Picked", "picked"), ("Built", "built"), ("Not for me", "no")];
/// `mark` is the second word of one of MARKS, or "".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Idea { pub walk: String, pub name: String, pub what: String, pub page: String, pub number: i64, pub mark: String }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavePoint {
    pub file: String,
    pub label: String,
    /// When, by the clock on the wall here: UTC plus the offset of that day.
    pub local: Ms,
}

/// A part of another project that can be taken or left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part { pub key: String, pub files: usize, pub is_taken: bool, pub is_new: bool, pub names: Vec<String> }
impl Part {
    fn claude_name(&self) -> Option<&'static str> {
        Some(match self.key.to_lowercase().as_str() {
            ".claude/skills" => "Claude skills",
            ".claude/agents" => "Claude agents",
            ".claude/commands" => "Claude commands",
            "claude.md" => "Instructions for Claude",
            ".claude" => "Other Claude files",
            _ => return None,
        })
    }
    pub fn is_for_claude(&self) -> bool { self.claude_name().is_some() }
    pub fn name(&self) -> &str { self.claude_name().unwrap_or(if self.key.is_empty() { "Files in the top folder" } else { self.key.trim_end_matches('/') }) }
}

/// The parts to choose from, before anything is taken. For that folder and link only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice { pub folder: String, pub url: String, pub parts: Vec<Part> }

/// How the last Sync of a folder went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Synced {
    /// None: no chat was open.
    pub folder: Option<String>,
    pub words: String,
    /// The person's own version differs from GitHub's.
    pub kept: Vec<String>,
    pub unsafes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pc { pub id: u64, pub address: String, pub name: String, /// Reached in the last two minutes.
    pub is_near: bool }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pcs {
    /// This PC, and its addresses.
    pub name: String,
    pub here: String,
    /// In groups of five, or empty when there is none.
    pub code: String,
    pub all: Vec<Pc>,
    pub is_tailscale_on: bool,
    /// The PCs that Tailscale found.
    pub found: Vec<String>,
}

/// A project that has a way to its main chat without typing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Linked { pub project: String, pub name: String }
/// The project that is being given one, and how far that is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Linking { pub name: String, pub is_asked: bool, pub has_url: bool, pub has_token: bool }

/// What the app knows, read anew each time a menu is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub app: App,
    pub caps: Caps,
    pub here: Option<Here>,
    pub past: Vec<Idea>,
    /// About what a walk would take; "" while there is nothing to go by.
    pub guess: String,
    /// Picks from a gallery that the chat did not take yet.
    pub has_picks: bool,
    pub saves: Vec<SavePoint>,
    /// The chats that are asked for a report by themselves.
    pub asks: Vec<Asks>,
    /// The to-do list of the open chat; None when it was never asked for.
    pub todo: Option<Todo>,
    /// The clock on the wall now, as in SavePoint.
    pub local_now: Ms,
    /// The GitHub link of the open chat's folder; empty when it has none.
    pub link: String,
    /// The names of what is left out of it; None when the person was not asked yet.
    pub left_out: Option<Vec<String>>,
    pub pcs: Pcs,
    pub linked: Vec<Linked>,
    pub linking: Option<Linking>,
    /// GitHub has a newer version of the overlay.
    pub has_new: bool,
    /// The version that is running.
    pub version: u32,
}
impl Facts {
    /// None when there is no chat, or it has no folder.
    pub fn folder(&self) -> Option<&str> { self.here.as_ref().map(|h| h.folder.as_str()).filter(|f| !f.is_empty()) }
    /// "Open a Code chat first": only Claude calls them Code chats.
    pub fn a_chat(&self) -> &'static str { if self.app == App::Claude { "a Code chat" } else { "a chat" } }
}

/// The last name in a path, of Windows or Linux.
pub fn last_name(path: &str) -> &str { let p = path.trim_end_matches(['\\', '/']); p.rsplit(['\\', '/']).next().unwrap_or(p) }

/// Owner, project and branch out of a GitHub link; None when it is not one.
pub fn parse_link(url: &str) -> Option<[String; 3]> {
    fn cut<'a>(s: &'a str, start: &str) -> Option<&'a str> { s.get(..start.len()).filter(|p| p.eq_ignore_ascii_case(start)).map(|_| &s[start.len()..]) }
    let s = url.trim();
    let s = cut(s, "https://").or_else(|| cut(s, "http://")).unwrap_or(s);
    let s = cut(cut(s, "www.").unwrap_or(s), "github.com/")?;
    let s = &s[..s.find(['?', '#']).unwrap_or(s.len())];
    let s = s.strip_suffix('/').unwrap_or(s);
    let (owner, rest) = s.split_once('/')?;
    let (name, branch) = match rest.split_once('/') {
        None => (rest, None),
        Some((n, more)) => (n, Some(cut(more, "tree/")?)),
    };
    let name = if name.len() > 4 && name.is_char_boundary(name.len() - 4) && name[name.len() - 4..].eq_ignore_ascii_case(".git") { &name[..name.len() - 4] } else { name };
    let good = |s: &str, more: &str, most: usize| !s.is_empty() && s.chars().count() <= most && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    if !good(owner, "-", 39) || !good(name, "._-", 100) || name.trim_matches('.').is_empty() { return None; }
    let branch = match branch {
        None => "HEAD".to_string(),
        Some(b) => {
            if b.is_empty() || b.chars().count() > 200 || !b.chars().all(|c| c.is_alphanumeric() || "_./@+()%-".contains(c)) { return None; }
            let b = unescape(b);
            if b.contains("..") || b.chars().any(|c| c < '!' || "\\?*:[~^".contains(c)) { return None; }
            b
        }
    };
    Some([owner.into(), name.into(), branch])
}
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = |at: usize| b.get(at).and_then(|c| (*c as char).to_digit(16));
        if let (b'%', Some(h), Some(l)) = (b[i], hex(i + 1), hex(i + 2)) { out.push((h * 16 + l) as u8); i += 3; } else { out.push(b[i]); i += 1; }
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// True for the link of the overlay itself, which never lands in a chat's folder.
pub fn is_home(url: &str) -> bool { parse_link(url).is_some_and(|l| std::iter::once(&HOME).chain(overlay_model::HOMES_BEFORE).filter_map(|h| parse_link(h)).any(|h| l.join("/").eq_ignore_ascii_case(&h.join("/")))) }

/// Only codes as the overlay makes them are taken: a short one of the person's own could be guessed.
pub fn is_code(typed: &str) -> bool {
    let c: Vec<char> = typed.chars().filter(|c| !c.is_whitespace() && *c != '-').flat_map(char::to_uppercase).collect();
    c.len() == 20 && c.iter().all(|l| "ABCDEFGHJKMNPQRSTUVWXYZ23456789".contains(*l))
}
