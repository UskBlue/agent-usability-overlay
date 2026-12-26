//! The reader on made-up folders, with a made-up server. Nothing here touches the real app.
use overlay_antigravity::*;
use overlay_model::{time::{self, HOUR, MINUTE}, FullAt, Provider, Snapshot};
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::{Path, PathBuf}, sync::{atomic::{AtomicU32, Ordering}, Arc, Mutex}, thread, time::{Duration, Instant}};

const TOKEN: &str = "made-up-token";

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
    fn server(&self, name: &str, port: u16) {
        fs::create_dir_all(self.0.join("antigravity/daemon")).unwrap();
        fs::write(self.0.join("antigravity/daemon").join(name), json!({ "pid": 1, "httpPort": port, "httpsPort": 1, "lsVersion": "x", "csrfToken": TOKEN }).to_string()).unwrap();
    }
    fn project(&self, id: &str, name: &str, uri: &str) {
        fs::create_dir_all(self.0.join("config/projects")).unwrap();
        fs::write(self.0.join("config/projects").join(format!("{id}.json")), json!({ "id": id, "name": name, "projectResources": { "resources": [{ "folderUri": uri }] } }).to_string()).unwrap();
    }
}
impl Drop for Home { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn ask(ago: i64, text: &str) -> Value { json!({ "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "created_at": time::text(time::now() - ago), "content": format!("<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nx\n</ADDITIONAL_METADATA>") }) }
fn reply(step: i64, ago: i64, input: i64, cached: i64, output: i64) -> Value { json!({ "step_index": step, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": time::text(time::now() - ago), "model": "gemini-x", "input_tokens": input, "cache_read_tokens": cached, "output_tokens": output, "content": "x" }) }
fn conv(id: &str, title: &str, project: &str, state: &str) -> Value { json!({ "id": id, "metadata": { "createTime": time::text(time::now()), "projectId": project, "rootConversationId": id }, "annotations": {}, "state": { "summary": title, "runState": state, "updateTime": time::text(time::now()) } }) }

type Handler = dyn Fn(&str, &Value) -> (u16, String) + Send + Sync;
/// Answers in one part or in pieces, by turns, and only to the right key. Returns its port and the methods that were asked for.
fn serve(answer: impl Fn(&str, &Value) -> (u16, String) + Send + Sync + 'static) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (seen, answer): (_, Arc<Handler>) = (asked.clone(), Arc::new(answer));
    thread::spawn(move || for (n, stream) in listener.incoming().flatten().enumerate() {
        let (seen, answer) = (seen.clone(), answer.clone());
        thread::spawn(move || {
            let mut from = BufReader::new(stream.try_clone().unwrap());
            let (mut head, mut line) = (Vec::new(), String::new());
            while from.read_line(&mut line).unwrap_or(0) > 2 { head.push(line.trim_end().to_string()); line.clear(); }
            let get = |k: &str| head.iter().find_map(|h| h.split_once(": ").filter(|h| h.0.eq_ignore_ascii_case(k))).map(|h| h.1.to_string()).unwrap_or_default();
            let mut body = vec![0; get("content-length").parse().unwrap_or(0)];
            from.read_exact(&mut body).unwrap();
            let method = head[0].split(' ').nth(1).unwrap().rsplit('/').next().unwrap().to_string();
            seen.lock().unwrap().push(method.clone());
            let is_right = get("x-antigravity-csrf-token") == TOKEN && get("connect-protocol-version") == "1" && get("content-type") == "application/json" && head[0].starts_with("POST /");
            let (status, text) = if is_right { answer(&method, &serde_json::from_slice(&body).unwrap()) } else { (403, "{}".into()) };
            let mut out = stream;
            let _ = if n % 2 == 0 { write!(out, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\n\r\n{text}", text.len()) } else {
                let (a, b) = text.as_bytes().split_at(text.len() / 2);
                let piece = |b: &[u8]| if b.is_empty() { String::new() } else { format!("{:x};x=y\r\n{}\r\n", b.len(), String::from_utf8_lossy(b)) };
                write!(out, "HTTP/1.1 {status} X\r\nTransfer-Encoding: chunked\r\n\r\n{}{}0\r\n\r\n", piece(a), piece(b))
            };
        });
    });
    (port, asked)
}
fn quota(left: f64) -> String { json!({ "response": { "groups": [{ "displayName": "Gemini Models", "buckets": [
    { "bucketId": "gemini-weekly", "displayName": "Weekly Limit Remaining", "window": "weekly", "remainingFraction": 1, "resetTime": time::text(time::now() + 100 * HOUR) },
    { "bucketId": "gemini-5h", "displayName": "x", "window": "5h", "remainingFraction": left, "resetTime": time::text(time::now() + 2 * HOUR) }] }] } }).to_string() }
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
fn without_a_server() {
    let home = Home::new();
    home.chat("a", &[ask(6 * HOUR, "Make   me a\nsite"), reply(1, 30 * HOUR, 1000, 0, 0), reply(2, 6 * HOUR, 100, 60, 10), reply(3, HOUR, 200, 0, 20)]);
    home.chat("old", &[reply(1, 30 * HOUR, 5, 0, 5)]);
    // A copy of a chat: its old replies count once.
    thread::sleep(Duration::from_millis(30));
    let first = fs::read_to_string(home.0.join("antigravity/brain/a/.system_generated/logs/transcript.jsonl")).unwrap();
    home.chat("copy", &[]);
    fs::write(home.0.join("antigravity/brain/copy/.system_generated/logs/transcript.jsonl"), first + &reply(4, MINUTE, 7, 0, 0).to_string() + "\n").unwrap();
    let mut reader = AntigravityReader::new(&home.0, "").with_key();
    let shot = reader.read(&[]);
    assert_eq!(shot.chats.len(), 2, "one without a reply in a day is left out");
    let a = &shot.chats[0];
    assert_eq!((a.id.as_str(), a.title.as_str(), a.tokens, a.window_tokens, a.total_tokens), ("a", "Make me a site", 330, 220, 1330));
    assert_eq!((a.percent, a.is_busy, a.project.as_deref(), a.window_cost), (None, false, None, 320.0));
    assert_eq!((shot.chats[1].tokens, shot.chats[1].total_tokens), (7, 1337));
    assert!(shot.limits.is_empty() && shot.known.len() == 2 && a.color != shot.chats[1].color && a.doing.is_empty());
    assert!(AntigravityReader::new(home.0.join("nothing"), "").with_key().read(&[]).chats.is_empty());
}

#[test]
fn with_a_server() {
    let home = Home::new();
    let made = home.0.join("made.txt");
    let call = json!({ "step_index": 2, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": time::text(time::now()), "input_tokens": 300, "output_tokens": 0,
        "tool_calls": [{ "name": "write_to_file", "args": { "TargetFile": serde_json::to_string(made.to_str().unwrap()).unwrap() } }, { "name": "edit_file", "args": { "Path": home.0.join("gone.txt") } }] });
    home.chat("a", &[ask(MINUTE, "first words"), reply(1, MINUTE, 100, 0, 0), call]);
    fs::write(&made, "x").unwrap();
    home.chat("b", &[ask(MINUTE, "b"), reply(1, MINUTE / 2, 400, 0, 0)]);
    home.chat("child", &[reply(1, MINUTE, 200, 0, 0)]);
    home.project("p1", "Site", "file:///c%3A/Work/one/site");
    home.project("p2", "site", "file:///c%3A/Work/two/site");
    let (port, asked) = serve(|method, body| match method {
        "ListConversations" if body["pageToken"] == "2" => (200, json!({ "conversations": [conv("b", "Bee", "p2", "RUN_STATE_IDLE"), conv("quiet", "Quiet", "gone", "RUN_STATE_IDLE")] }).to_string()),
        "ListConversations" => (200, json!({ "conversations": [conv("a", "Ay é", "p1", "RUN_STATE_RUNNING"), conv("new", "", "p1", "RUN_STATE_RUNNING")], "nextPageToken": "2" }).to_string()),
        "GetConversation" if body["conversationId"] == "child" => { let mut c = conv("child", "Agent", "p1", "RUN_STATE_IDLE"); c["metadata"]["parentConversationId"] = "a".into(); c["metadata"]["rootConversationId"] = "a".into(); (200, c.to_string()) }
        "RetrieveUserQuotaSummary" => (200, quota(0.6)),
        _ => (404, "{}".into()),
    });
    home.server("hub_1.json", port);
    let file = home.0.join("limits.json");
    let mut reader = AntigravityReader::new(&home.0, "").with_key().remember_in(&file);
    let shot = until(&mut reader, |s| !s.limits.is_empty() && !s.chats.iter().any(|c| c.id == "child"));
    assert_eq!(shot.five().unwrap().percent, 40.0);
    assert!(matches!(shot.full_at, FullAt::Lasts | FullAt::At(_)));
    let get = |id: &str| shot.chats.iter().find(|c| c.id == id).unwrap();
    let (a, b, new) = (get("a"), get("b"), get("new"));
    assert_eq!((a.title.as_str(), a.tokens, a.percent, a.is_busy, a.doing[0].as_str()), ("Ay é", 600, Some(24), true, "Edit gone.txt"));
    assert_eq!((a.project.as_deref(), a.project_id.as_deref(), a.folder.as_deref()), (Some("Site (one)"), Some("p1"), Some("C:\\Work\\one\\site")));
    assert_eq!((b.title.as_str(), b.percent, b.is_busy, b.project.as_deref(), b.doing[0].as_str()), ("Bee", Some(16), false, Some("site (two)"), "Last request: 400, about 16%"));
    assert_eq!((new.title.as_str(), new.tokens, new.is_busy, new.doing[0].as_str()), ("New chat", 0, true, "Thinking or writing"));
    assert_eq!(shot.files.iter().map(|f| (Path::new(&f.path) == made, f.is_made, f.chats.join(","))).collect::<Vec<_>>(), [(true, true, "a".to_string())]);
    assert!(shot.known.iter().any(|c| c.id == "quiet") && !shot.known.iter().any(|c| c.id == "child"));
    assert!(!a.can_take_prompts);
    // Reads in a row do not ask again.
    let count = asked.lock().unwrap().len();
    for _ in 0..20 { reader.read(&[]); }
    assert!(asked.lock().unwrap().len() <= count + 5);
    assert!(!fs::read_to_string(&file).unwrap().contains(TOKEN));
    assert_eq!(AntigravityReader::new(home.0.join("nothing"), "").with_key().remember_in(&file).read(&[]).five().unwrap().percent, 40.0, "kept for the next start");
}

#[test]
fn odd_servers() {
    // The limits are odd or slow: the chats still come, and no read waits long.
    let home = Home::new();
    home.chat("a", &[reply(1, MINUTE, 100, 0, 0)]);
    let (port, _) = serve(|method, _| match method {
        "ListConversations" => (200, json!({ "conversations": [conv("a", "Ay", "", "RUN_STATE_IDLE"), 5, {}] }).to_string()),
        _ => { thread::sleep(Duration::from_secs(2)); (200, "[\"odd\"]".into()) }
    });
    // A note that stayed behind, of a server that is gone.
    home.server("a.json", port);
    let dead = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    thread::sleep(Duration::from_millis(30));
    home.server("b.json", dead);
    fs::write(home.0.join("antigravity/daemon/c.json"), "{ half").unwrap();
    let mut reader = AntigravityReader::new(&home.0, "").with_key();
    let start = Instant::now();
    reader.read(&[]);
    assert!(start.elapsed() < Duration::from_millis(600), "{:?}", start.elapsed());
    let shot = until(&mut reader, |s| s.chats[0].title == "Ay");
    assert!(shot.limits.is_empty() && shot.chats[0].percent.is_none() && shot.chats[0].project.as_deref() == Some(""));
    // Refused, broken and endless answers are errors, not panics, and never hold the key.
    for text in ["", "HTTP/1.1 200 OK\r\n", "HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\n{}", "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\nzz\r\n", "HTTP/1.1 500 X\r\n\r\n{}", "junk\r\n\r\n", "HTTP/1.1 200 OK\r\n\r\nnot json"] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(listener.local_addr().unwrap().port(), TOKEN).unwrap();
        thread::spawn(move || { let (mut s, _) = listener.accept().unwrap(); let _ = s.read(&mut [0; 4096]); let _ = s.write_all(text.as_bytes()); let _ = s.shutdown(std::net::Shutdown::Write); thread::sleep(Duration::from_millis(100)); });
        let error = server.send(&new_conversation(&Default::default()), Duration::from_secs(2)).unwrap_err();
        assert!(!error.to_string().contains(TOKEN), "{text}");
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let silent = Server::new(listener.local_addr().unwrap().port(), TOKEN).unwrap();
    let start = Instant::now();
    assert!(silent.send(&new_conversation(&Default::default()), Duration::from_millis(200)).is_err() && start.elapsed() < Duration::from_secs(1));
    assert!(Server::new(1, "a\r\nb").is_none() && Server::new(1, "").is_none());
    assert_eq!(format!("{silent:?}"), format!("Server {{ port: {}, token: Token(hidden) }}", silent.port));
}

#[test]
fn sending() {
    let (port, _) = serve(|method, body| if method == "CreateConversation" { (200, json!({ "conversation": { "id": "n" }, "got": body }).to_string()) } else { (404, "{}".into()) });
    let server = Server::new(port, TOKEN).unwrap();
    let call = new_conversation(&NewConversation { prompt: "Hi \"you\"".into(), project_id: "p".into(), ..Default::default() });
    let answer = server.send(&call, Duration::from_secs(2)).unwrap();
    assert_eq!(answer, json!({ "conversation": { "id": "n" }, "got": { "projectId": "p", "prompt": [{ "text": "Hi \"you\"" }] } }));

    let home = Home::new();
    assert!(send_message(&home.0, &server, "id-1", "x").is_err(), "no command there");
    let program = home.0.join("my app").join(if cfg!(windows) { "language_server.exe" } else { "language_server" });
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::create_dir_all(home.0.join("antigravity/bin")).unwrap();
    fs::write(&program, "").unwrap();
    fs::write(home.0.join("antigravity/bin/agentapi.bat"), format!("@echo off\r\n\"{}\" agentapi %*\r\n", program.display())).unwrap();
    let text = "a & calc %PATH% \"q\" \\\nnext";
    let message = send_message(&home.0, &server, "id-1", text).unwrap();
    assert_eq!((message.program(), message.args()), (program, ["agentapi", "send-message", "--as-user", "id-1", text].map(String::from).to_vec()));
    assert!(!format!("{message:?}").contains(TOKEN));
    assert_eq!(send_message(&home.0, &server, "id-1", "--help").unwrap().args()[4], " --help");
    for (id, text) in [("", "x"), ("-x", "x"), ("a b", "x"), ("id", " "), ("id", "a\0b"), ("id", &"x".repeat(30_001))] { assert!(send_message(&home.0, &server, id, text).is_err()); }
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
    // A server that must never be asked.
    let (port, asked) = serve(|_, _| (200, quota(0.5)));
    home.server("hub.json", port);
    let mut reader = AntigravityReader::new(&home.0, &notes);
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
    assert!(asked.lock().unwrap().is_empty(), "the server was never asked");

    fs::write(home.0.join("config/plugins/usability-overlay/mine.txt"), "x").unwrap();
    disconnect(&home.0).unwrap();
    disconnect(&home.0).unwrap();
    assert!(!is_connected(&home.0) && home.0.join("config/plugins/usability-overlay/mine.txt").is_file());
    assert!(reader.read(&[]).needs_plugin);
}
