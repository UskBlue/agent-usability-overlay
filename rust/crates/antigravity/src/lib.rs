//! Reads the chats and limits of Google Antigravity: tokens from its transcripts, the rest from its local server while the app runs.
//! Nothing is ever written in its folder. See PARITY.md for what it can't tell.
mod limits;
mod pace;
mod send;
mod server;
mod transcript;
pub use limits::GroupLimit;
pub use send::{agent_program, new_conversation, send_message, Message, NewConversation};
pub use server::{Call, Conversation, Server, Token};
pub use transcript::{INPUT_HAS_CACHED, WEIGHT_CACHED, WEIGHT_FRESH, WEIGHT_OUTPUT};

use overlay_model::{json, one_line, time::{self, Ms, DAY, HOUR, MINUTE}, App, Chat, FileUse, Provider, Snapshot};
use pace::Pace;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::mpsc::{channel, Receiver, Sender}, thread::{self, JoinHandle}, time::{Duration, Instant, SystemTime}};
use transcript::Tally;

const POLL_EVERY: Duration = Duration::from_secs(3);
const LIMITS_EVERY: Duration = Duration::from_secs(30);
/// The whole list, not just the last changed hundred.
const ALL_EVERY: Duration = Duration::from_secs(60);
/// The longest a read waits for the server. What comes later is there for the next read.
const WAIT: Duration = Duration::from_millis(250);
/// How long a run state counts without a new one.
const FRESH: Duration = Duration::from_secs(15);
const PALETTE: [&str; 8] = ["#4C8DF6", "#E8833A", "#3FAF6C", "#A074E8", "#E0609B", "#2BA8A8", "#D1A12A", "#E05A4F"];

enum News { List { chats: Vec<Conversation>, is_all: bool }, One(Conversation), Limits(Vec<GroupLimit>, Ms), Done }
struct Saved { path: PathBuf, size: u64, stamp: SystemTime, made: SystemTime }
#[derive(Clone, Default)]
struct ProjectNote { name: String, folder: Option<String> }
#[derive(Default)]
struct Sums { last_at: Ms, tokens: i64, window: i64, total: i64, cost: f64, asked: i64, asked_cost: f64 }

pub struct AntigravityReader {
    gemini: PathBuf,
    turn: u32,
    tallies: HashMap<String, Tally>,
    saved: BTreeMap<String, Saved>,
    chats: HashMap<String, Conversation>,
    groups: Vec<GroupLimit>,
    pace: Pace,
    projects: HashMap<String, (Instant, Option<ProjectNote>)>,
    /// Chats with new tokens that the list does not hold, and when each was last asked for.
    unknown: Vec<String>,
    asked: HashMap<String, Instant>,
    poll: Option<JoinHandle<()>>,
    polled_at: Option<Instant>,
    limits_at: Option<Instant>,
    all_at: Option<Instant>,
    heard_at: Option<Instant>,
    tell: Sender<News>,
    news: Receiver<News>,
    /// Off, as sending was never tried on the real app. When on, a chat says it takes prompts while the server and its command are there.
    pub allow_prompts: bool,
}

fn is_due(at: Option<Instant>, every: Duration) -> bool { at.is_none_or(|a| a.elapsed() >= every) }

/// ~/.gemini
pub fn default_home() -> PathBuf { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default().join(".gemini") }

impl Default for AntigravityReader { fn default() -> Self { Self::new(default_home()) } }

impl AntigravityReader {
    pub fn new(gemini_home: impl Into<PathBuf>) -> Self {
        let (tell, news) = channel();
        AntigravityReader { gemini: gemini_home.into(), turn: 0, tallies: HashMap::new(), saved: BTreeMap::new(), chats: HashMap::new(), groups: Vec::new(), pace: Pace::default(), projects: HashMap::new(), unknown: Vec::new(), asked: HashMap::new(),
            poll: None, polled_at: None, limits_at: None, all_at: None, heard_at: None, tell, news, allow_prompts: false }
    }
    /// Keeps the last limits and their pace in a file of the overlay's own, for the next start. Without this they are only in memory.
    pub fn remember_in(mut self, file: impl Into<PathBuf>) -> Self { self.pace = Pace::load(file.into()); self }
    /// Each group of models with its limits, as they last came. The snapshot has the fullest first.
    pub fn groups(&self) -> &[GroupLimit] { &self.groups }

    /// Asks the server on a thread of its own, as the limits may come from the internet and take long.
    fn start_poll(&mut self) -> bool {
        if !is_due(self.polled_at, POLL_EVERY) || self.poll.as_ref().is_some_and(|p| !p.is_finished()) { return false; }
        self.polled_at = Some(Instant::now());
        let (gemini, tell) = (self.gemini.clone(), self.tell.clone());
        let (with_limits, is_all) = (is_due(self.limits_at, LIMITS_EVERY), is_due(self.all_at, ALL_EVERY));
        let unknown = std::mem::take(&mut self.unknown);
        for id in &unknown { self.asked.insert(id.clone(), Instant::now()); }
        self.poll = thread::Builder::new().name("antigravity".into()).spawn(move || { ask(&gemini, &tell, with_limits, is_all, &unknown); let _ = tell.send(News::Done); }).ok();
        self.poll.is_some()
    }

    /// Returns whether the poll is over.
    fn take(&mut self, news: News) -> bool {
        match news {
            News::List { chats, is_all } => {
                self.heard_at = Some(Instant::now());
                if is_all { self.all_at = self.heard_at; self.chats.retain(|_, c| !c.is_listed); }
                // One that runs is among the last changed.
                else { for c in self.chats.values_mut() { c.is_running = false; } }
                for c in chats { self.chats.insert(c.id.clone(), c); }
            }
            // It is asked only once, so whether it runs would soon be old.
            News::One(c) => { self.chats.insert(c.id.clone(), Conversation { is_running: false, is_listed: false, ..c }); }
            News::Limits(groups, at) => { self.limits_at = Some(Instant::now()); if !groups.is_empty() { self.pace.note(limits::shown(&groups), at); self.groups = groups; } }
            News::Done => return true,
        }
        false
    }

    /// Looks for transcripts. Those of old chats are looked at less often: there can be thousands.
    fn look(&mut self, since: SystemTime) {
        let brain = self.gemini.join("antigravity").join("brain");
        let is_full = self.turn % 5 == 1;
        let Ok(dir) = fs::read_dir(brain) else { if !self.gemini.join("antigravity").exists() { self.saved.clear(); } return };
        let mut seen = HashSet::new();
        for entry in dir.flatten() {
            let Ok(id) = entry.file_name().into_string() else { continue };
            seen.insert(id.clone());
            if !is_full && self.saved.get(&id).is_some_and(|s| s.stamp < since) { continue; }
            let path = entry.path().join(".system_generated").join("logs").join("transcript.jsonl");
            let Ok(m) = fs::metadata(&path) else { self.saved.remove(&id); continue };
            let Ok(stamp) = m.modified() else { continue };
            self.saved.insert(id, Saved { path, size: m.len(), stamp, made: m.created().unwrap_or(stamp) });
        }
        self.saved.retain(|id, _| seen.contains(id));
        self.tallies.retain(|id, _| seen.contains(id));
    }

    /// The chat that agents started this one for, or itself.
    fn root(&self, id: &str) -> String {
        let mut at = id;
        for _ in 0..20 { match self.chats.get(at) { Some(c) if !c.parent.is_empty() => at = &c.parent, _ => break } }
        at.to_string()
    }

    fn project(&mut self, id: &str) -> Option<ProjectNote> {
        if let Some((at, note)) = self.projects.get(id) { if at.elapsed() < Duration::from_secs(30) { return note.clone(); } }
        let is_id = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        let note = is_id.then(|| fs::read(self.gemini.join("config").join("projects").join(format!("{id}.json"))).ok()).flatten().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| {
            let folder = v.get("projectResources").and_then(|r| json::items(r, "resources").iter().find_map(|r| transcript::path_of(json::str(r, "folderUri"))));
            let mut name = one_line(json::str(&v, "name"));
            if name.is_empty() { name = folder.as_deref().map(last_part).unwrap_or("").to_string(); }
            ProjectNote { name, folder }
        });
        self.projects.insert(id.to_string(), (Instant::now(), note.clone()));
        note
    }
}

fn ask(gemini: &Path, tell: &Sender<News>, with_limits: bool, is_all: bool, unknown: &[String]) {
    const SHORT: Duration = Duration::from_secs(2);
    let Some((server, mut chats, mut page)) = Server::find(gemini).into_iter().find_map(|s| s.list("", SHORT).ok().map(|(c, p)| (s, c, p))) else { return };
    let mut pages = 1;
    // A page that fails, or no end to them: then it is not the whole list.
    while is_all && !page.is_empty() && pages < 50 {
        let Ok((more, next)) = server.list(&page, SHORT) else { break };
        chats.extend(more);
        if next == page { break; }
        page = next;
        pages += 1;
    }
    let _ = tell.send(News::List { chats, is_all: is_all && page.is_empty() });
    if with_limits {
        // An error counts as an answer too, so that it is not asked again at once.
        let groups = server.send(&Call { method: server::QUOTA, body: json!({}) }, Duration::from_secs(5)).map(|a| limits::groups(&a)).unwrap_or_default();
        let _ = tell.send(News::Limits(groups, time::now()));
    }
    for id in unknown { if let Ok(c) = server.get(id, SHORT) { let _ = tell.send(News::One(c)); } }
}

/// The plugin that lets a chat be stopped at its max: one hook, which asks the overlay before each call of a model.
pub fn hook_folder(gemini: &Path) -> PathBuf { gemini.join("config").join("plugins").join("usability-overlay") }
fn has_hook(gemini: &Path) -> bool { hook_folder(gemini).join("hooks.json").is_file() }
/// Its two files. `program` is the overlay's own.
pub fn hook_files(program: &Path) -> [(&'static str, String); 2] {
    [("plugin.json", json!({ "name": "usability-overlay", "version": "0.1.0", "description": "Stops a chat at the max you set for it in the overlay" }).to_string()),
     ("hooks.json", json!({ "usability-overlay-max": { "PreInvocation": [{ "type": "command", "command": format!("\"{}\" --antigravity-hook", program.display()), "timeout": 5 }] } }).to_string())]
}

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
        self.turn = self.turn.wrapping_add(1);
        let until = Instant::now() + WAIT;
        while let Ok(news) = self.news.try_recv() { self.take(news); }
        let is_polling = self.start_poll();
        let now = time::now();
        let since = now - DAY;
        self.look(SystemTime::now() - Duration::from_millis(DAY as u64));
        if is_polling {
            while let Ok(news) = self.news.recv_timeout(until.saturating_duration_since(Instant::now())) { if self.take(news) { break; } }
        }

        let mut shot = Snapshot::default();
        shot.app = App::Antigravity;
        (shot.limits, shot.limits_at, shot.full_at) = (self.pace.limits.clone(), self.pace.limits_at, self.pace.full_at(now));
        let five = shot.five().cloned();
        let resets = five.as_ref().and_then(|l| l.resets_at);
        // Past the time it resets, a new window has begun.
        let used = five.as_ref().filter(|_| resets.is_some_and(|r| r > now)).map(|l| l.percent);
        let window = match resets { Some(r) if r > now => r - 5 * HOUR, Some(r) => r.max(now - 5 * HOUR), None => now - 5 * HOUR };
        let is_live = self.heard_at.is_some_and(|h| h.elapsed() < FRESH);
        let takes_prompts = self.allow_prompts && is_live && agent_program(&self.gemini).is_some();

        // A chat and those its agents started, itself first. A copy holds the same replies again; they count for the oldest file.
        let mut groups: HashMap<String, Vec<String>> = HashMap::new();
        for id in self.saved.keys() { groups.entry(self.root(id)).or_default().push(id.clone()); }
        let is_new = |s: &Saved| time::of(s.stamp) >= since;
        let mut groups: Vec<(SystemTime, String, Vec<String>)> = groups.into_iter().filter(|(_, parts)| parts.iter().any(|p| is_new(&self.saved[p])))
            .map(|(root, mut parts)| { parts.sort_by_key(|p| (*p != root, p.clone())); (self.saved[&parts[0]].made, root, parts) }).collect();
        groups.sort();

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
        let can_stop = has_hook(&self.gemini);
        let helpers: HashMap<String, Vec<String>> = groups.iter().map(|(_, root, parts)| (root.clone(), parts.iter().filter(|p| *p != root).cloned().collect())).collect();

        let mut counted = HashSet::new();
        let mut asks: HashMap<String, (Ms, Sums, String)> = HashMap::new();
        let mut files: HashMap<String, FileUse> = HashMap::new();
        for (_, root, parts) in &groups {
            for id in parts {
                let s = &self.saved[id];
                // One that can't be read now keeps its last count.
                let _ = self.tallies.entry(id.clone()).or_default().follow(&s.path, s.size, Some(s.stamp));
                if !self.chats.contains_key(id) && is_new(s) && self.unknown.len() < 10 && !self.unknown.contains(id) && is_due(self.asked.get(id).copied(), Duration::from_secs(60)) { self.unknown.push(id.clone()); }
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
            let title = self.chats.get(root).map(|c| c.title.as_str()).filter(|t| !t.is_empty()).unwrap_or(if own_title.is_empty() { "Untitled chat" } else { own_title });
            shot.chats.push(Chat { app: App::Antigravity, id: root.clone(), app_id: Some(root.clone()), title: title.into(), last_at: sum.last_at, tokens: sum.tokens, window_tokens: sum.window, total_tokens: sum.total, window_cost: sum.cost,
                saved_at: parts.first().filter(|p| *p == root).map(|p| self.saved[p].path.clone()), ..Default::default() });
            asks.insert(root.clone(), (asked, sum, first.map(|t| t.doing.clone()).unwrap_or_default()));
        }

        // At work before its first reply is saved.
        if is_live {
            for c in self.chats.values().filter(|c| c.is_running && c.parent.is_empty() && !asks.contains_key(&c.id)) {
                shot.chats.push(Chat { app: App::Antigravity, id: c.id.clone(), app_id: Some(c.id.clone()), title: if c.title.is_empty() { "New chat".into() } else { c.title.clone() }, last_at: now, saved_at: self.saved.get(&c.id).map(|s| s.path.clone()), ..Default::default() });
            }
        }
        let total: f64 = shot.chats.iter().map(|c| c.window_cost).sum();
        for i in 0..shot.chats.len() {
            let known = self.chats.get(&shot.chats[i].id).map(|c| (c.project.clone(), c.is_running));
            let note = known.as_ref().map(|k| self.project(&k.0));
            let chat = &mut shot.chats[i];
            // Without the server, which project it is in is not known.
            if let (Some((id, _)), Some(note)) = (&known, note) {
                let note = note.unwrap_or_default();
                chat.project_id = (!note.name.is_empty()).then(|| id.clone());
                (chat.project, chat.folder) = (Some(note.name), note.folder);
            }
            // An estimate: the used part of the limit, split by what the tokens weigh.
            chat.percent = used.map(|u| if total == 0.0 { 0 } else { (u * chat.window_cost / total).round_ties_even() as i32 });
            chat.can_take_prompts = takes_prompts;
            chat.can_stop = can_stop;
            (chat.week_cost, chat.week_tokens) = week_costs.get(&chat.id).copied().unwrap_or_default();
            chat.helpers = helpers.get(&chat.id).cloned().unwrap_or_default();
            chat.is_busy = is_live && known.as_ref().is_some_and(|k| k.1);
            let ask = asks.get(&chat.id);
            if chat.is_busy {
                chat.doing.push(ask.map(|a| a.2.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| "Thinking or writing".into()));
            } else if let Some((at, sum, _)) = ask.filter(|a| is_live && known.is_some() && now - chat.last_at < 10 * MINUTE && a.1.asked > 0) {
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

        // Its name in the window can be any chat's. One an agent started can have the same name as another, so those are left out.
        shot.known = self.chats.values().filter(|c| c.parent.is_empty() && !c.title.is_empty()).map(|c| Chat { app: App::Antigravity, id: c.id.clone(), app_id: Some(c.id.clone()), title: c.title.clone(), last_at: c.at, ..Default::default() }).collect();
        let more: Vec<Chat> = shot.chats.iter().filter(|c| !self.chats.contains_key(&c.id)).cloned().collect();
        shot.known.extend(more);
        shot.files = files.into_values().collect();
        shot.files.sort_by(|a, b| b.at.cmp(&a.at).then(a.path.cmp(&b.path)));
        shot.sort();
        shot
    }
}
