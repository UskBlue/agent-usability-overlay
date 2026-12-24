//! What the reader makes of made-up chats, in a new temporary folder for each test. From NumTest.cs and ProjectTest.cs.
use overlay_claude::{answer, ClaudeReader};
use overlay_model::{time, Chat, FullAt, Project, Provider, Snapshot};
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, sync::atomic::{AtomicU32, Ordering}, time::{Duration, SystemTime}};

struct Play { root: PathBuf }
impl Drop for Play { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); } }
impl Play {
    fn new() -> Play {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("overlay-claude-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        for d in ["home/.claude/projects/p", "home/.claude/plugins/store", "data"] { fs::create_dir_all(root.join(d)).unwrap(); }
        Play { root }
    }
    fn reader(&self) -> ClaudeReader { ClaudeReader::new(self.root.join("home"), self.root.join("local"), self.root.join("roaming"), self.root.join("data")) }
    fn read(&self) -> Snapshot { self.reader().read(&[]) }
    fn data(&self, name: &str) -> PathBuf { self.root.join("data").join(name) }
    fn chat(&self, id: &str) -> PathBuf { self.root.join("home/.claude/projects/p").join(format!("{id}.jsonl")) }
    fn write(&self, id: &str, text: impl AsRef<[u8]>) { fs::write(self.chat(id), text).unwrap(); }
    fn add(&self, id: &str, text: &str) { fs::OpenOptions::new().append(true).open(self.chat(id)).unwrap().write_all(text.as_bytes()).unwrap(); }
    fn helper(&self, id: &str, n: u32) -> PathBuf { let d = self.chat(id).with_extension("").join("subagents"); fs::create_dir_all(&d).unwrap(); d.join(format!("agent-{n}.jsonl")) }
    fn store(&self) -> PathBuf { self.root.join("home/.claude/plugins/store/usage-button-feed_x.json") }
    fn live(&self, id: &str, status: &str, at: f64, limits_at: f64, percent: f64, reset: f64) {
        let mut s = limits(limits_at, percent, reset);
        s["id"] = id.into(); s["status"] = status.into(); s["at"] = ms(at).into();
        fs::write(self.store(), json!({ format!("session:{id}"): s }).to_string()).unwrap();
    }
    fn app(&self, app: &str, id: &str, row: Value) { let d = self.root.join("local").join(app).join("claude-code-sessions/a/b"); fs::create_dir_all(&d).unwrap(); fs::write(d.join(format!("local_{id}.json")), row.to_string()).unwrap(); }
}
/// Minutes from now.
fn ms(minutes: f64) -> i64 { time::now() + (minutes * 60_000.0) as i64 }
fn t(minutes: f64) -> String { time::text(ms(minutes)) }
fn limits(at: f64, percent: f64, reset: f64) -> Value { json!({ "limitsAt": ms(at), "limits": [{ "kind": "five_hour", "percentUsed": percent, "resetsAt": t(reset) }] }) }
/// A reply of n tokens.
fn r(id: &str, min: f64, n: i64) -> String { format!("{{\"type\":\"assistant\",\"message\":{{\"id\":\"{id}\",\"content\":[],\"usage\":{{\"input_tokens\":1,\"cache_read_input_tokens\":{},\"output_tokens\":1}}}},\"uuid\":\"u\",\"timestamp\":\"{}\"}}\n", n - 2, t(min)) }
fn u(min: f64, extra: &str, text: &str) -> String { format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}{extra},\"uuid\":\"u\",\"timestamp\":\"{}\"}}\n", t(min)) }
fn find<'a>(s: &'a Snapshot, id: &str) -> Option<&'a Chat> { s.chats.iter().find(|c| c.id == id) }
fn total(s: &Snapshot, id: &str) -> i64 { find(s, id).map_or(-1, |c| c.total_tokens) }
fn five(s: &Snapshot) -> Option<f64> { s.five().map(|l| l.percent) }

#[test]
fn a_file_that_changes() {
    let p = Play::new();
    let mut reader = p.reader();
    let mut tok = |id: &str| total(&reader.read(&[]), id);
    let half = r("m2", -1.0, 200);
    p.write("a", r("m1", -3.0, 50) + &r("m1", -2.0, 100) + &half[..60]);
    assert_eq!(tok("a"), 100, "repeat counted once with its last usage, half line left");
    p.add("a", &half[60..]);
    assert_eq!(tok("a"), 300, "half line counted once finished");
    p.write("a", r("m1", -2.0, 100));
    assert_eq!(tok("a"), 100, "truncated");
    p.write("a", "{\"type\":\"custom-title\",\"customTitle\":\"abc\"}\n".to_string() + &r("n1", -2.0, 70) + &r("n2", -1.0, 30));
    assert_eq!(tok("a"), 100, "rewritten longer");
    fs::remove_file(p.chat("a")).unwrap();
    assert!(reader.read(&[]).chats.is_empty(), "deleted");
}

#[cfg(windows)]
#[test]
fn locked_and_unreadable() {
    use std::os::windows::fs::OpenOptionsExt;
    let lock = |path: &PathBuf| fs::OpenOptions::new().read(true).write(true).share_mode(0).open(path).unwrap();
    let p = Play::new();
    p.write("a", r("m1", -2.0, 100)); p.write("b", r("k1", -2.0, 40));
    let mut reader = p.reader();
    reader.read(&[]);
    {
        let _held = lock(&p.chat("a"));
        for _ in 0..6 { let s = reader.read(&[]); assert_eq!((total(&s, "a"), total(&s, "b")), (100, 40), "locked for a moment: count stays"); }
    }
    let (g, g2) = (p.helper("a", 1), p.helper("a", 2));
    fs::write(&g, r("s1", -1.0, 10)).unwrap(); fs::write(&g2, r("s2", -1.0, 5)).unwrap();
    assert_eq!(total(&reader.read(&[]), "a"), 115, "helpers counted");
    { let _held = lock(&g); for _ in 0..6 { assert_eq!(total(&reader.read(&[]), "a"), 115, "one helper locked: all still counted"); } }
    let me = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap(), std::env::var("USERNAME").unwrap());
    let icacls = |args: &[&str]| assert!(std::process::Command::new("icacls").arg(p.chat("b")).args(args).output().unwrap().status.success());
    icacls(&["/deny", &format!("{me}:(RD)")]);
    assert!(fs::read(p.chat("b")).is_err(), "the test itself: b may not be read");
    let s = p.read();
    icacls(&["/remove:d", &me]);
    assert_eq!((total(&s, "a"), total(&s, "b")), (115, -1), "one file it may not read: the rest still shows");
    // Never read before, and then free again.
    let mut late = p.reader();
    { let _held = lock(&p.chat("b")); assert_eq!(total(&late.read(&[]), "b"), -1); }
    assert_eq!(total(&late.read(&[]), "b"), 40, "locked at first: counted once it is free");
}

#[test]
fn helpers_and_names() {
    let p = Play::new();
    p.write("a", r("m1", -2.0, 100));
    let g = p.helper("a", 1);
    fs::write(&g, r("s1", -1.0, 10)).unwrap(); fs::write(p.helper("a", 2), r("s2", -1.0, 5)).unwrap();
    let mut reader = p.reader();
    assert_eq!(total(&reader.read(&[]), "a"), 115);
    let set = |t: SystemTime| fs::OpenOptions::new().write(true).open(p.chat("a")).unwrap().set_modified(t).unwrap();
    set(SystemTime::now() - Duration::from_secs(25 * 3600));
    assert_eq!(total(&reader.read(&[]), "a"), 115, "helper at work, main file a day old");
    assert_eq!(total(&p.read(), "a"), -1, "a new reader leaves out a chat whose own file is a day old, as before");
    set(SystemTime::now());
    fs::write(&g, r("s1", -1.0, 10) + &r("m1", -2.0, 100)).unwrap();
    assert_eq!(total(&p.read(), "a"), 115, "a reply repeated by a helper counts once in the total");
    let own = "{\"type\":\"ai-title\",\"aiTitle\":\"by Claude\"}\n";
    p.write("b", own.to_string() + &r("k1", -2.0, 40));
    assert_eq!(find(&p.read(), "b").unwrap().title, "by Claude", "a chat without a record has the name Claude gave it");
    p.write("b", "{\"type\":\"custom-title\",\"customTitle\":\"mine\"}\n".to_string() + own + &r("k1", -2.0, 40));
    assert_eq!(find(&p.read(), "b").unwrap().title, "mine", "the person's own name wins");
}

#[test]
fn held_open_by_its_writer() {
    let p = Play::new();
    p.write("a", r("m1", -2.0, 100));
    let mut reader = p.reader();
    reader.read(&[]);
    {
        let mut w = fs::OpenOptions::new().append(true).open(p.chat("a")).unwrap();
        w.write_all(r("m2", -1.0, 30).as_bytes()).unwrap();
        assert!((0..5).any(|_| total(&reader.read(&[]), "a") == 130), "counted within five reads, though Windows may tell an old size");
    }
    p.add("a", &r("m3", -1.0, 7));
    assert_eq!(total(&reader.read(&[]), "a"), 137, "written and closed: counted at once");
    // The same size and time as before: only every fifth read opens it.
    let at = fs::metadata(p.chat("a")).unwrap().modified().unwrap();
    p.write("a", r("m1", -2.0, 100) + &r("m2", -1.0, 30) + &r("m3", -1.0, 7));
    fs::OpenOptions::new().write(true).open(p.chat("a")).unwrap().set_modified(at).unwrap();
    for _ in 0..10 { assert_eq!(total(&reader.read(&[]), "a"), 137); }
}

#[test]
fn copies() {
    let p = Play::new();
    p.write("b", r("m1", -9.0, 100));
    std::thread::sleep(Duration::from_millis(30));
    p.write("a", r("m1", -9.0, 100) + &r("m2", -1.0, 7));
    let s = p.read();
    assert_eq!(s.chats.iter().map(|c| c.window_tokens).sum::<i64>(), 107, "replies counted once in all");
    assert_eq!((find(&s, "b").unwrap().tokens, find(&s, "a").unwrap().tokens, total(&s, "a")), (100, 7, 107), "for the oldest file; its total stays whole");
}

#[test]
fn kept_limits() {
    let p = Play::new();
    let live = || p.live("x", "idle", 0.0, -1.0, 20.0, 60.0);
    fs::write(p.data("limits.json"), limits(60.0 * 24.0 * 30.0, 90.0, 60.0).to_string()).unwrap(); live();
    assert_eq!(five(&p.read()), Some(20.0), "kept reading from the future gives way");
    for bad in ["{\"limitsAt\":1e300,\"limits\":[]}", "", "\0\0\0", "[]", "null", "{", "5", "{\"limitsAt\":\"x\"}"] {
        for f in ["limits.json", "history.json"] { fs::write(p.data(f), bad).unwrap(); }
        assert_eq!(five(&p.read()), Some(20.0), "limits.json holding {bad:?}");
    }
    let kept: Value = serde_json::from_slice(&fs::read(p.data("limits.json")).unwrap()).unwrap();
    assert!(kept["limitsAt"].is_i64() && kept["limits"][0]["kind"] == "five_hour" && kept.as_object().unwrap().len() == 2, "the file's form");
}

#[test]
fn forecast() {
    let resets = (ms(60.0) as f64 / 60_000.0).round();
    let history = |p: &Play, all: Value| fs::write(p.data("history.json"), json!({ "readings": all }).to_string()).unwrap();
    let p = Play::new();
    p.live("x", "idle", 0.0, -1.0, 100.0, 60.0); history(&p, json!([{ "at": ms(-31.0), "percent": 100, "resets": resets }]));
    assert_ne!(p.read().full_at, FullAt::Lasts, "at 100% for half an hour");
    let p = Play::new();
    p.live("x", "idle", 0.0, -1.0, 60.0, 60.0); history(&p, json!([{ "at": ms(-31.0), "percent": 30, "resets": resets }, { "at": ms(90000.0), "percent": 5, "resets": 1 }]));
    let FullAt::At(at) = p.read().full_at else { panic!("no forecast") };
    let left = (at - time::now()) as f64 / 60_000.0;
    assert!(left > 38.0 && left < 40.0, "39 minutes, gives {left}");
    let kept: Value = serde_json::from_slice(&fs::read(p.data("history.json")).unwrap()).unwrap();
    assert_eq!(kept["readings"].as_array().unwrap().len(), 2, "future reading dropped, this one added");
    assert!(kept["readings"][1].to_string().starts_with("{\"at\":1") && kept["readings"][1]["percent"].is_i64(), "whole numbers have no decimals: {}", kept["readings"][1]);
}

#[test]
fn states() {
    let p = Play::new();
    p.live("x", "busy", 600.0, -1.0, 20.0, 60.0);
    assert!(!p.read().is_busy(), "heartbeat from the future: not busy for hours");
    p.live("x", "waiting", 0.0, -1.0, 20.0, 60.0);
    assert_eq!(p.read().waiting(), 1, "waiting before the first reply");
    fs::write(p.store(), json!({ "session:x": { "id": "x", "status": "busy", "at": ms(0.0), "takesOwn": true, "takesPrompts": true, "doing": [{ "text": "one" }, { "text": "two" }], "agents": [{ "name": "a", "doing": "b" }, {}, {}], "background": ["c", 5, "d"] }, "other": {} }).to_string()).unwrap();
    let s = p.read();
    assert_eq!(s.chats[0].doing.join("/"), "two/Agent a: b/Agent : /+1 more agents/Background: c/Background: 5");
    assert!(s.chats[0].is_busy && s.chats[0].can_take_own && s.chats[0].can_take_prompts && s.chats[0].title == "New chat");
}

#[test]
fn the_mods_file_again_and_again() {
    let p = Play::new();
    let mut reader = p.reader();
    p.live("x", "waiting", 0.0, -9.0, 20.0, 60.0);
    let s = reader.read(&[]);
    assert_eq!((s.waiting(), five(&s), reader.read(&[]).waiting()), (1, Some(20.0), 1));
    p.live("x", "working", 0.0, -5.0, 30.0, 60.0);
    fs::OpenOptions::new().write(true).open(p.store()).unwrap().set_modified(SystemTime::now() + Duration::from_secs(3)).unwrap();
    let s = reader.read(&[]);
    assert_eq!((s.waiting(), five(&s)), (0, Some(30.0)), "read again once it changed");
    fs::write(p.store(), "{\"session:x\"").unwrap();
    assert_eq!(five(&reader.read(&[])), Some(30.0), "caught mid-write: the limits stay");
    fs::remove_file(p.store()).unwrap();
    let s = reader.read(&[]);
    assert_eq!((s.chats.len(), five(&s), five(&p.read())), (0, Some(30.0), Some(30.0)), "gone: so is its chat, and the limits are kept, also for the next start");
}

#[test]
fn window_and_last_request() {
    // The summary in between took 99 tokens read again, and 15000 for asking and writing.
    let p = Play::new();
    p.write("x", r("o", -400.0, 1000) + &r("p", -250.0, 500) + &u(-9.0, "", "hi") + &r("q", -8.0, 100) + &u(-7.0, ",\"isCompactSummary\":true", "hi") + &r("r", -6.0, 100) + &u(-5.0, "", "<task-notification>x</task-notification>") + &u(-4.5, ",\"isMeta\":true", "hi") + &r("s", -4.0, 300));
    p.live("x", "idle", 0.0, -1.0, 20.0, 60.0);
    let c = p.read().chats.remove(0);
    assert_eq!((c.total_tokens, c.tokens, c.window_tokens), (17099, 17099, 15599));
    assert!(c.doing.len() == 1 && c.doing[0].starts_with("Last request: 16k,"), "over a compaction and a helper's end: {:?}", c.doing);
    let p = Play::new();
    p.write("x", r("o", -100.0, 1000) + &r("p", -1.0, 500)); p.live("x", "idle", 0.0, -20.0, 80.0, -10.0);
    let s = p.read();
    assert_eq!((s.chats[0].window_tokens, s.chats[0].percent, s.full_at), (500, None, FullAt::Unknown), "reset passed, no new reading: window starts at the reset");
}

#[test]
fn percent_goes_by_cost() {
    let c = |id: &str, saved: i64, again: i64, wrote: i64, min: f64| json!({ "type": "assistant", "message": { "id": id, "model": "claude-opus-5-6", "content": [], "usage": { "input_tokens": 0, "cache_creation_input_tokens": saved, "cache_creation": { "ephemeral_1h_input_tokens": saved }, "cache_read_input_tokens": again, "output_tokens": wrote } }, "timestamp": t(min) }).to_string() + "\n";
    let p = Play::new();
    p.write("a", c("m1", 0, 1_000_000, 0, -2.0)); p.write("b", c("m2", 0, 0, 40_000, -2.0)); p.live("x", "idle", 0.0, -1.0, 50.0, 60.0);
    let s = p.read();
    assert_eq!((find(&s, "b").unwrap().percent, find(&s, "a").unwrap().percent, s.chats[0].id.as_str(), s.projects()[0].percent), (Some(40), Some(10), "b", Some(50)));
    let summary = u(-6.0, ",\"isCompactSummary\":true", "hi");
    p.write("a", c("m1", 0, 300_000, 100, -9.0) + &r("m2", -3.0, 500) + &summary + &summary.replace("\"type\":\"user\"", "\"type\":\"else\""));
    assert_eq!(total(&p.read(), "a"), 300_100 + 500 + 315_000, "a summary counts as reading the chat once more, as long as it was when it was made");
    p.write("a", summary + &r("m2", -3.0, 500));
    assert_eq!(total(&p.read(), "a"), 500, "a summary with nothing before it adds nothing");
    p.write("a", c("m1", 1000, 0, 0, -2.0) + &c("m3", 1000, 0, 0, -2.0).replace("\"input_tokens\":0", "\"speed\":\"fast\",\"input_tokens\":0"));
    assert_eq!(find(&p.read(), "a").unwrap().window_cost, 3.0 * 8000.0, "saved for an hour costs twice, a fast reply twice again");
}

#[test]
fn the_apps_own_names() {
    let p = Play::new();
    p.write("x", r("o", -5.0, 100));
    for (at, app) in ["Claude_new", "Other_app"].iter().enumerate() { p.app(&format!("Packages/{app}/LocalCache/Roaming/Claude"), "1", json!({ "cliSessionId": "x", "sessionId": "local_1", "title": format!("From  {app}"), "lastFocusedAt": at + 1 })); }
    let mut reader = p.reader();
    let s = reader.read(&[]);
    assert_eq!((s.chats.len(), s.chats[0].title.as_str(), s.chats[0].app_id.as_deref(), s.chats[0].is_open, s.known.len()), (1, "From Claude_new", Some("local_1"), true, 1));
    p.app("Packages/Claude_new/LocalCache/Roaming/Claude", "1", json!({ "cliSessionId": "x", "title": "Renamed since" }));
    assert_eq!(reader.read(&[]).chats[0].title, "Renamed since");
    // On Linux it is ~/.config/Claude, which is where `roaming` points.
    let d = p.root.join("roaming/Claude/claude-code-sessions/a/b");
    fs::create_dir_all(&d).unwrap(); fs::write(d.join("local_2.json"), "\u{feff}{\"cliSessionId\":\"y\",\"title\":\"half \\ud83d end\",\"lastFocusedAt\":9}").unwrap();
    let s = p.read();
    assert!(s.known.iter().any(|c| c.id == "y" && c.title == "half \u{fffd} end" && c.last_at == 9), "{:?}", s.known);
}

#[test]
fn odd_rows() {
    let p = Play::new();
    let odd = "\n\r\n{}\n[]\nnull\n{\"type\":\"assistant\",\"message\":\"usage\",\"usage\":{}}\n{\"type\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":\"x\"}},\"timestamp\":5}\n{\"type\":\"assistant\",\"message\":{\"id\":null,\"usage\":{\"input_tokens\":null,\"output_tokens\":9}},\"uuid\":\"z\",\"timestamp\":\"AT\"}\r\n".replace("AT", &t(-1.0));
    p.write("x", &odd);
    assert_eq!(total(&p.read(), "x"), 9);
    // Half a sign, letters that are no UTF-8, a key told twice, very deep, and a bare tab.
    let deep = "[".repeat(900) + &"]".repeat(900);
    let line = |id: &str, more: &str| format!("{{\"type\":\"assistant\",\"message\":{{\"content\":{more},\"id\":\"{id}\",\"usage\":{{\"output_tokens\":1}}}},\"timestamp\":\"{}\"}}\n", t(-1.0)).into_bytes();
    let mut all = Vec::new();
    for (id, more) in [("a\\ud83d", "\"\\ud83d\\\\ud\""), ("b", "\"BYTES\""), ("c", "1,\"content\":2"), ("d", deep.as_str()), ("e", "\"\t\"")] { all.extend(line(id, more)); }
    let at = all.windows(5).position(|w| w == b"BYTES").unwrap();
    all[at..at + 5].copy_from_slice(b"\xff\xfe\xc3(\x80");
    all.extend(b"{\"type\":\"custom-title\",\"customTitle\":\"half \\udc00 \xff\"}\n");
    p.write("x", all);
    let s = p.read();
    assert_eq!((total(&s, "x"), s.chats[0].title.as_str()), (5, "half \u{fffd} \u{fffd}"));
}

/// A line of over 32 MB is passed over, once. The C# version then went through the whole file again on each read.
#[test]
fn a_line_that_is_far_too_long() {
    let p = Play::new();
    let mut reader = p.reader();
    let big = "x".repeat(33 * 1024 * 1024);
    p.write("a", r("m1", -2.0, 100) + "{\"type\":\"user\",\"text\":\"" + &big);
    assert_eq!(total(&reader.read(&[]), "a"), 100, "while it is written");
    p.add("a", &(big + "\"}\n" + &r("m2", -1.0, 30)));
    assert_eq!(total(&reader.read(&[]), "a"), 130, "and after it");
    let start = std::time::Instant::now();
    for _ in 0..20 { p.add("a", "{}\n"); assert_eq!(total(&reader.read(&[]), "a"), 130); }
    // 66 MB, 20 times over, would take far longer.
    assert!(start.elapsed() < Duration::from_millis(600), "20 reads of the end took {:?}", start.elapsed());
    p.write("a", r("m1", -2.0, 100));
    assert_eq!(total(&reader.read(&[]), "a"), 100, "written anew");
}

#[test]
fn many_at_once_are_as_one_by_one() {
    let p = Play::new();
    let mut one = p.reader();
    let pad = "{\"type\":\"other\",\"text\":\"".to_string() + &"y".repeat(5000) + "\"}\n";
    for i in 0..60 { p.write(&format!("c{i}"), (0..30).map(|n| pad.clone() + &r(&format!("{i}-{}", n % 20), -2.0, 10 + i + n)).collect::<String>()); one.read(&[]); }
    let (a, b) = (one.read(&[]), p.read()); // The second has 9 MB to read, so it does that on more threads.
    let told = |s: &Snapshot| s.chats.iter().map(|c| format!("{} {} {} {}", c.id, c.tokens, c.total_tokens, c.window_cost)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!((a.chats.len(), told(&a)), (60, told(&b)));
}

/// The sums kept from the last read must not outlive a reply's day or window.
#[test]
fn replies_leave_the_window_by_themselves() {
    let p = Play::new();
    p.write("a", r("old", -24.0 * 60.0 + 0.012, 100) + &r("window", -300.0 + 0.012, 10) + &r("new", -1.0, 5));
    let mut reader = p.reader();
    let sums = |s: &Snapshot| (s.chats[0].tokens, s.chats[0].window_tokens, s.chats[0].total_tokens);
    assert_eq!(sums(&reader.read(&[])), (115, 15, 115));
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(sums(&reader.read(&[])), (15, 5, 115));
}

fn where_told(name: &str, id: &str) -> String { json!({ "parentUuid": null, "attachment": { "systemPrompt": ["one", format!("## Where you are\n\nProject: \"{name}\" (id: `{id}`)\nTopic: \"x\"")] }, "type": "attachment" }).to_string() + "\n" }
fn reply_in(id: &str, n: i64, cwd: &str) -> String { json!({ "type": "assistant", "cwd": cwd, "message": { "id": id, "content": [], "usage": { "input_tokens": n } }, "uuid": "u", "timestamp": t(-2.0) }).to_string() + "\n" }

#[test]
fn projects() {
    let p = Play::new();
    let chat = |folder: &str, id: &str, text: String| { let d = p.root.join("home/.claude/projects").join(folder); fs::create_dir_all(&d).unwrap(); fs::write(d.join(format!("{id}.jsonl")), text).unwrap(); };
    let app = |id: &str, origin: &str, cwd: &str| p.app("Claude-Data/c", id, json!({ "cliSessionId": id, "sessionId": format!("local_{id}"), "title": format!("Chat {id}"), "cwd": cwd, "originCwd": origin }));
    // Two threads of one Claude project, in different folders. One project has a quote and a backslash in its name.
    chat("p", "a", where_told("Garden plans", "chan_1") + &reply_in("a1", 600, "C:\\Work")); chat("q", "b", where_told("Garden plans", "chan_1") + &reply_in("b1", 200, "D:\\Else"));
    chat("p", "c", where_told("My \"big\" a\\b \u{e5}", "chan_2") + &reply_in("c1", 50, "C:\\Work"));
    // A chat of its own, that talks about another project's words.
    chat("p", "d", json!({ "type": "user", "cwd": "C:\\Work", "message": { "content": where_told("Not this", "chan_9") }, "timestamp": t(-3.0) }).to_string() + "\n" + &reply_in("d1", 100, "C:\\Work"));
    chat("p", "d2", json!({ "type": "other", "text": where_told("Not this", "chan_9") }).to_string() + "\n" + &reply_in("d3", 7, "c:\\work\\"));
    // Worktrees, folders with one name, no folder.
    chat("r", "e", reply_in("e1", 30, "C:\\Shop\\.claude\\worktrees\\new-look")); app("e", "", "");
    chat("r", "f", reply_in("f1", 20, "C:\\Trees\\new-look")); app("f", "C:\\Shop", "C:\\Trees\\new-look");
    chat("s", "g", reply_in("g1", 10, "D:\\Old\\Shop")); chat("t", "h", reply_in("h1", 5, "C:\\x\\scratch-workspaces\\y\\scratch-1"));
    // At work before its first reply.
    chat("p", "i", where_told("Garden plans", "chan_1")); app("i", "C:\\Work", "C:\\Work");
    p.live("i", "busy", 0.0, 0.0, 50.0, 60.0);
    let shot = p.read();
    let all = shot.projects();
    let at = |id: &str| -> &Project { let mut on = all.iter().filter(|p| p.chats.iter().any(|c| c.id == id)); let p = on.next().unwrap(); assert!(on.next().is_none()); p };
    assert_eq!((&at("a").key, at("a").name.as_str(), at("a").tokens()), (&at("b").key, "Garden plans", 800), "threads of one Claude project are together, whatever their folder");
    assert_eq!((&at("i").key, at("a").busy()), (&at("a").key, 1), "also one at work before its first reply");
    assert_eq!(at("c").name, "My \"big\" a\\b \u{e5}");
    assert_eq!((at("d").name.as_str(), &at("d").key, at("d").chats.len()), ("Work", &at("d2").key, 2), "other chats go by folder, and quoted words name no project");
    assert_eq!((&at("e").key, at("e").name.as_str(), at("g").name.as_str(), at("h").name.as_str()), (&at("f").key, "Shop (C:)", "Shop (Old)", "No project"));
    assert_eq!((all.iter().map(|p| p.chats.len()).sum::<usize>(), all.iter().map(|p| p.tokens()).sum::<i64>(), all.iter().map(|p| p.total_tokens()).sum::<i64>()), (shot.chats.len(), 1022, 1022), "nothing is lost");
    assert!(all.windows(2).all(|p| p[0].window_tokens() >= p[1].window_tokens()), "most used first");
    assert_eq!(at("a").percent, Some(39), "800 of 1022 tokens at 50% used");

    let told = answer(&shot);
    assert!(told.contains("\"project\":\"Garden plans\"") && !told.contains("chan_") && !told.contains("Trees") && !told.contains(":\\\\"), "other PCs get a project's name, never its folder");
    let told: Value = serde_json::from_str(&told).unwrap();
    assert_eq!(told.as_object().unwrap().keys().collect::<Vec<_>>(), ["chats", "counts", "limitsAt", "limits"]);
    assert_eq!(told["chats"][0].as_object().unwrap().keys().collect::<Vec<_>>(), ["id", "title", "project", "tokens", "windowTokens", "windowCost", "totalTokens", "lastAt", "status"]);
    assert_eq!((told["counts"].as_str(), told["limits"][0]["percentUsed"].as_i64(), time::parse(told["limits"][0]["resetsAt"].as_str().unwrap()), told["chats"][0]["windowCost"].is_i64()), (Some("all"), Some(50), shot.five().unwrap().resets_at, true));
}

#[test]
fn other_pcs() {
    let p = Play::new();
    p.write("a", r("m", -1.0, 1000));
    let c = |id: &str, more: Value| { let mut c = json!({ "id": id, "title": "one  two", "lastAt": ms(-1.0), "tokens": 9, "totalTokens": 99, "windowTokens": 5 }); for (k, v) in more.as_object().unwrap() { c[k] = v.clone(); } c };
    let others = [json!({ "pc": "B", "at": ms(0.0), "counts": "all", "limitsAt": ms(-1.0), "limits": limits(0.0, 40.0, 60.0)["limits"], "chats": [c("b1", json!({ "status": "waiting", "windowCost": 7, "project": "Site" })), c("a", json!({})), c("old", json!({ "lastAt": ms(-1500.0) }))] }),
        json!({ "pc": "C", "at": ms(-2.0), "chats": [c("c1", json!({ "status": "busy" })), c("c2", json!({}))] })];
    let s = p.reader().read(&others);
    assert_eq!(five(&s), Some(40.0), "another PC's newer reading of the limits counts");
    assert_eq!(s.chats.iter().map(|c| format!("{}{}", c.pc.as_deref().unwrap_or(""), c.id)).collect::<Vec<_>>(), ["a", "Bb1", "Cc1", "Cc2"]);
    assert_eq!((s.pcs.len(), s.old_pcs.len(), s.old_pcs.contains("C")), (2, 1, true));
    let (b, c) = (&s.chats[1], &s.chats[2]);
    assert_eq!((b.title.as_str(), b.project.as_deref(), b.window_cost, b.is_waiting, b.doing.join("/")), ("one two", Some("Site"), 7.0, true, "Waiting for you on B".into()));
    let mine = &s.chats[0];
    assert_eq!((c.project.as_deref(), c.is_busy, c.window_cost), (None, false, 5.0 * (mine.window_cost / 1000.0)), "an old list: not at work, and its cost is as here");
    assert!(!answer(&s).contains("b1"), "their chats are not told on");
}

#[test]
fn files_made_and_changed() {
    let p = Play::new();
    let at = std::env::current_dir().unwrap();
    if at.components().any(|c| c.as_os_str() == ".claude") { eprintln!("not tested: files under a .claude folder never show"); return; }
    // Two real files that are only looked at, and three that must not show.
    let (one, two) = (at.join("Cargo.toml").to_string_lossy().into_owned(), at.join("src").join("lib.rs").to_string_lossy().into_owned());
    let own = p.root.join("home/.claude/projects/p/a.jsonl").to_string_lossy().into_owned();
    let row = |path: &str, how: &str, min: f64| json!({ "type": "user", "message": { "content": [{ "type": "tool_result" }] }, "timestamp": t(min), "toolUseResult": { "type": how, "filePath": path, "structuredPatch": [] } }).to_string() + "\n";
    let gone = at.join("gone").to_string_lossy().into_owned();
    p.write("a", r("m", -1.0, 10) + &row(&one, "create", -9.0) + &row(&one, "update", -8.0) + &row(&two, "update", -3.0) + &row(&gone, "create", -1.0) + &row(&own, "create", -1.0) + &row(&at.to_string_lossy(), "create", -1.0));
    p.write("b", r("n", -1.0, 10) + &row(&if cfg!(windows) { one.to_uppercase() } else { one.clone() }, "update", -7.0) + &row(&two, "update", -3000.0));
    let s = p.read();
    assert_eq!(s.files.iter().map(|f| (f.path.to_lowercase(), f.is_made, f.chats.len())).collect::<Vec<_>>(), [(two.to_lowercase(), false, 1), (one.to_lowercase(), true, 2)], "newest first");
}

#[test]
fn nothing_there() {
    let s = ClaudeReader::new("no-such-folder", "", "", "no-such-folder").read(&[]);
    assert!(s.chats.is_empty() && s.limits.is_empty() && s.files.is_empty() && s.known.is_empty());
    let told: Value = serde_json::from_str(&answer(&s)).unwrap();
    assert_eq!(told["chats"], json!([]));
}
