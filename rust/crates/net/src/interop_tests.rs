// The Rust side against the C# original itself, over 127.0.0.1 and in both directions. The original is compiled from its own sources, unchanged,
// with the compiler that comes with Windows; tests/csharp/Harness.cs only passes on what is asked here. OVERLAY_CSHARP: another folder with the sources.
use crate::{js, link::Peer, list, pcs, repo::Repo, testing::*, update, Link, Net, Pcs};
use overlay_model::{json::{items, num, str}, time, Snapshot};
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, ChildStdout, Command, Stdio}, sync::OnceLock, time::Duration};

fn encode(b: &[u8]) -> String {
    const L: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i > c.len() { '=' } else { L[(n >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}
fn decode(s: &str) -> Vec<u8> {
    let (mut all, mut n, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        n = n << 6 | match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, _ => 63 } as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; all.push((n >> bits) as u8); }
    }
    all
}

fn exe() -> &'static Path {
    static EXE: OnceLock<PathBuf> = OnceLock::new();
    EXE.get_or_init(|| {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let from = std::env::var_os("OVERLAY_CSHARP").map(PathBuf::from).unwrap_or_else(|| here.join("../../../files/app"));
        let net = Path::new(&std::env::var_os("WINDIR").unwrap()).join("Microsoft.NET/Framework64/v4.0.30319");
        // Beside the test itself, so it stays in the target folder. Those of earlier runs go.
        let to = std::env::current_exe().unwrap().with_file_name(format!("harness-{}.exe", std::process::id()));
        for f in fs::read_dir(to.parent().unwrap()).unwrap().flatten() { if f.file_name().to_string_lossy().starts_with("harness-") { let _ = fs::remove_file(f.path()); } }
        let mut csc = Command::new(net.join("csc.exe"));
        csc.args(["/nologo", "/codepage:65001", "/target:exe", "/main:Harness"]).arg(format!("/out:{}", to.display()));
        for r in ["WPF/PresentationFramework", "WPF/PresentationCore", "WPF/WindowsBase", "WPF/UIAutomationClient", "WPF/UIAutomationTypes", "System.Xaml", "System.Web.Extensions", "System.IO.Compression", "System.IO.Compression.FileSystem"] { csc.arg(format!("/r:{}", net.join(format!("{r}.dll")).display().to_string().replace('/', "\\"))); }
        for s in ["ClaudeUsage", "Buttons", "Look", "Extras", "Update", "Pcs"] { csc.arg(from.join(format!("{s}.cs")).canonicalize().expect("the C# sources").to_str().unwrap().trim_start_matches("\\\\?\\")); }
        let done = csc.arg(here.join("tests\\csharp\\Harness.cs")).output().expect("csc.exe");
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
        to
    })
}

struct Sharp { run: Child, to: ChildStdin, from: BufReader<ChildStdout> }
impl Sharp {
    fn new() -> Sharp {
        let mut run = Command::new(exe()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (to, from) = (run.stdin.take().unwrap(), BufReader::new(run.stdout.take().unwrap()));
        Sharp { run, to, from }
    }
    fn say(&mut self, words: &[&str]) -> String {
        writeln!(self.to, "{}", words.iter().map(|w| encode(w.as_bytes())).collect::<Vec<_>>().join(" ")).unwrap();
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        String::from_utf8(decode(line.trim())).unwrap()
    }
    fn ask(&mut self, words: &[&str]) -> String { let said = self.say(words); said.strip_prefix("ok ").unwrap_or_else(|| panic!("{} said: {said}", words[0])).to_string() }
    fn json(&mut self, words: &[&str]) -> Value { js::parse(&self.ask(words), usize::MAX).unwrap() }
}
impl Drop for Sharp { fn drop(&mut self) { let _ = self.run.kill(); let _ = self.run.wait(); } }

/// Alike, with 5 and 5.0 the same.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => { let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap()); x == y || (x - y).abs() <= x.abs() * 1e-14 }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| a.0 == b.0 && same(a.1, b.1)), // Also in the same order.
        _ => a == b,
    }
}
fn chats(l: &[Value]) -> String { l.iter().map(|l| format!("{}:{}", str(l, "pc"), items(l, "chats").iter().map(|c| str(c, "title")).collect::<Vec<_>>().join("+"))).collect::<Vec<_>>().join(",") }
fn strange() -> String { json!({ "counts": "all", "chats": [{ "id": "1", "title": "Åsa's <\"plan\"> & 漢字 😀 \u{2028}\\ \t", "tokens": 5, "windowCost": 1.5 }] }).to_string() }
const STRANGE: &str = "Åsa's <\"plan\"> & 漢字 😀 \u{2028}\\ \t";

#[test]
fn by_hand_both_ways() {
    let (mut cs, dir, a, b) = (Sharp::new(), Folder::new(), free(), free());
    let code = Pcs::new_code();
    let rust = Pcs::on(dir.at("r.json"), "RUST", LO, a, b);
    rust.set_code(&code);
    rust.set_answer(strange());
    rust.turn();
    cs.ask(&["pcs", dir.at("c.json").to_str().unwrap(), "SHARP", &b.to_string(), &a.to_string()]);
    cs.ask(&["code", &rust.code()]);
    cs.ask(&["answer", &strange()]);

    // The C# one asks, this one answers.
    assert!(cs.ask(&["add", "127.0.0.1"]).starts_with("Connected to RUST."));
    let theirs = cs.json(&["others"]);
    assert_eq!(chats(theirs.as_array().unwrap()), format!("RUST:{STRANGE}"));
    assert_eq!(chats(&rust.others(time::now())), format!("SHARP:{STRANGE}"));

    // This one asks, the C# one answers.
    cs.ask(&["turn"]);
    cs.ask(&["answer", r#"{"chats":[{"title":"Second"}]}"#]);
    assert_eq!(rust.add("127.0.0.1").unwrap(), "Connected to SHARP. Both PCs now show each other's chats.");
    assert_eq!(chats(&rust.others(time::now())), "SHARP:Second");

    // The most that goes: a list of nearly the largest size, each way.
    let long = json!({ "chats": [{ "title": "Long" }], "more": "é".repeat(500_000) }).to_string();
    rust.set_answer(long.clone());
    cs.ask(&["answer", &long]);
    rust.add("127.0.0.1").unwrap();
    cs.ask(&["add", "127.0.0.1"]);
    assert_eq!((chats(&rust.others(time::now())).as_str(), chats(cs.json(&["others"]).as_array().unwrap()).as_str()), ("SHARP:Long", "RUST:Long"));

    // Other codes, either way.
    rust.set_code(&Pcs::new_code());
    assert!(rust.add("127.0.0.1").unwrap_err().0.contains("code is different"));
    assert!(cs.say(&["add", "127.0.0.1"]).contains("code is different"));
    assert!(rust.others(time::now()).is_empty());
    // With one name, each finds itself.
    let me = Pcs::on("", "sharp", LO, 0, b);
    me.set_code(&code);
    assert_eq!(me.add("127.0.0.1").unwrap_err().0, "That is this PC");

    // The settings of either are read by the other.
    let kept = Pcs::on(dir.at("c.json"), "X", LO, 0, 0);
    assert!(kept.code() == code_shown(&code) && kept.all()[0].name == "RUST" && kept.all()[0].address == "127.0.0.1");
    cs.ask(&["pcs", dir.at("r.json").to_str().unwrap(), "Y", "0", "0"]);
    assert_eq!((cs.ask(&["all"]), cs.ask(&["code", ""])), ("127.0.0.1=SHARP".into(), String::new()));
    let (mine, theirs) = (fs::read_to_string(dir.at("r.json.old")).unwrap(), fs::read_to_string(dir.at("c.json")).unwrap());
    assert_eq!(mine.replace(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit(), "").len(), theirs.replace(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit(), "").len(), "written alike");
}
fn code_shown(code: &str) -> String { let p = Pcs::on("", "", LO, 0, 0); p.set_code(code); p.code() }

#[test]
fn tailscale_both_ways() {
    let (mut cs, dir, port) = (Sharp::new(), Folder::new(), free());
    let net = || Net { me: Some(LO), peers: vec![Peer { name: "SHARP".into(), address: LO }] };
    let rust = Link::new(move || Some(net()), port, dir.at("off-r"));
    cs.ask(&["link", &port.to_string(), dir.at("off-c").to_str().unwrap(), "RUST"]);

    // The C# one listens. A turn of this one can't have the port then, and asks.
    cs.ask(&["linkAnswer", &strange()]);
    cs.ask(&["linkListen"]);
    rust.start();
    assert!(until(5.0, || !rust.others(time::now()).is_empty()));
    assert_eq!(chats(&rust.others(time::now())), format!("SHARP:{STRANGE}"));

    // Then this one listens, once the port is free.
    cs.ask(&["linkStop"]);
    rust.set_answer(strange());
    assert!(until(12.0, || { cs.say(&["linkAsk"]); cs.json(&["linkOthers"]) != json!([]) }));
    assert_eq!(chats(cs.json(&["linkOthers"]).as_array().unwrap()), format!("RUST:{STRANGE}"));
}

#[test]
fn sealed_alike() {
    let (mut cs, code) = (Sharp::new(), Pcs::new_code());
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let bytes = |s: &str| (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>();
    let both: Vec<u8> = (0..64).collect();
    for what in ["ask", "answer"] {
        for text in ["", "x", "exactly 16 bytes", STRANGE, &"long ".repeat(5000)] {
            let mine = pcs::seal(&code, what, &both, text);
            assert_eq!(cs.ask(&["open", &code, what, &hex(&both), &hex(&mine)]), text);
            let theirs = bytes(&cs.ask(&["seal", &code, what, &hex(&both), text]));
            assert_eq!(theirs.len(), mine.len());
            assert_eq!(pcs::open(&code, what, &both, &theirs).unwrap().unwrap(), text);
            assert!(pcs::open(&code, if what == "ask" { "answer" } else { "ask" }, &both, &theirs).unwrap().is_none(), "one can't stand in for the other");
        }
    }
    assert_eq!(cs.ask(&["open", &code, "ask", &hex(&[9; 64]), &hex(&pcs::seal(&code, "ask", &both, "x"))]), "null");
}

#[test]
fn understood_alike() {
    let mut cs = Sharp::new();
    let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    let wide = |n: usize| format!("{{{}}}", (0..n).map(|i| format!("\"k{i}\":1")).collect::<Vec<_>>().join(","));
    for text in ["", " ", "null", "[]", "{}", "{ }", "[ ]", "5", "-5", "+5", "1.5", "1e3", "1E-3", "1e300", "1e400", "9e18", "9223372036854775807", "123456789012345678901234", "true", "True", "nul", "x", "[1,]", "[,1]", "[1 2]", "{\"a\":1,}",
        "{\"a\"}", "{:1}", "{a:1}", "{'a':'b'}", "{\"a\":1,\"a\":2}", "\"\\u00e5\\ud83d\\ude00\\/\\'\"", "\"\\x\"", "\"\\u12\"", "\"open", "[1] 2", "\u{a0}[1]", "\"a\nb\"", "{\"a\":{\"b\":[1,{\"c\":null}]}}", "inf", "nan", "-", ".", "1.", ".5", "--1",
        "\"<>&'\\u0001\\u007f\\u0085\\u2028\\u2029\\b\\f\\n\\r\\t\\\\\\\"é漢😀\"", &deep(50), &deep(99), &deep(100), &deep(101), &wide(3000), &" ".repeat(1024 * 1024 + 1)] {
        let (theirs, mine) = (cs.say(&["json", text]), js::parse(text, 1024 * 1024));
        let short: String = text.chars().take(60).collect();
        match theirs.strip_prefix("ok ") {
            Some(t) => {
                let mine = mine.unwrap_or_else(|| panic!("only the C# one takes {short}"));
                assert!(same(&js::parse(t, usize::MAX).unwrap(), &mine), "{short}: {t} and {mine}");
                if text.len() != 24 && (!text.contains(['.', 'e', 'E']) || text.contains('"')) { assert_eq!(js::write(&mine), t, "written alike"); }
            }
            None => assert!(mine.is_none(), "only this one takes {short}: {theirs}"),
        }
    }
    let name = |n: usize| "x".repeat(n);
    for a in ["MY-PC", " a ", "http://a/", "https:\\\\a//", "http:a", "/a", "a\\", "-a", "a-", "a.b", "a_b", "é", "a b", "", "http://", "//http://a", &name(253), &name(254)] { assert_eq!(cs.ask(&["cleanAddress", a]), Pcs::clean_address(a).unwrap_or("null".into()), "{a}"); }
    let code = Pcs::new_code();
    for c in [&code[..], &code.to_lowercase(), &format!(" {}-\t{}", &code[..7], &code[7..]), &code[1..], "IIIIIIIIIIIIIIIIIIII", "ıııııııııııııııııııı"] { assert_eq!(cs.ask(&["cleanCode", c]), Pcs::clean_code(c).unwrap_or("null".into()), "{c}"); }
    for u in ["github.com/a/b", "HTTP://WWW.GitHub.com/a/b.git", "https://github.com/a/b/", "https://github.com/a/b//", "github.com/a/.git", "github.com/a/b.git.git", "github.com/a/b.GIT/", "github.com/a/..", "github.com/a/b/tree/x", "github.com/a/b/tree/x/y/", "github.com/a/b/tree/",
        "github.com/a/b/tree/x//", "github.com/a/b/tree/a%23b", "github.com/a/b/tree/a%20b", "github.com/a/b/tree/a%zz", "github.com/a/b/tree/a..b", "github.com/a/b/tree/%2e%2e", "github.com/a/b/TREE/é", "github.com/a/b/issues", "github.com/a/b?x=/y#z", "github.com/a/b.git/tree/x", "github.com/a_b/c", "github.com/a", "gitlab.com/a/b", "", "xhttps://github.com/a/b",
        &format!("github.com/{}/b", name(39)), &format!("github.com/{}/b", name(40)), &format!("github.com/a/{}", name(100)), &format!("github.com/a/{}.git", name(100)), &format!("github.com/a/{}", name(101)), &format!("github.com/a/b/tree/{}", name(200)), &format!("github.com/a/b/tree/{}", name(201))] {
        assert_eq!(cs.ask(&["repo", u]), Repo::parse(u).map_or("null".into(), |r| format!("{}|{}|{}", r.owner, r.name, r.branch)), "{u}");
    }
    for s in ["const int Version = 24;", "const int Version = 1234567;", "const int Version = x; const int Version = 9;", "const int Version = 5", ""] { assert_eq!(cs.ask(&["number", s]), update::number(s).to_string(), "{s}"); }
    let peer = |name: &str, more: &str| format!(r#""{name}":{{"HostName":"{name}","OS":"windows",{more}}}"#);
    for (user, peers) in [("5", vec![peer("A", r#""UserID":5,"TailscaleIPs":["fd7a::1","100.64.0.2"]"#), peer("a", r#""UserID":5,"TailscaleIPs":["100.64.0.3"]"#), peer("B", r#""UserID":6,"TailscaleIPs":["100.64.0.4"]"#), peer("C", r#""UserID":5,"Tags":["x"],"TailscaleIPs":["100.64.0.5"]"#), peer("D", r#""UserID":"5","TailscaleIPs":["100.64.0.6"]"#)]),
        ("\"5\"", vec![peer("A", r#""UserID":5,"TailscaleIPs":["100.64.0.2"]"#)]), ("5123456789012345", vec![peer("A", r#""UserID":5123456789012345,"TailscaleIPs":["100.64.0.2"]"#)]), ("0", vec![peer("A", r#""UserID":0,"TailscaleIPs":["100.64.0.2"]"#)]), ("null", vec![peer("A", r#""UserID":null,"TailscaleIPs":["100.64.0.2"]"#)])] {
        let status = format!(r#"{{"BackendState":"Running","Self":{{"UserID":{user},"TailscaleIPs":["100.64.0.1"]}},"Peer":{{{}}}}}"#, peers.join(","));
        let mine = Net::parse(&status).map_or("null".into(), |n| format!("{}|{}", n.me.unwrap(), n.peers.iter().map(|p| format!("{}={}", p.name, p.address)).collect::<Vec<_>>().join("|")));
        assert_eq!(cs.ask(&["linkParse", &status]), mine, "{status}");
    }
}

#[test]
fn cleaned_and_merged_alike() {
    let mut cs = Sharp::new();
    let now = time::now();
    let soon = time::text(now + time::HOUR);
    let good = json!({ "pc": "One", "at": now - 5000, "counts": "all", "limitsAt": now - 9000, "limits": [{ "kind": "five_hour", "percentUsed": 41.5, "resetsAt": soon }, { "kind": "x".repeat(60), "percentUsed": 5000, "resetsAt": "soon" }, { "percentUsed": -3, "resetsAt": time::text(now + 401 * time::DAY) }, null],
        "chats": [{ "id": "1", "title": "😀".repeat(200), "project": "P", "status": "busy", "tokens": 12, "windowTokens": 3, "windowCost": 7.25, "totalTokens": 99, "lastAt": now - 100_000, "extra": "gone" }, { "id": "y".repeat(150), "title": 5, "project": null, "tokens": -4, "totalTokens": 1e13, "windowCost": 1e15 }, 5, null] });
    let lists = [good.clone(), json!({ "pc": "ONE", "at": now - 90_000, "chats": [] }), json!({ "pc": "Old", "at": now - 3_600_000, "limitsAt": 1e300, "limits": [{ "kind": "k" }], "counts": "a long word here" }), json!({ "pc": "two", "at": now, "chats": "x", "limits": 5 }), json!({ "pc": "TWO", "at": now + 1, "limitsAt": now + 60_000 }), json!({}), json!({ "at": 5 }),
        json!({ "pc": "Many", "at": now, "limitsAt": 5, "limits": vec![json!({ "kind": "k" }); 15], "chats": vec![json!({ "id": "c", "lastAt": 5 }); 400] })];
    for some in [&lists[..], &lists[1..], &[], &lists[..1]] {
        let text = js::write(&Value::Array(some.to_vec()));
        let theirs = cs.json(&["merge", &text]);
        let mine = Value::Array(list::merge(some));
        assert!(same(&theirs, &mine), "\n{}\n{}", js::write(&theirs).chars().take(3000).collect::<String>(), js::write(&mine).chars().take(3000).collect::<String>());
    }

    // What this PC tells of itself is understood there, and nothing is lost on the way.
    let mut shot = Snapshot::default();
    shot.limits_at = now - 5;
    shot.limits = vec![overlay_model::Limit { kind: "five_hour".into(), percent: 41.5, resets_at: time::parse(&soon) }];
    let chat = |id: &str, pc: Option<&str>| overlay_model::Chat { id: id.into(), title: "T".into(), project: Some("P".into()), tokens: 5, window_tokens: 4, window_cost: 3.5, total_tokens: 6, last_at: now - 7, is_busy: true, pc: pc.map(Into::into), folder: Some("C:\\secret".into()), ..Default::default() };
    shot.chats = vec![chat("mine", None), chat("theirs", Some("Other"))];
    let told = list::answer(&shot);
    assert!(!told.contains("secret") && !told.contains("theirs"));
    let l = &cs.json(&["merge", &format!("[{told}]")])[0];
    let c = &items(l, "chats")[0];
    assert_eq!((items(l, "chats").len(), str(c, "project"), str(c, "status"), num(c, "windowCost"), num(c, "lastAt")), (1, "P", "busy", 4.0, (now - 7) as f64));
    assert_eq!((str(l, "counts"), num(&items(l, "limits")[0], "percentUsed"), str(&items(l, "limits")[0], "resetsAt")), ("all", 41.5, soon.as_str()));
}

/// The harness stands in for the new version. It writes down how it was started, and ends.
#[test]
fn starts_the_new_one() {
    let dir = Folder::new();
    fs::copy(exe(), dir.at("ClaudeUsage.exe")).unwrap();
    update::start_new(&dir.0).unwrap();
    let mut said = String::new();
    assert!(until(10.0, || { said = fs::read_to_string(dir.at("started.txt")).unwrap_or_default(); !said.is_empty() }));
    let (args, folder) = said.split_once('|').unwrap();
    assert_eq!(args, format!("--after {}", std::process::id()));
    assert!(folder.eq_ignore_ascii_case(dir.0.to_str().unwrap()));
    std::thread::sleep(Duration::from_millis(500)); // Until it has ended, so the folder can go.
}
