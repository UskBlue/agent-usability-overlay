//! Reads the chats of Google Antigravity that its own hooks told of, with their tokens from the transcripts those hooks named.
//! The limits come from Antigravity's own command for them. Nothing here uses the app's key or its local server: see docs/ANTIGRAVITY.md.
//! In its folder only the plugin is ever written, when the person asks for it. See PARITY.md for what this can't tell.
mod limits;
mod notes;
mod pace;
mod transcript;
pub mod usage;
pub use limits::GroupLimit;
pub use notes::Note;
pub use transcript::{INPUT_HAS_CACHED, WEIGHT_CACHED, WEIGHT_FRESH, WEIGHT_OUTPUT};

use overlay_model::{time::{self, Ms, DAY, HOUR, MINUTE}, App, Chat, FileUse, LimitsNeed, Provider, Snapshot};
use pace::Pace;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::mpsc::{channel, Receiver}, thread, time::SystemTime};
use transcript::Tally;

/// How often the limits are asked for while chats are used, and while none is.
const LIMITS_EVERY: Ms = 5 * MINUTE;
const LIMITS_QUIET: Ms = 30 * MINUTE;
/// The soonest they are asked for again, after a chat ended its turn.
const LIMITS_SOONEST: Ms = MINUTE;
/// After the command failed, the wait doubles up to this.
const LIMITS_LONGEST: Ms = HOUR;
/// So long a chat can work without a sign of it.
const SILENT: Ms = 15 * MINUTE;
/// So long after a hook its chat's transcript is surely written.
const SETTLED: Ms = 5000;
const PALETTE: [&str; 8] = ["#4C8DF6", "#E8833A", "#3FAF6C", "#A074E8", "#E0609B", "#2BA8A8", "#D1A12A", "#E05A4F"];

/// A chat as its hooks told of it.
struct Told { folder: String, /// The chat it was started for by an agent, or empty.
    parent: String, is_running: bool, at: Ms }
struct Saved { path: PathBuf, size: u64, stamp: SystemTime, made: SystemTime }
#[derive(Default)]
struct Sums { last_at: Ms, tokens: i64, window: i64, total: i64, cost: f64, asked: i64, asked_cost: f64 }

pub struct AntigravityReader {
    gemini: PathBuf,
    /// Where the hooks' notes are.
    notes: PathBuf,
    /// What was last told of a chat, and when its transcript was looked at.
    looked: HashMap<String, (Ms, Ms)>,
    tallies: HashMap<String, Tally>,
    saved: BTreeMap<String, Saved>,
    chats: HashMap<String, Told>,
    groups: Vec<GroupLimit>,
    pace: Pace,
    /// Finds Antigravity's command. Looked for again each time, as it can be installed later.
    find: Box<dyn Fn() -> Option<PathBuf> + Send>,
    /// The answer that is being waited for: None in it when the command failed.
    asking: Option<Receiver<Option<Vec<GroupLimit>>>>,
    asked_at: Ms,
    fails: u32,
    need: LimitsNeed,
}

/// ~/.gemini
pub fn default_home() -> PathBuf { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default().join(".gemini") }

impl AntigravityReader {
    /// `notes`: the overlay's own folder with what the hooks told. `find`: where Antigravity's command is, such as `usage::find`.
    pub fn new(gemini_home: impl Into<PathBuf>, notes: impl Into<PathBuf>, find: impl Fn() -> Option<PathBuf> + Send + 'static) -> Self {
        AntigravityReader { gemini: gemini_home.into(), notes: notes.into(), looked: HashMap::new(), tallies: HashMap::new(), saved: BTreeMap::new(), chats: HashMap::new(), groups: Vec::new(), pace: Pace::default(),
            find: Box::new(find), asking: None, asked_at: 0, fails: 0, need: LimitsNeed::Wait }
    }
    /// Keeps the last limits and their pace in a file of the overlay's own, for the next start. Without this they are only in memory.
    pub fn remember_in(mut self, file: impl Into<PathBuf>) -> Self { self.pace = Pace::load(file.into()); self }
    /// Each group of models with its limits, as they last came. The snapshot has the fullest first.
    pub fn groups(&self) -> &[GroupLimit] { &self.groups }

    /// Asks Antigravity's command on a thread of its own, as that takes some seconds. The answer is there for a later read.
    fn ask_limits(&mut self, now: Ms) {
        if let Some(asking) = &self.asking {
            let answer = match asking.try_recv() { Ok(a) => a, Err(std::sync::mpsc::TryRecvError::Empty) => return, Err(_) => None };
            self.asking = None;
            match answer {
                None => { self.fails += 1; self.need = LimitsNeed::Answer; }
                Some(groups) => {
                    (self.fails, self.need) = (0, LimitsNeed::None);
                    self.pace.note(limits::shown(&groups), now);
                    self.groups = groups;
                }
            }
        }
        // The clock can have been set back.
        let since = if self.asked_at > now { Ms::MAX } else { now - self.asked_at };
        let last = self.chats.values().map(|c| c.at).max().unwrap_or(0);
        let every = if self.fails > 0 { (LIMITS_SOONEST << self.fails.min(10)).min(LIMITS_LONGEST) }
            else if self.chats.values().any(|c| !c.is_running && c.at > self.asked_at) { LIMITS_SOONEST }
            else if now - last < LIMITS_QUIET { LIMITS_EVERY } else { LIMITS_QUIET };
        if since < every { return; }
        let Some(program) = (self.find)() else { self.need = LimitsNeed::Program; return };
        if self.need == LimitsNeed::Program { self.need = LimitsNeed::Wait; }
        self.asked_at = now;
        let (tell, asking) = channel();
        let folder = self.notes.parent().map(Path::to_path_buf).unwrap_or_default();
        let is_on = thread::Builder::new().name("antigravity".into()).spawn(move || { let _ = tell.send(usage::ask(&program, &folder, usage::LONGEST).and_then(|a| limits::groups(&a))); }).is_ok();
        self.asking = is_on.then_some(asking);
    }

    /// Since when the hooks tell of chats: what was used before that is not known.
    fn connected_at(&self) -> Option<Ms> {
        let m = fs::metadata(hook_folder(&self.gemini).join("hooks.json")).ok()?;
        m.created().or_else(|_| m.modified()).ok().map(time::of)
    }

    /// The chats the hooks told of. A transcript is only looked at after a hook told something new of its chat, and once more a moment later,
    /// as its last lines may come after that. One that crashed never says that it ended, so it does not count as working for long.
    fn look_notes(&mut self, now: Ms) {
        self.chats.clear();
        for n in notes::all(&self.notes) {
            if !self.looked.get(&n.id).is_some_and(|(told, at)| *told == n.at && *at >= n.at + SETTLED) {
                self.looked.insert(n.id.clone(), (n.at, now));
                let saved = fs::metadata(&n.transcript).ok().and_then(|m| { let stamp = m.modified().ok()?; Some(Saved { size: m.len(), stamp, made: m.created().unwrap_or(stamp), path: n.transcript.clone() }) });
                match saved { Some(s) => { self.saved.insert(n.id.clone(), s); } None => { self.saved.remove(&n.id); } }
            }
            let parent = if n.root == n.id { String::new() } else { n.root };
            self.chats.insert(n.id, Told { folder: n.workspace.unwrap_or_default(), parent, is_running: n.is_running && now - n.at < SILENT, at: n.at });
        }
        self.looked.retain(|id, _| self.chats.contains_key(id));
        self.saved.retain(|id, _| self.chats.contains_key(id));
        self.tallies.retain(|id, _| self.saved.contains_key(id));
    }

    /// The chat that agents started this one for, or itself.
    fn root(&self, id: &str) -> String {
        let mut at = id;
        for _ in 0..20 { match self.chats.get(at) { Some(c) if !c.parent.is_empty() => at = &c.parent, _ => break } }
        at.to_string()
    }
}

/// The plugin that tells the overlay of each chat, and lets one be stopped at its max. Its hooks run the overlay's own program.
pub fn hook_folder(gemini: &Path) -> PathBuf { gemini.join("config").join("plugins").join("usability-overlay") }
fn has_hook(gemini: &Path) -> bool { hook_folder(gemini).join("hooks.json").is_file() }
/// Its two files. `program` is the overlay's own.
pub fn hook_files(program: &Path) -> [(&'static str, String); 2] {
    let run = json!([{ "type": "command", "command": format!("\"{}\" --antigravity-hook", program.display()), "timeout": 5 }]);
    [("plugin.json", json!({ "name": "usability-overlay", "version": "0.2.0", "description": "Shows your chats in the Agent Usability Overlay, and stops a chat at the max you set for it there" }).to_string()),
     ("hooks.json", json!({ "usability-overlay": { "SessionStart": run, "PreInvocation": run, "Stop": run } }).to_string())]
}
/// Puts the plugin in place, or a newer one over it. Only when the person asked for it. Fails when Antigravity was never on this PC.
pub fn connect(gemini: &Path, program: &Path) -> std::io::Result<()> {
    if !gemini.is_dir() { return Err(std::io::ErrorKind::NotFound.into()); }
    let to = hook_folder(gemini);
    fs::create_dir_all(&to)?;
    for (name, words) in hook_files(program) { if fs::read_to_string(to.join(name)).ok().as_ref() != Some(&words) { fs::write(to.join(name), words)?; } }
    Ok(())
}
/// Takes away what `connect` put there, and nothing else. Fine when it is not there.
pub fn disconnect(gemini: &Path) -> std::io::Result<()> {
    let at = hook_folder(gemini);
    for name in ["hooks.json", "plugin.json"] { match fs::remove_file(at.join(name)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} } }
    let _ = fs::remove_dir(at);
    Ok(())
}
pub fn is_connected(gemini: &Path) -> bool { has_hook(gemini) }
/// What the hook does with what Antigravity tells it: keeps a note for the overlay.
pub fn hear(asked: &str, notes: &Path, now: Ms) { if let Some(n) = Note::of(asked, now) { let _ = n.save(notes); } }

fn last_part(path: &str) -> &str { path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("") }

/// The same colors for the same ids as in the C# version.
fn colors(chats: &mut [Chat]) {
    let mut order: Vec<usize> = (0..chats.len()).collect();
    order.sort_by(|a, b| chats[*a].id.cmp(&chats[*b].id));
    let mut taken = HashSet::new();
    for i in order {
        let mut at = chats[i].id.encode_utf16().fold(0usize, |at, c| (at * 31 + c as usize) % 9973) % PALETTE.len();
        if taken.len() < PALETTE.len() { while taken.contains(&at) { at = (at + 1) % PALETTE.len(); } }
        taken.insert(at);
        chats[i].color = PALETTE[at].into();
    }
}

/// Throwaway files and the app's own notes are not the person's.
fn is_own(path: &str) -> bool {
    let p = path.replace('\\', "/").to_lowercase();
    p.contains("/appdata/local/temp/") || p.starts_with("/tmp/") || p.contains("/.gemini/") || p.starts_with("//")
}

/// Two projects with one name get the folder they are in behind it.
fn tell_apart(chats: &mut [Chat]) {
    let mut ids: HashMap<String, HashSet<String>> = HashMap::new();
    for c in chats.iter() { if let (Some(p), Some(id)) = (&c.project, &c.project_id) { if !p.is_empty() { ids.entry(p.to_lowercase()).or_default().insert(id.clone()); } } }
    for c in chats {
        let Some(p) = c.project.as_mut().filter(|p| ids.get(&p.to_lowercase()).is_some_and(|i| i.len() > 1)) else { continue };
        let above = c.folder.as_deref().and_then(|f| f.trim_end_matches(['/', '\\']).rsplit_once(['/', '\\'])).map(|f| last_part(f.0)).unwrap_or("");
        if !above.is_empty() { p.push_str(&format!(" ({above})")); }
    }
}

impl Provider for AntigravityReader {
    fn app(&self) -> App { App::Antigravity }

    fn read(&mut self, _others: &[Value]) -> Snapshot {
        let now = time::now();
        let since = now - DAY;
        let connected_at = self.connected_at();
        self.look_notes(now);
        // Only for who connected Antigravity.
        if connected_at.is_some() { self.ask_limits(now); }

        let mut shot = Snapshot::default();
        shot.app = App::Antigravity;
        let can_stop = connected_at.is_some();
        shot.needs_plugin = !can_stop;
        shot.limits_need = self.need;
        (shot.limits, shot.limits_at, shot.full_at) = (self.pace.limits.clone(), self.pace.limits_at, self.pace.full_at(now));
        let five = shot.five().cloned();
        let resets = five.as_ref().and_then(|l| l.resets_at);
        // Past the time it resets, a new window has begun.
        let used = five.as_ref().filter(|_| resets.is_some_and(|r| r > now)).map(|l| l.percent);
        let window = match resets { Some(r) if r > now => r - 5 * HOUR, Some(r) => r.max(now - 5 * HOUR), None => now - 5 * HOUR };
        // A chat and those its agents started, itself first. A copy holds the same replies again; they count for the oldest file.
        let mut groups: HashMap<String, Vec<String>> = HashMap::new();
        for id in self.saved.keys() { groups.entry(self.root(id)).or_default().push(id.clone()); }
        let is_new = |s: &Saved| time::of(s.stamp) >= since;
        let mut groups: Vec<(SystemTime, String, Vec<String>)> = groups.into_iter().filter(|(_, parts)| parts.iter().any(|p| is_new(&self.saved[p])))
            .map(|(root, mut parts)| { parts.sort_by_key(|p| (*p != root, p.clone())); (self.saved[&parts[0]].made, root, parts) }).collect();
        groups.sort();

        // The limit was used by chats that nobody told of, so how much of it is whose can't be said until it resets.
        let begins = if five.is_some() { Some(window) } else { shot.limits.iter().find(|l| l.kind == "seven_day").and_then(|l| l.resets_at).map(|r| r - 7 * DAY) };
        shot.is_partial = begins.is_some_and(|b| connected_at.is_none_or(|c| c > b));
        let used = used.filter(|_| !shot.is_partial);

        // Without a 5-hour limit a max counts from the weekly one, and then all chats of the week count, also those that rest since.
        let week = if five.is_none() { shot.limits.iter().find(|l| l.kind == "seven_day").and_then(|l| l.resets_at).filter(|r| *r > now).map(|r| r - 7 * DAY) } else { None };
        let mut week_costs: HashMap<String, (f64, i64)> = HashMap::new();
        if let Some(week) = week {
            let mut all: Vec<(SystemTime, String)> = self.saved.iter().filter(|(_, s)| time::of(s.stamp) >= week).map(|(id, s)| (s.made, id.clone())).collect();
            all.sort();
            let mut seen = HashSet::new();
            for (_, id) in all {
                let s = &self.saved[&id];
                let t = self.tallies.entry(id.clone()).or_default();
                let _ = t.follow(&s.path, s.size, Some(s.stamp));
                let new = t.replies.values().filter(|r| r.at >= week && seen.insert(r.print)).fold((0.0, 0), |n, r| (n.0 + r.cost, n.1 + r.tokens));
                let sum = week_costs.entry(self.root(&id)).or_default();
                *sum = (sum.0 + new.0, sum.1 + new.1);
            }
            shot.week_cost = week_costs.values().map(|w| w.0).sum();
        }
        let helpers: HashMap<String, Vec<String>> = groups.iter().map(|(_, root, parts)| (root.clone(), parts.iter().filter(|p| *p != root).cloned().collect())).collect();

        let mut counted = HashSet::new();
        let mut asks: HashMap<String, (Ms, Sums, String)> = HashMap::new();
        let mut files: HashMap<String, FileUse> = HashMap::new();
        for (_, root, parts) in &groups {
            for id in parts {
                let s = &self.saved[id];
                // One that can't be read now keeps its last count.
                let _ = self.tallies.entry(id.clone()).or_default().follow(&s.path, s.size, Some(s.stamp));
            }
            let first = if parts[0] == *root { self.tallies.get(root) } else { None };
            let asked = first.map_or(0, |t| t.asked_at);
            let (mut sum, mut own) = (Sums::default(), HashSet::new());
            for r in parts.iter().filter_map(|p| self.tallies.get(p)).flat_map(|t| t.replies.values()) {
                if own.insert(r.print) { sum.total += r.tokens; }
                if r.at < since { continue; }
                sum.last_at = sum.last_at.max(r.at);
                if !counted.insert(r.print) { continue; }
                sum.tokens += r.tokens;
                if r.at >= window { sum.window += r.tokens; sum.cost += r.cost; }
                if asked > 0 && r.at >= asked { sum.asked += r.tokens; sum.asked_cost += r.cost; }
            }
            if sum.last_at == 0 { continue; }
            for (path, change) in parts.iter().filter_map(|p| self.tallies.get(p)).flat_map(|t| &t.files).filter(|f| f.1.at >= since) {
                if is_own(path) { continue; }
                let key = if cfg!(windows) { path.to_lowercase() } else { path.clone() };
                if !files.contains_key(&key) {
                    if !Path::new(path).is_file() { continue; }
                    files.insert(key.clone(), FileUse { path: path.clone(), ..Default::default() });
                }
                let file = files.get_mut(&key).unwrap();
                file.at = file.at.max(change.at);
                // The transcript does not say whether a file is new, so its own date does. The row's time has no parts of a second.
                file.is_made |= change.written_at.is_some_and(|w| fs::metadata(path).and_then(|m| m.created()).is_ok_and(|c| time::of(c) >= w - 5000));
                if !file.chats.contains(root) { file.chats.push(root.clone()); }
            }
            let own_title = first.map(|t| t.title.as_str()).unwrap_or("");
            let title = if own_title.is_empty() { "Untitled chat" } else { own_title };
            shot.chats.push(Chat { app: App::Antigravity, id: root.clone(), app_id: Some(root.clone()), title: title.into(), last_at: sum.last_at, tokens: sum.tokens, window_tokens: sum.window, total_tokens: sum.total, window_cost: sum.cost,
                saved_at: parts.first().filter(|p| *p == root).map(|p| self.saved[p].path.clone()), ..Default::default() });
            asks.insert(root.clone(), (asked, sum, first.map(|t| t.doing.clone()).unwrap_or_default()));
        }

        // At work before its first reply is saved.
        for (id, _) in self.chats.iter().filter(|(id, c)| c.is_running && c.parent.is_empty() && !asks.contains_key(*id)) {
            shot.chats.push(Chat { app: App::Antigravity, id: id.clone(), app_id: Some(id.clone()), title: "New chat".into(), last_at: now, saved_at: self.saved.get(id).map(|s| s.path.clone()), ..Default::default() });
        }
        let total: f64 = shot.chats.iter().map(|c| c.window_cost).sum();
        for i in 0..shot.chats.len() {
            let chat = &mut shot.chats[i];
            let known = self.chats.get(&chat.id);
            if let Some(c) = known {
                chat.project = Some(last_part(&c.folder).into());
                if !c.folder.is_empty() { (chat.project_id, chat.folder) = (Some(c.folder.clone()), Some(c.folder.clone())); }
            }
            // An estimate: the used part of the limit, split by what the tokens weigh.
            chat.percent = used.map(|u| if total == 0.0 { 0 } else { (u * chat.window_cost / total).round_ties_even() as i32 });
            chat.can_stop = can_stop;
            (chat.week_cost, chat.week_tokens) = week_costs.get(&chat.id).copied().unwrap_or_default();
            chat.helpers = helpers.get(&chat.id).cloned().unwrap_or_default();
            chat.is_busy = known.is_some_and(|k| k.is_running);
            let ask = asks.get(&chat.id);
            if chat.is_busy {
                chat.doing.push(ask.map(|a| a.2.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| "Thinking or writing".into()));
            } else if let Some((at, sum, _)) = ask.filter(|a| known.is_some() && now - chat.last_at < 10 * MINUTE && a.1.asked > 0) {
                let mut words = format!("Last request: {}", overlay_model::tokens(sum.asked));
                if let Some(u) = used.filter(|_| total > 0.0 && *at >= window) {
                    let part = u * sum.asked_cost / total;
                    if part < 1.0 { words.push_str(", under 1%") } else { words.push_str(&format!(", about {}%", part.round_ties_even())) }
                }
                chat.doing.push(words);
            }
        }
        tell_apart(&mut shot.chats);
        colors(&mut shot.chats);

        shot.files = files.into_values().collect();
        shot.files.sort_by(|a, b| b.at.cmp(&a.at).then(a.path.cmp(&b.path)));
        shot.sort();
        shot
    }
}
