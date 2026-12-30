//! The reader on made-up folders, with a made-up command for the limits. Nothing here touches the real app.
use overlay_antigravity::*;
use overlay_model::{time::{self, HOUR, MINUTE}, LimitsNeed, Provider, Snapshot};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}, thread, time::{Duration, Instant}};

struct Home(PathBuf);
impl Home {
    fn new() -> Home {
        static N: AtomicU32 = AtomicU32::new(0);
        // Not in the temp folder: files there are left out of the list.
        let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("home-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("antigravity/brain")).unwrap();
        Home(p)
    }
    fn chat(&self, id: &str, rows: &[Value]) {
        let p = self.0.join("antigravity/brain").join(id).join(".system_generated/logs");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("transcript.jsonl"), rows.iter().map(|r| r.to_string() + "\n").collect::<String>()).unwrap();
    }
    fn notes(&self) -> PathBuf { self.0.join("notes") }
    fn hear(&self, id: &str, root: &str, event: &str, folder: &str) { hear(&told(self, id, root, event, folder), &self.notes(), time::now()); }
    /// A program that keeps what it was asked, says these words and ends well or not.
    fn agy(&self, words: &str, is_well: bool) -> PathBuf {
        fs::write(self.0.join("said.txt"), words).unwrap();
        let (said, asked) = (self.0.join("said.txt"), self.0.join("asked.txt"));
        #[cfg(windows)]
        let (program, text) = (self.0.join("agy.cmd"), format!("@echo off\r\n>>\"{}\" echo %*\r\ntype \"{}\"\r\nexit /b {}\r\n", asked.display(), said.display(), !is_well as u8));
        #[cfg(not(windows))]
        let (program, text) = (self.0.join("agy"), format!("#!/bin/sh\necho \"$@\" >> '{}'\ncat '{}'\nexit {}\n", asked.display(), said.display(), !is_well as u8));
        fs::write(&program, text).unwrap();
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap(); }
        program
    }
    fn asked(&self) -> Vec<String> { fs::read_to_string(self.0.join("asked.txt")).unwrap_or_default().lines().map(|l| l.trim().to_string()).collect() }
}
impl Drop for Home { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn ask(ago: i64, text: &str) -> Value { json!({ "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": time::text(time::now() - ago), "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nx\n</ADDITIONAL_METADATA>") }) }
fn reply(step: i64, ago: i64, input: i64, cached: i64, output: i64) -> Value { json!({ "step_index": step, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": time::text(time::now() - ago), "model": "gemini-x", "input_tokens": input, "cache_read_tokens": cached, "output_tokens": output, "content": "x" }) }
/// What `agy usage --json` answers.
fn quota(left: f64, resets_in: i64) -> String { json!({ "conversation_id": "", "num_turns": 0, "command": { "name": "usage", "data": { "groups": [{ "name": "Gemini Models", "buckets": [
    { "id": "gemini-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 1, "reset_time": time::text(time::now() + 100 * HOUR) },
    { "id": "gemini-5h", "name": "x", "window": "5h", "remaining_fraction": left, "reset_time": time::text(time::now() + resets_in) }] }] } } }).to_string() }
/// Reads until it fits, as answers can come after the read that asked.
fn until(reader: &mut AntigravityReader, is_there: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let start = Instant::now();
    loop {
        let shot = reader.read(&[]);
        if is_there(&shot) { return shot; }
        assert!(start.elapsed() < Duration::from_secs(20), "it did not come: {shot:?}");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn tokens_and_files() {
    let home = Home::new();
    let made = home.0.join("made.txt");
    home.chat("a", &[ask(6 * HOUR, "Make   me a\nsite"), reply(1, 30 * HOUR, 1000, 0, 0), reply(2, 6 * HOUR, 100, 60, 10), reply(3, HOUR, 200, 0, 20),
        json!({ "step_index": 4, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": time::text(time::now()), "input_tokens": 0, "output_tokens": 0,
            "tool_calls": [{ "name": "write_to_file", "args": { "TargetFile": serde_json::to_string(made.to_str().unwrap()).unwrap() } }, { "name": "edit_file", "args": { "Path": home.0.join("gone.txt") } }] })]);
    fs::write(&made, "x").unwrap();
    home.chat("old", &[reply(1, 30 * HOUR, 5, 0, 5)]);
    // A copy of a chat: its old replies count once.
    thread::sleep(Duration::from_millis(30));
    let first = fs::read_to_string(home.0.join("antigravity/brain/a/.system_generated/logs/transcript.jsonl")).unwrap();
    home.chat("copy", &[]);
    fs::write(home.0.join("antigravity/brain/copy/.system_generated/logs/transcript.jsonl"), first + &reply(5, MINUTE, 7, 0, 0).to_string() + "\n").unwrap();
    for id in ["a", "old", "copy"] { home.hear(id, id, "PreInvocation", if id == "a" { "file:///c%3A/Work/one/site" } else { "file:///c%3A/Work/two/site" }); }
    home.hear("new", "new", "PreInvocation", "");
    let shot = AntigravityReader::new(&home.0, home.notes(), || None).read(&[]);
    let get = |id: &str| shot.chats.iter().find(|c| c.id == id).unwrap();
    let a = get("a");
    assert_eq!((a.title.as_str(), a.tokens, a.window_tokens, a.total_tokens, a.percent, a.window_cost), ("Make me a site", 330, 220, 1330, None, 320.0));
    assert_eq!((a.project.as_deref(), a.folder.as_deref(), a.is_busy, a.doing[0].as_str()), (Some("site (one)"), Some("C:\\Work\\one\\site"), true, "Edit gone.txt"));
    assert_eq!((get("copy").tokens, get("copy").total_tokens, get("copy").project.as_deref()), (7, 1337, Some("site (two)")));
    assert_eq!((get("new").title.as_str(), get("new").tokens, get("new").doing[0].as_str()), ("New chat", 0, "Thinking or writing"));
    assert!(a.color != get("copy").color && !a.can_take_prompts && shot.limits.is_empty());
    assert_eq!(shot.files.iter().map(|f| (Path::new(&f.path) == made, f.is_made, f.chats.len())).collect::<Vec<_>>(), [(true, true, 2)]);
}

#[test]
fn limits_from_the_official_command() {
    let home = Home::new();
    for (id, tokens) in [("a", 300), ("b", 200)] { home.chat(id, &[ask(MINUTE, id), reply(1, MINUTE / 2, tokens, 0, 0)]); home.hear(id, id, "Stop", ""); }
    let program = home.agy(&quota(0.6, 2 * HOUR), true);
    let file = home.0.join("limits.json");
    let reader = |p: &PathBuf| { let p = p.clone(); AntigravityReader::new(&home.0, home.notes(), move || Some(p.clone())).remember_in(&file) };
    // Not before the person connected Antigravity.
    let mut first = reader(&program);
    for _ in 0..5 { assert!(first.read(&[]).needs_plugin); thread::sleep(Duration::from_millis(20)); }
    assert!(home.asked().is_empty());

    connect(&home.0, Path::new("o.exe")).unwrap();
    let start = Instant::now();
    assert_eq!(first.read(&[]).limits_need, LimitsNeed::Wait);
    assert!(start.elapsed() < Duration::from_secs(1), "no read waits for the command");
    let shot = until(&mut first, |s| !s.limits.is_empty());
    assert_eq!((shot.five().unwrap().percent, shot.limits.len(), shot.limits_need), (40.0, 2, LimitsNeed::None));
    // Connected in the middle of the window: other chats may have used it too.
    assert!(shot.is_partial && shot.chats.iter().all(|c| c.percent.is_none()) && shot.share(shot.chats.iter(), time::now()).is_none());
    assert_eq!(shot.spent(shot.chats.iter(), time::now()), 500, "tokens are known");
    for _ in 0..20 { first.read(&[]); }
    assert_eq!(home.asked(), ["usage --json"], "only this command, and not at each read");

    // A window that began after that.
    let program = home.agy(&quota(0.6, 5 * HOUR + MINUTE), true);
    let mut later = reader(&program);
    assert_eq!(later.read(&[]).five().unwrap().percent, 40.0, "kept for the next start");
    let shot = until(&mut later, |s| !s.is_partial);
    assert!(shot.share(shot.chats.iter(), time::now()).is_some() && shot.chats.iter().all(|c| c.percent.is_some()));
}

#[test]
fn when_the_command_gives_nothing() {
    let home = Home::new();
    connect(&home.0, Path::new("o.exe")).unwrap();
    let mut none = AntigravityReader::new(&home.0, home.notes(), || None);
    assert_eq!(none.read(&[]).limits_need, LimitsNeed::Program);
    for (words, is_well) in [(quota(0.5, HOUR), false), ("Error: Please sign in".into(), true), (r#"{"status":"ERROR"}"#.into(), true), (String::new(), true)] {
        let program = home.agy(&words, is_well);
        let mut reader = AntigravityReader::new(&home.0, home.notes(), move || Some(program.clone()));
        let shot = until(&mut reader, |s| s.limits_need != LimitsNeed::Wait);
        assert!(shot.limits_need == LimitsNeed::Answer && shot.limits.is_empty(), "{words}");
        let count = home.asked().len();
        for _ in 0..10 { reader.read(&[]); }
        assert_eq!(home.asked().len(), count, "it waits before it tries again");
    }
    assert_eq!(usage::ask(&home.0.join("no such program"), &home.0, Duration::from_secs(1)), None);
}

#[cfg(unix)]
#[test]
fn a_command_that_hangs() {
    let home = Home::new();
    let program = home.agy("", true);
    fs::write(&program, "#!/bin/sh\nexec sleep 30\n").unwrap();
    let start = Instant::now();
    assert_eq!(usage::ask(&program, &home.0, Duration::from_millis(300)), None);
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// The key and the local server of the app are never to be used again: see docs/ANTIGRAVITY.md.
#[test]
fn nothing_of_the_key_is_left() {
    for f in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten() {
        let text = fs::read_to_string(f.path()).unwrap().to_lowercase();
        for word in ["csrf", "tcpstream", "127.0.0.1", "\"daemon\"", "language_server", "agentapi"] { assert!(!text.contains(word), "{word} in {:?}", f.path()); }
    }
}

/// What a hook gets on its stdin.
fn told(home: &Home, id: &str, root: &str, event: &str, folder: &str) -> String {
    json!({ "conversationId": id, "rootConversationId": root, "workspacePaths": [folder], "transcriptPath": home.0.join("antigravity/brain").join(id).join(".system_generated/logs/transcript.jsonl"), "hookEventName": event, "modelName": "gemini-x", "lastUserInput": "x" }).to_string()
}

#[test]
fn only_what_the_hooks_told() {
    let home = Home::new();
    let notes = home.0.join("notes");
    let folder = home.0.join("Shop");
    for (n, id) in ["a", "b", "child", "secret"].into_iter().enumerate() { home.chat(id, &[ask(MINUTE, id), reply(1, MINUTE, 100 * (n as i64 + 1), 0, 10)]); }
    let mut reader = AntigravityReader::new(&home.0, &notes, || None);
    let shot = reader.read(&[]);
    assert!(shot.chats.is_empty() && shot.needs_plugin);

    assert!(connect(&home.0.join("nothing"), Path::new("x.exe")).is_err() && !is_connected(&home.0));
    connect(&home.0, Path::new("C:\\My apps\\o.exe")).unwrap();
    let hooks: Value = serde_json::from_str(&fs::read_to_string(home.0.join("config/plugins/usability-overlay/hooks.json")).unwrap()).unwrap();
    for event in ["SessionStart", "PreInvocation", "Stop"] { assert_eq!(hooks["usability-overlay"][event][0]["command"], "\"C:\\My apps\\o.exe\" --antigravity-hook"); }
    let at = folder.to_string_lossy();
    hear(&told(&home, "a", "a", "PreInvocation", &at), &notes, time::now());
    hear(&told(&home, "child", "a", "Stop", &at), &notes, time::now());
    hear(&told(&home, "b", "b", "Stop", ""), &notes, time::now());
    hear("nonsense", &notes, time::now());
    let shot = reader.read(&[]);
    assert!(!shot.needs_plugin && shot.limits.is_empty());
    assert_eq!(shot.chats.len(), 2, "a helper counts for its chat, and one that was not told of is not read");
    let get = |id: &str| shot.chats.iter().find(|c| c.id == id).unwrap();
    let (a, b) = (get("a"), get("b"));
    assert_eq!((a.title.as_str(), a.tokens, a.is_busy, a.can_stop, a.project.as_deref(), a.folder.as_deref()), ("a", 420, true, true, Some("Shop"), Some(&*at)));
    assert_eq!((b.is_busy, b.project.as_deref(), b.helpers.len(), a.helpers.len()), (false, Some(""), 0, 1));
    hear(&told(&home, "a", "a", "Stop", &at), &notes, time::now());
    assert!(!reader.read(&[]).chats.iter().any(|c| c.is_busy));
    // Nothing in Antigravity's folder is looked at again until a hook tells of it.
    hear(&told(&home, "b", "b", "Stop", ""), &notes, time::now() - MINUTE);
    let tokens = |reader: &mut AntigravityReader| reader.read(&[]).chats.iter().find(|c| c.id == "b").unwrap().tokens;
    assert_eq!(tokens(&mut reader), 210);
    home.chat("b", &[ask(MINUTE, "b"), reply(1, MINUTE, 200, 0, 10), reply(2, MINUTE, 500, 0, 10)]);
    assert_eq!(tokens(&mut reader), 210);
    hear(&told(&home, "b", "b", "Stop", ""), &notes, time::now());
    assert_eq!(tokens(&mut reader), 720);
    // Said to work, and then nothing for long, as after a crash.
    hear(&told(&home, "a", "a", "PreInvocation", &at), &notes, time::now() - 20 * MINUTE);
    assert!(!reader.read(&[]).chats.iter().any(|c| c.is_busy));

    fs::write(home.0.join("config/plugins/usability-overlay/mine.txt"), "x").unwrap();
    disconnect(&home.0).unwrap();
    disconnect(&home.0).unwrap();
    assert!(!is_connected(&home.0) && home.0.join("config/plugins/usability-overlay/mine.txt").is_file());
    assert!(reader.read(&[]).needs_plugin);
}
