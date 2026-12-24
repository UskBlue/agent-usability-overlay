//! How the overlay starts, ends, and gets over mistakes.
use crate::{back, files::{self, EXE, FRESH, LAST_ERROR, OLD, STARTS, PROGRAM}, system::Turn, System};
use overlay_model::{time::{Ms, MINUTE}, Trouble};
use std::{collections::VecDeque, fs, path::{Path, PathBuf}, time::Duration};

/// How the program was asked to start.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Start {
    #[default] Usual,
    /// Draws the chats of now to a picture, and ends.
    Picture(PathBuf),
    /// The same with made-up chats.
    Sample(PathBuf),
    /// Sits with another program than Claude.
    With(String),
    /// Right after an update: the id of the old one.
    After(String),
    /// Opens each panel by itself, one after the other.
    Try,
    /// Shows nothing: starts the overlay once this program starts.
    Wait(String),
}
impl Start {
    /// `args`: without the program itself. Anything else is a usual start.
    pub fn of(args: &[String]) -> Start {
        match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["--picture", to] => Start::Picture(to.into()), ["--sample", to] => Start::Sample(to.into()),
            ["--with", name] => Start::With(name.into()), ["--after", id] => Start::After(id.into()),
            ["--wait", name] => Start::Wait(name.into()), ["--try"] => Start::Try, _ => Start::Usual,
        }
    }
}

/// The C# version uses the same name, so the two never run at once.
const ONE: &str = "ClaudeUsageBar";
/// None when another overlay runs: then this one ends. A short wait, as the one before may be closing just now, when Claude is closed and opened again.
pub fn only_one(s: &dyn System) -> Option<Turn> { s.take_turn(ONE, Duration::from_secs(5)) }

/// The new version waits here for the old one to end. The old program goes once this one stands: see `stands`.
pub fn after(s: &dyn System, id: &str) { if let Ok(id) = id.parse::<u32>() { if id != 0 { s.wait_for(id, Duration::from_secs(15)); } } }
/// Starts the program that is in the app folder now, which waits for this one to end. It sits with the same app as this one.
pub fn start_new(s: &dyn System, app: &Path) -> Result<(), Trouble> { s.start(&app.join(EXE), &args_for_new(&std::env::args().skip(1).collect::<Vec<_>>()), app).map(drop) }
fn args_for_new(mine: &[String]) -> String {
    let with = mine.iter().position(|a| a == "--with").and_then(|at| mine.get(at + 1)).filter(|n| !n.contains('"') && !n.ends_with('\\')).map_or(String::new(), |n| format!("--with \"{n}\" "));
    format!("{with}--after {}", std::process::id())
}
#[cfg(test)]
#[test]
fn the_new_one_sits_with_the_same_app() {
    let id = std::process::id();
    assert_eq!(args_for_new(&["--with".into(), "Antigravity".into(), "--after".into(), "5".into()]), format!("--with \"Antigravity\" --after {id}"));
    assert_eq!((args_for_new(&[]), args_for_new(&["--with".into()])), (format!("--after {id}"), format!("--after {id}")));
}
/// After an update. When the new program can't start, the old one is put back, and these are the words to show. None: end now.
pub fn hand_over(s: &dyn System, app: &Path) -> Option<&'static str> {
    if start_new(s, app).is_ok() { None } else if files::put_back(s, app) { Some("Didn't work") } else { Some("Close and open me") }
}

/// Call this once `only_one` said yes. When the last two starts of a new version did not stand, the one from before is put back:
/// then this is true, and the caller calls `start_new` and ends.
pub fn begin(s: &dyn System, app: &Path) -> bool {
    let file = app.join(STARTS);
    let fell: u32 = fs::read_to_string(&file).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    if fell >= 2 && (files::put_back(s, app) || !back::has_worked(app) && back::put_first_back(s, app).is_ok()) { let _ = s.delete(&file); return true; }
    let _ = s.write(&file, (fell.min(1000) + 1).to_string().as_bytes());
    false
}
/// Call this 20 seconds after the start: this version works, so the old program can go.
pub fn stands(s: &dyn System, app: &Path) {
    for name in [STARTS, OLD, FRESH] { let _ = s.delete(&app.join(name)); }
    back::works(s, app);
    // The rest of a C# version that brought itself up to this one.
    for name in &PROGRAM[1..] { if app.join(name).is_file() { let _ = s.delete(&app.join(name)); } }
    // An update by itself does not run Install, so the link in the Start menu gets the new name here.
    let (before, now) = (s.places().menu_link_before(), s.places().menu_link());
    if before.is_file() { let _ = if now.is_file() { s.delete(&before) } else { s.rename(&before, &now) }; }
}
/// Call this at a normal end, so a quick one is not taken for a crash.
pub fn ended(s: &dyn System, app: &Path) { let _ = s.delete(&app.join(STARTS)); }

/// One mistake must not take all the buttons away. It is written down, and only many in a row end it.
#[derive(Debug, Default)]
pub struct Mistakes(VecDeque<Ms>);
impl Mistakes {
    /// False when the overlay should end: this is the 20th within a minute.
    pub fn heard(&mut self, s: &dyn System, app: &Path, now: Ms, words: &str) -> bool {
        self.0.push_back(now);
        while self.0.front().is_some_and(|t| *t < now - MINUTE) { self.0.pop_front(); }
        let _ = s.write(&app.join(LAST_ERROR), format!("{}\r\n{words}", s.local_time()).as_bytes());
        self.0.len() < 20
    }
}

/// Whether the app itself runs, also without a window. Claude Code's own program has the same name as the Claude app and does not count.
#[derive(Debug, Default)]
pub struct Seen(Option<(String, u32, PathBuf)>);
impl Seen {
    /// `name`: without ".exe", such as claude or Antigravity.
    pub fn is_on(&mut self, s: &dyn System, name: &str) -> bool {
        // Going through all programs takes long: only once the one that was seen has ended.
        if self.0.as_ref().is_some_and(|(n, id, path)| n == name && s.program(*id).as_ref() == Some(path)) { return true; }
        self.0 = s.programs(name).into_iter().find(|p| is_app(&p.path)).map(|p| (name.into(), p.id, p.path));
        self.0.is_some()
    }
}
pub fn is_app(program: &Path) -> bool {
    let path = program.to_string_lossy().to_lowercase();
    !path.is_empty() && !["claude-code", "claudecode", "\\.local\\bin\\", "/.local/bin/"].iter().any(|part| path.contains(part))
}

/// The overlay closes with its app. Asked every 3 seconds, from 20 seconds after the start.
#[derive(Debug, Default)]
pub struct Leaving(u32);
impl Leaving {
    /// Two looks in a row, as Claude is away for a moment when it updates itself.
    pub fn is_alone(&mut self, is_app_on: bool) -> bool { self.0 = if is_app_on { 0 } else { self.0.saturating_add(1) }; self.0 >= 2 }
}

/// What the overlay is in the middle of.
#[derive(Debug, Clone, Copy, Default)]
pub struct Doing {
    pub is_saving: bool, pub is_making_new: bool, pub is_syncing: bool, pub is_sending: bool,
    /// The new version is in place, so what Sync says is no writing any more.
    pub is_replaced: bool,
    /// The person quits it, or its app has closed.
    pub is_ending: bool,
    /// A menu is open or a button half made, and whether the menu of own buttons is open.
    pub is_in_hand: bool, pub is_own_open: bool,
}
impl Doing {
    /// It may not end now, as a file could be left half written.
    pub fn is_busy(&self) -> bool { self.is_saving || self.is_making_new || self.is_syncing || self.is_sending }
    /// Windows wants to log off or shut down: it waits only while files are really being written.
    pub fn holds_up(&self) -> bool { self.is_saving || self.is_making_new || self.is_syncing && !self.is_replaced }
    /// What to do with a new version that is in place. `waited`: how many seconds in a row this said Wait.
    pub fn restart(&self, waited: u32) -> Restart {
        // A half made button is waited for at most ten minutes.
        if self.is_saving || self.is_making_new || self.is_sending || !self.is_ending && self.is_in_hand && !(waited > 600 && !self.is_own_open) { Restart::Wait }
        else if self.is_ending { Restart::End } else { Restart::StartNew }
    }
}
/// Wait: ask again in a second. End: the new version starts the next time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart { Wait, End, StartNew }

/// For an app whose start Windows does not write down. Looks every few seconds, starts the overlay when the app is there, and waits until it has gone.
/// `goes_on` is asked before each look; the real one always says yes.
pub fn wait_for_app(s: &dyn System, app: &Path, name: &str, mut goes_on: impl FnMut() -> bool) {
    let Some(_one) = s.take_turn(&format!("{ONE}-wait-{name}"), Duration::ZERO) else { return };
    let (mut seen, mut was_on) = (Seen::default(), false);
    while goes_on() {
        let is_on = seen.is_on(s, name);
        // An overlay that already runs makes this one end by itself.
        if is_on && !was_on { let _ = s.start(&app.join(EXE), &format!("--with {name}"), app); }
        was_on = is_on;
        s.pause(Duration::from_secs(5));
    }
}
