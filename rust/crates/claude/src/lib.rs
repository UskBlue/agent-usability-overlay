//! Reads what Claude Code and the desktop app save on this PC. It changes nothing there: its own two files go in the data folder.
mod disk;
mod loose;
mod place;
mod tally;
pub mod walks;

use disk::{dirs, files, Listed};
use loose::{number, plain, string};
use overlay_model::{json, one_line, time::{self, Ms, HOUR, MINUTE}, App, Chat, FileUse, FullAt, Limit, Provider, Snapshot};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, ffi::OsString, fs, mem, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering}, Mutex}, time::SystemTime};
use tally::{Ids, Tally, Words};

const PALETTE: [&str; 8] = ["#4C8DF6", "#E8833A", "#3FAF6C", "#A074E8", "#E0609B", "#2BA8A8", "#D1A12A", "#E05A4F"];
/// How long the mod's last word on a chat holds, in ms.
const FRESH: f64 = 70_000.0;

struct AppChat { looked: (u64, SystemTime), id: String, title: String, app_id: String, folder: String, focused_at: f64 }
/// What a mod's file held when it was last read. It is written a few times a minute, and looked at more often.
struct Store { looked: (u64, SystemTime), sessions: Vec<Value> }
struct Reading { at: f64, percent: f64, resets: f64 }

/// What the replies of one chat and its helpers add up to. last_at stays 0 when there were none in the last 24 hours.
#[derive(Clone, Copy, Default)]
struct Sums { last_at: Ms, tokens: i64, window_tokens: i64, total_tokens: i64, window_cost: f64, asked_tokens: i64, asked_cost: f64 }

/// The sums of the last read, and how long they hold: while no file changed and no reply got too old.
#[derive(Default)]
struct Kept { of: Vec<usize>, since: Ms, since_to: Ms, window: Ms, window_to: Ms, sums: Vec<Sums> }

/// One file to count, on whichever thread is free.
struct Job { slot: usize, path: PathBuf, looked: (u64, SystemTime), tally: Tally, is_new: bool }

/// Counts files until none are left.
fn work(jobs: &[Mutex<Job>], next: &AtomicUsize, words: &Words, buf: &mut Vec<u8>) {
    while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
        let Ok(mut job) = job.lock() else { continue };
        let Job { path, looked, tally, is_new, .. } = &mut *job;
        // A file that can't be read now keeps its last count, and does not stop the others.
        match tally.follow(path, words, buf) { Ok(now) => { *is_new = now; tally.looked = Some(*looked); } Err(_) => *is_new = true }
    }
}

pub struct ClaudeReader {
    home: PathBuf,
    local: PathBuf,
    roaming: PathBuf,
    limits_file: PathBuf,
    history_file: PathBuf,
    turn: u32,
    /// The files counted so far; `slots` finds one by its path.
    tallies: Vec<Tally>,
    slots: HashMap<OsString, usize>,
    kept: Kept,
    app_chats: Vec<AppChat>,
    app_slots: HashMap<OsString, usize>,
    chat_folders: Option<(Ms, Vec<PathBuf>)>,
    stores: HashMap<OsString, Store>,
    /// The limits in the file, which only this program writes; None until they are read.
    kept_limits: Option<Value>,
    history: Option<Vec<Reading>>,
    words: Words,
    buf: Vec<u8>,
    /// The replies that count already, in all chats and in the one being added up.
    counted: Ids,
    own: Ids,
}

impl Default for ClaudeReader {
    /// The real folders. The data goes beside the program on Windows, as before, and to ~/.local/share elsewhere.
    fn default() -> Self {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        if cfg!(windows) {
            let home = var("USERPROFILE").unwrap_or_default();
            let data = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
            return Self::new(home.clone(), var("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local")), var("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming")), data);
        }
        let home = var("HOME").unwrap_or_default();
        let local = var("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        Self::new(home.clone(), local.clone(), var("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")), local.join("claude-usage"))
    }
}

impl Provider for ClaudeReader {
    fn app(&self) -> App { App::Claude }
    fn read(&mut self, others: &[Value]) -> Snapshot { self.read_at(time::now(), others) }
}

/// What the usage mod leaves, under its name now or its first one.
fn stores(home: &Path) -> Vec<Listed> {
    let mut all = files(&home.join(".claude").join("plugins").join("store"), "", ".json");
    all.retain(|f| { let n = f.name.as_encoded_bytes(); n.starts_with(b"usage-button-feed_") || n.starts_with(b"activity-dropdown_") });
    all
}

/// Milliseconds from another program's file, to the nearest whole one.
fn ms(v: &Value, key: &str) -> Ms { json::num(v, key).round() as Ms }

fn chat_color(ids: &mut [&str]) -> HashMap<String, &'static str> {
    ids.sort_unstable();
    let (mut colors, mut taken) = (HashMap::new(), HashSet::new());
    for id in ids {
        let mut at = id.encode_utf16().fold(0, |at, c| (at * 31 + c as usize) % 9973) % PALETTE.len();
        if taken.len() < PALETTE.len() { while taken.contains(&at) { at = (at + 1) % PALETTE.len(); } }
        taken.insert(at);
        colors.insert(id.to_string(), PALETTE[at]);
    }
    colors
}

fn read_doing(chat: &mut Chat, s: &Value) {
    let status = json::str(s, "status");
    let agents = json::items(s, "agents");
    chat.is_waiting = status == "waiting";
    chat.is_busy = status == "busy" || !agents.is_empty();
    if chat.is_waiting { chat.doing.push(format!("Waiting for you: {}", Some(json::str(s, "waitingFor")).filter(|w| !w.is_empty()).unwrap_or("input"))); }
    if let Some(last) = json::items(s, "doing").last() { chat.doing.push(json::str(last, "text").into()); }
    for a in agents.iter().take(2) { chat.doing.push(format!("Agent {}: {}", json::str(a, "name"), json::str(a, "doing"))); }
    if agents.len() > 2 { chat.doing.push(format!("+{} more agents", agents.len() - 2)); }
    for b in json::items(s, "background").iter().take(2) { chat.doing.push(format!("Background: {}", match b { Value::String(s) => s.clone(), Value::Null => String::new(), b => b.to_string() })); }
    if chat.doing.is_empty() && status == "busy" { chat.doing.push("Thinking or writing".into()); }
}

/// Claude's own notes and throwaway files are not the person's.
fn is_own_file(path: &str) -> bool {
    let p = path.replace('/', "\\").to_ascii_lowercase();
    p.contains("\\appdata\\local\\temp\\") || p.contains("\\.claude\\") || path.starts_with("/tmp/")
}

/// What the other PCs get when they ask: names and counts, never what a chat is doing.
pub fn answer(shot: &Snapshot) -> String {
    let chats: Vec<Value> = shot.chats.iter().filter(|c| c.pc.is_none()).map(|c| json!({
        "id": c.id, "title": c.title, "project": c.project, "tokens": c.tokens, "windowTokens": c.window_tokens, "windowCost": plain(c.window_cost.round_ties_even()), "totalTokens": c.total_tokens,
        "lastAt": c.last_at, "status": if c.is_waiting { "waiting" } else if c.is_busy { "busy" } else { "idle" } })).collect();
    let limits: Vec<Value> = shot.limits.iter().map(|l| json!({ "kind": l.kind, "percentUsed": plain(l.percent), "resetsAt": l.resets_at.map(|r| time::text(r).replace('Z', "0000Z")) })).collect();
    json!({ "chats": chats, "counts": "all", "limitsAt": shot.limits_at, "limits": limits }).to_string()
}

impl ClaudeReader {
    /// `home` holds .claude; the app's own folders are looked for in the other two; limits.json and history.json go in `data_dir`.
    pub fn new(home: impl Into<PathBuf>, local_appdata: impl Into<PathBuf>, roaming_appdata: impl Into<PathBuf>, data_dir: impl Into<PathBuf>) -> Self {
        let data = data_dir.into();
        ClaudeReader { home: home.into(), local: local_appdata.into(), roaming: roaming_appdata.into(), limits_file: data.join("limits.json"), history_file: data.join("history.json"), turn: 0,
            tallies: Vec::new(), slots: HashMap::new(), kept: Kept::default(), app_chats: Vec::new(), app_slots: HashMap::new(), chat_folders: None, stores: HashMap::new(), kept_limits: None, history: None,
            words: Words::default(), buf: Vec::new(), counted: Ids::default(), own: Ids::default() }
    }

    /// The app's own folders with a file for each chat. Looked up again each minute: another account has another one.
    fn find_chat_folders(&mut self, now: Ms) {
        if self.chat_folders.as_ref().is_some_and(|f| (now - f.0).abs() < MINUTE) { return; }
        // Where the app keeps these differs with how it was installed.
        let mut apps = dirs(&self.local.join("Claude-Data"));
        apps.push(self.roaming.join("Claude"));
        for package in dirs(&self.local.join("Packages")) {
            if package.file_name().is_some_and(|n| n.as_encoded_bytes().get(..7).is_some_and(|n| n.eq_ignore_ascii_case(b"Claude_"))) { apps.push(package.join("LocalCache").join("Roaming").join("Claude")); }
        }
        self.chat_folders = Some((now, apps.iter().flat_map(|app| dirs(&app.join("claude-code-sessions"))).flat_map(|a| dirs(&a)).collect()));
    }

    fn read_app_chats(&mut self, now: Ms, since: Ms) {
        self.find_chat_folders(now);
        for file in self.chat_folders.iter().flat_map(|f| &f.1).flat_map(|folder| files(folder, "local_", ".json")) {
            let looked = (file.len, file.stamp);
            if time::of(file.stamp) < since { continue; }
            let slot = self.app_slots.get(file.path.as_os_str()).copied();
            if slot.is_some_and(|s| self.app_chats[s].looked == looked) { continue; }
            // Caught mid-write: read again next time.
            if !disk::read(&file.path, &mut self.buf) { continue; }
            let Some(chat) = app_chat(&self.buf, looked) else { continue };
            match slot { Some(s) => self.app_chats[s] = chat, None => { self.app_slots.insert(file.path.into(), self.app_chats.len()); self.app_chats.push(chat); } }
        }
    }

    /// Limits and live activity come from the usage mod, which each Code chat runs. Returns the names of its files.
    fn read_stores(&mut self) -> Vec<OsString> {
        let mut found = Vec::new();
        for file in stores(&self.home) {
            let looked = (file.len, file.stamp);
            if self.stores.get(&file.name).is_none_or(|s| s.looked != looked) {
                // Caught mid-write: read again next time.
                if !disk::read(&file.path, &mut self.buf) { continue; }
                let Some(all) = loose::whole(&self.buf) else { continue };
                let sessions = match all { Value::Object(all) => all.into_iter().filter(|p| p.0.starts_with("session:")).map(|p| p.1).collect(), _ => Vec::new() };
                self.stores.insert(file.name.clone(), Store { looked, sessions });
            }
            found.push(file.name);
        }
        found
    }

    fn read_limits(&mut self, shot: &mut Snapshot, now: Ms, live: &[&Value]) {
        if self.kept_limits.is_none() && disk::read(&self.limits_file, &mut self.buf) { self.kept_limits = loose::whole(&self.buf).filter(|v| !v.is_null()); }
        let at = |v: &Value| json::num(v, "limitsAt");
        // Later than now, from when the clock was wrong, would win over every true reading.
        let latest = now as f64 + 600_000.0;
        let kept = self.kept_limits.as_ref().filter(|k| at(k) > 0.0 && at(k) <= latest);
        let kept_at = kept.map_or(0.0, at);
        let mut best = kept;
        for s in live { if at(s) > best.map_or(0.0, at) && at(s) <= latest && !json::items(s, "limits").is_empty() { best = Some(s); } }
        let Some(best) = best else { return };
        shot.limits_at = ms(best, "limitsAt");
        shot.limits.extend(json::items(best, "limits").iter().map(|l| Limit { kind: json::str(l, "kind").into(), percent: json::num(l, "percentUsed"), resets_at: time::parse(json::str(l, "resetsAt")) }));
        if at(best) > kept_at {
            let new = json!({ "limitsAt": best["limitsAt"], "limits": best["limits"] });
            let _ = fs::write(&self.limits_file, new.to_string());
            self.kept_limits = Some(new);
        }
    }

    /// Notes each new reading of the 5-hour limit, and works out when it runs out at this pace.
    fn forecast(&mut self, shot: &mut Snapshot, now: Ms) {
        let Some((percent, resets_at)) = shot.five().and_then(|f| Some((f.percent, f.resets_at?))).filter(|f| f.1 > now) else { return };
        if self.history.is_none() {
            let old = if disk::read(&self.history_file, &mut self.buf) { loose::whole(&self.buf) } else { None }.unwrap_or_default();
            self.history = Some(json::items(&old, "readings").iter().map(|h| Reading { at: json::num(h, "at"), percent: json::num(h, "percent"), resets: json::num(h, "resets") }).collect());
        }
        let Some(history) = &mut self.history else { return };
        let (at, resets) = (shot.limits_at as f64, (resets_at as f64 / 60_000.0).round_ties_even());
        history.retain(|h| h.at <= at); // Written while the clock was wrong.
        if history.last().is_none_or(|h| h.at < at) {
            history.push(Reading { at, percent, resets });
            history.retain(|h| h.at >= at - 6.0 * 3_600_000.0);
            let all: Vec<Value> = history.iter().map(|h| json!({ "at": plain(h.at), "percent": plain(h.percent), "resets": plain(h.resets) })).collect();
            let _ = fs::write(&self.history_file, json!({ "readings": all }).to_string());
        }
        if now - shot.limits_at > 30 * MINUTE { return; }
        // The last hour tells the pace. Without enough of it, the whole window so far does.
        let from = history.iter().find(|h| (h.resets - resets).abs() < 5.0 && h.at >= at - 3_600_000.0);
        let (mut minutes, mut used) = from.map_or((0.0, 0.0), |h| ((at - h.at) / 60_000.0, percent - h.percent));
        if minutes < 15.0 { minutes = (shot.limits_at - (resets_at - 5 * HOUR)) as f64 / 60_000.0; used = percent; }
        if minutes < 15.0 { return; }
        let left = if percent >= 100.0 { 0.0 } else if used <= 0.0 { f64::MAX } else { (100.0 - percent) * minutes / used };
        shot.full_at = if left < (resets_at - shot.limits_at) as f64 / 60_000.0 { FullAt::At(shot.limits_at + (left * 60_000.0).round() as Ms) } else { FullAt::Lasts };
    }

    fn slot(&mut self, path: &Path) -> usize {
        if let Some(&s) = self.slots.get(path.as_os_str()) { return s; }
        self.slots.insert(path.into(), self.tallies.len());
        self.tallies.push(Tally::default());
        self.tallies.len() - 1
    }

    /// Notes a file to be counted. One that looks unchanged is not opened. While a program holds it open, Windows may tell an old size, so
    /// every fifth time it is.
    fn plan(&mut self, file: &Listed, jobs: &mut Vec<Job>) -> usize {
        let slot = self.slot(&file.path);
        let looked = (file.len, file.stamp);
        if self.turn % 5 == 0 || self.tallies[slot].looked != Some(looked) { jobs.push(Job { slot, path: file.path.clone(), looked, tally: mem::take(&mut self.tallies[slot]), is_new: false }); }
        slot
    }

    /// Counts them, on more threads when there is much to read, such as the first time. True when a count changed.
    fn count(&mut self, mut jobs: Vec<Job>) -> bool {
        const MUCH: u64 = 4 * 1024 * 1024;
        let is_much = jobs.iter().map(|j| j.looked.0.saturating_sub(j.tally.looked.map_or(0, |l| l.0))).sum::<u64>() > MUCH;
        // The largest first, so that no thread is left with one at the end.
        if is_much { jobs.sort_by_key(|j| std::cmp::Reverse(j.looked.0)); }
        let threads = if is_much { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(jobs.len()) } else { 1 };
        let (jobs, next) = (jobs.into_iter().map(Mutex::new).collect::<Vec<_>>(), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 1..threads { scope.spawn(|| work(&jobs, &next, &Words::default(), &mut Vec::new())); }
            work(&jobs, &next, &self.words, &mut self.buf);
        });
        let mut is_new = false;
        for job in jobs { let job = job.into_inner().unwrap_or_else(|e| e.into_inner()); is_new |= job.is_new; self.tallies[job.slot] = job.tally; }
        is_new
    }

    /// Adds up the chats, each a list of its files with the main one first. A copy of a chat holds the same replies again: they count for
    /// the chat that comes first.
    fn add(&mut self, chats: &[Vec<usize>], is_new: bool, since: Ms, window: Ms) {
        let k = &mut self.kept;
        let of: Vec<usize> = chats.iter().flat_map(|c| [c.len()].into_iter().chain(c.iter().copied())).collect();
        if !is_new && of == k.of && (k.since..=k.since_to).contains(&since) && (k.window..=k.window_to).contains(&window) { return; }
        *k = Kept { of, since, since_to: Ms::MAX, window, window_to: Ms::MAX, sums: Vec::with_capacity(chats.len()) };
        self.counted.clear();
        for parts in chats {
            let mut sum = Sums::default();
            let asked = self.tallies[parts[0]].asked_at;
            self.own.clear();
            for r in parts.iter().flat_map(|p| &self.tallies[*p].replies) {
                if parts.len() == 1 || self.own.insert(r.id) { sum.total_tokens += r.tokens; }
                if r.at < since { continue; }
                k.since_to = k.since_to.min(r.at);
                if r.at >= window { k.window_to = k.window_to.min(r.at); }
                sum.last_at = sum.last_at.max(r.at);
                if !self.counted.insert(r.id) { continue; }
                sum.tokens += r.tokens;
                if r.at >= window { sum.window_tokens += r.tokens; sum.window_cost += r.cost; }
                if asked != 0 && r.at >= asked { sum.asked_tokens += r.tokens; sum.asked_cost += r.cost; }
            }
            k.sums.push(sum);
        }
    }

    fn read_at(&mut self, now: Ms, others: &[Value]) -> Snapshot {
        self.turn = self.turn.wrapping_add(1);
        let since = now - 24 * HOUR;
        let mut shot = Snapshot::default();
        shot.app = App::Claude;
        let names = self.read_stores();
        let stores = mem::take(&mut self.stores);
        let live: Vec<&Value> = names.iter().filter_map(|n| stores.get(n)).flat_map(|s| &s.sessions).collect();
        self.read_limits(&mut shot, now, &live.iter().copied().chain(others).collect::<Vec<_>>());
        self.forecast(&mut shot, now);
        self.read_app_chats(now, since);

        // The window ends when the 5-hour limit resets. Past that time, a new one has begun.
        let five = shot.five().map(|f| (f.percent, f.resets_at));
        let resets = five.and_then(|f| f.1);
        let known = five.filter(|_| resets.is_some_and(|r| r > now)).map(|f| f.0);
        let window = match resets { Some(r) if r > now => r - 5 * HOUR, Some(r) => r.max(now - 5 * HOUR), None => now - 5 * HOUR };

        let mut found: Vec<Listed> = dirs(&self.home.join(".claude").join("projects")).iter().flat_map(|p| files(p, "", ".jsonl")).collect();
        found.sort_by_key(|f| f.made);
        let (mut saved, mut parts, mut jobs) = (Vec::new(), Vec::new(), Vec::new());
        for file in found {
            let is_old = time::of(file.stamp) < since;
            if is_old && !self.slots.get(file.path.as_os_str()).is_some_and(|s| self.tallies[*s].is_opened) { continue; }
            let agents = files(&file.path.with_extension("").join("subagents"), "", ".jsonl");
            if is_old && !agents.iter().any(|a| time::of(a.stamp) >= since) { continue; }
            let mut part = vec![self.plan(&file, &mut jobs)];
            for agent in &agents { part.push(self.plan(agent, &mut jobs)); }
            parts.push(part);
            saved.push(file);
        }
        let is_new = self.count(jobs);
        self.add(&parts, is_new, since, window);

        let mut apps: HashMap<&str, &AppChat> = HashMap::new();
        for c in &self.app_chats { apps.entry(&c.id).or_insert(c); }
        let app_id = |app: Option<&&AppChat>| app.map(|a| a.app_id.clone()).filter(|a| !a.is_empty());
        let mut begun: HashMap<String, &Tally> = HashMap::new();
        let mut last_ask: HashMap<String, (Ms, i64, f64)> = HashMap::new();
        let mut uses: HashMap<String, Option<usize>> = HashMap::new();
        for ((file, parts), sum) in saved.iter().zip(&parts).zip(&self.kept.sums) {
            let id = file.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let main = &self.tallies[parts[0]];
            begun.insert(id.clone(), main);
            if sum.last_at == 0 { continue; }
            let app = apps.get(id.as_str());
            let title = [app.map_or("", |a| &a.title), &main.title, &main.own_title].into_iter().find(|t| !t.is_empty()).unwrap_or("Untitled chat");
            if main.asked_at != 0 { last_ask.insert(id.clone(), (main.asked_at, sum.asked_tokens, sum.asked_cost)); }
            let (project, project_id) = place::of(app.map_or("", |a| &a.folder), Some(main));
            for f in parts.iter().flat_map(|p| &self.tallies[*p].files).filter(|f| f.at >= since) { add_file(&mut shot, &mut uses, &id, f); }
            shot.chats.push(Chat { folder: main.folder.clone(), saved_at: Some(file.path.clone()), app_id: app_id(app), last_at: sum.last_at, title: title.into(), tokens: sum.tokens, total_tokens: sum.total_tokens,
                window_tokens: sum.window_tokens, window_cost: sum.window_cost, said: main.said.clone(), project: Some(project), project_id: Some(project_id), id, ..Default::default() });
        }

        // A chat that is at work, or waits, before its first reply is saved.
        let is_fresh = |s: &Value| (now as f64 - json::num(s, "at")).abs() < FRESH;
        for s in &live {
            let id = json::str(s, "id");
            if json::str(s, "status") == "idle" || !is_fresh(s) || shot.chats.iter().any(|c| c.id == id) { continue; }
            let app = apps.get(id);
            let (project, project_id) = place::of(app.map_or("", |a| &a.folder), begun.get(id).copied());
            shot.chats.push(Chat { id: id.into(), app_id: app_id(app), last_at: now, title: app.map(|a| a.title.as_str()).filter(|t| !t.is_empty()).unwrap_or("New chat").into(), project: Some(project), project_id: Some(project_id), ..Default::default() });
        }
        place::tell_apart(&mut shot.chats);
        add_others(&mut shot, others, now, since, window);

        let open = self.app_chats.iter().filter(|c| c.focused_at > 0.0).fold(None::<&AppChat>, |best, c| if best.is_some_and(|b| b.focused_at >= c.focused_at) { best } else { Some(c) });
        let total: f64 = shot.chats.iter().map(|c| c.window_cost).sum();
        let colors = chat_color(&mut shot.chats.iter().map(|c| c.id.as_str()).collect::<Vec<_>>());
        for chat in &mut shot.chats {
            chat.color = colors[&chat.id].into();
            // An estimate: the used part of the limit, split by what the tokens cost. Use elsewhere is spread over these chats too.
            chat.percent = known.map(|p| if total == 0.0 { 0 } else { (p * chat.window_cost / total).round_ties_even() as i32 });
            chat.is_open = open.is_some_and(|o| o.id == chat.id);
            if let Some(s) = live.iter().find(|s| json::str(s, "id") == chat.id && is_fresh(s)) {
                read_doing(chat, s);
                chat.can_take_prompts = json::flag(s, "takesPrompts");
                chat.can_take_own = json::flag(s, "takesOwn");
                chat.can_stop = json::flag(s, "takesStops");
                let ask = last_ask.get(&chat.id).filter(|a| a.1 > 0 && json::str(s, "status") == "idle" && chat.doing.is_empty() && now - chat.last_at < 10 * MINUTE);
                if let Some((at, tokens, cost)) = ask {
                    let mut line = format!("Last request: {}", overlay_model::tokens(*tokens));
                    if let Some(p) = known.filter(|_| total > 0.0 && *at >= window) {
                        let part = p * cost / total;
                        if part < 1.0 { line += ", under 1%"; } else { line += &format!(", about {}%", part.round_ties_even()); }
                    }
                    chat.doing.push(line);
                }
            }
            if let Some(pc) = &chat.pc { if chat.is_waiting { chat.doing.push(format!("Waiting for you on {pc}")); } else if chat.is_busy { chat.doing.push("Working".into()); } }
        }
        shot.known = self.app_chats.iter().filter(|c| !c.id.is_empty() && !c.title.is_empty()).map(|c| Chat { id: c.id.clone(), title: c.title.clone(), last_at: c.focused_at.round() as Ms, ..Default::default() }).collect();
        shot.sort();
        shot.files.sort_by_key(|f| std::cmp::Reverse(f.at));
        self.stores = stores;
        shot
    }
}

fn app_chat(bytes: &[u8], looked: (u64, SystemTime)) -> Option<AppChat> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let read = |text: &str| {
        let (mut id, mut app_id, mut title, mut origin, mut cwd, mut focused) = (None, None, None, None, None, None);
        let is_read = text.trim().is_empty() || loose::fields(text, |key, v| match key { b"cliSessionId" => id = Some(v), b"sessionId" => app_id = Some(v), b"title" => title = Some(v), b"originCwd" => origin = Some(v), b"cwd" => cwd = Some(v), b"lastFocusedAt" => focused = Some(v), _ => {} });
        let folder = string(origin);
        let folder = if folder.is_empty() { string(cwd) } else { folder };
        is_read.then(|| AppChat { looked, id: string(id).into(), app_id: string(app_id).into(), title: one_line(&string(title)), folder: folder.into(), focused_at: number(focused) })
    };
    read(text).or_else(|| read(&loose::mend(text)))
}

/// `uses`: where a file is in the list, or None for one that is not shown.
fn add_file(shot: &mut Snapshot, uses: &mut HashMap<String, Option<usize>>, chat: &str, file: &tally::Touched) {
    let at = *uses.entry(tally::same_path(&file.path)).or_insert_with(|| {
        if is_own_file(&file.path) || file.path.starts_with("\\\\") || !disk::is_file(&file.path) { return None; }
        shot.files.push(FileUse { path: file.path.clone(), ..Default::default() });
        Some(shot.files.len() - 1)
    });
    let Some(f) = at.map(|at| &mut shot.files[at]) else { return };
    f.at = f.at.max(file.at);
    f.is_made |= file.is_made;
    if !f.chats.iter().any(|c| c == chat) { f.chats.push(chat.into()); }
}

fn add_others(shot: &mut Snapshot, others: &[Value], now: Ms, since: Ms, window: Ms) {
    // An older version on another PC does not tell the cost. Its tokens are then taken to cost as much as these here, or as was usual in a day of long chats.
    let mine: i64 = shot.chats.iter().map(|c| c.window_tokens).sum();
    let per_token = if mine > 0 { shot.chats.iter().map(|c| c.window_cost).sum::<f64>() / mine as f64 } else { 0.55 };
    for pc in others {
        let (name, at) = (json::str(pc, "pc"), ms(pc, "at"));
        shot.pcs.insert(name.into(), at);
        if json::str(pc, "counts") != "all" { shot.old_pcs.insert(name.into()); }
        let is_new = now.saturating_sub(at).saturating_abs() < MINUTE;
        for c in json::items(pc, "chats") {
            let (id, last_at) = (json::str(c, "id"), ms(c, "lastAt"));
            if last_at < since || shot.chats.iter().any(|known| known.id == id) { continue; }
            let window_tokens = if at >= window { json::num(c, "windowTokens") } else { 0.0 };
            let cost = json::num(c, "windowCost");
            shot.chats.push(Chat { id: id.into(), pc: Some(name.into()), title: one_line(json::str(c, "title")), project: c.get("project").and_then(Value::as_str).map(one_line), last_at, tokens: json::num(c, "tokens") as i64,
                total_tokens: json::num(c, "totalTokens") as i64, window_tokens: window_tokens as i64, window_cost: if window_tokens <= 0.0 { 0.0 } else if cost > 0.0 { cost } else { window_tokens * per_token },
                is_waiting: is_new && json::str(c, "status") == "waiting", is_busy: is_new && json::str(c, "status") == "busy", ..Default::default() });
        }
    }
}
