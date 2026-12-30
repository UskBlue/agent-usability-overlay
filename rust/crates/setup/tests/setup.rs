//! Install, uninstall, going back and the rules of start and end, all on a made-up PC in a temporary folder.
use overlay_model::time::{self, MINUTE};
use overlay_setup::{back, choose, dry::Dry, fake::{program, Fake, Then}, files::{self, *}, find, install, life::*, sample, system::Tone, task, uninstall, Ai, Options, System};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}, time::Duration};

/// An empty folder that goes away after the test. Its name has odd letters, as a user name can.
struct Temp(PathBuf);
impl Temp {
    fn new() -> Temp {
        static N: AtomicU32 = AtomicU32::new(0);
        let at = std::env::temp_dir().join(format!("overlay-setup-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))).join("O'Brien & \u{416}\u{65E5} (x) 100%");
        fs::create_dir_all(&at).unwrap();
        Temp(at)
    }
}
impl Drop for Temp { fn drop(&mut self) { let _ = fs::remove_dir_all(self.0.parent().unwrap()); } }

fn put(at: &Path, words: impl AsRef<[u8]>) { fs::create_dir_all(at.parent().unwrap()).unwrap(); fs::write(at, words).unwrap(); }
fn text(at: &Path) -> String { fs::read_to_string(at).unwrap_or_else(|_| format!("no {}", at.display())) }
fn everything(at: &Path) -> BTreeMap<PathBuf, Vec<u8>> { files::below(at).unwrap().into_iter().map(|f| (f.clone(), fs::read(at.join(f)).unwrap())).collect() }

/// A PC with Claude Code, and the handed out folder.
fn pc(t: &Temp) -> (Fake, Options) {
    let s = Fake::new(&t.0.join("pc"));
    put(&s.root.join("local/Claude-Data/x/claude-code/2.1/abc/claude.exe"), "claude");
    let from = t.0.join("handed out");
    put(&from.join("app").join(EXE), program(false, "new"));
    put(&from.join("mod/.claude-plugin/marketplace.json"), "{}");
    put(&from.join("mod/usage-button-feed/hooks/register.ts"), "new mod");
    (s, Options { from, ..Default::default() })
}
/// The C# version in a folder, in use, with settings.
fn csharp(s: &Fake, app: &Path, has_task: bool) {
    for name in &PROGRAM[1..] { put(&app.join(name), format!("C# {name}")); }
    put(&app.join(EXE), program(true, "C#"));
    for name in SETTINGS { put(&app.join(name), format!("{{\"mine\":\"{name}\"}}")); }
    if has_task { s.add_task(task::NAME, &task::xml(&app.join(EXE), "me")).unwrap(); }
    s.runs(&app.join(EXE));
}
fn is_new(app: &Path) -> bool { fs::read(app.join(EXE)).unwrap() == program(false, "new") }
fn is_csharp(app: &Path) -> bool { fs::read(app.join(EXE)).unwrap() == program(true, "C#") }

#[test]
fn new_install() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    put(&s.places().old_links()[0], "old"); put(&s.places().start_link(), "old");
    assert!(install(&s, &o), "{}", s.words());
    let (p, app) = (s.places(), s.places().app());
    assert!(is_new(&app) && app.join(LINKING_OFF).is_file() && s.is_running(&p.exe()), "in place, runs, and linking is off");
    assert_eq!(text(&p.mod_folder().join("usage-button-feed/hooks/register.ts")), "new mod");
    assert!(p.mod_folder().join(".claude-plugin/marketplace.json").is_file());
    assert_eq!(task::program(&s.task(task::NAME).unwrap()), Some(p.exe()));
    assert!(p.menu_link().is_file() && !p.start_link().exists() && !p.old_links()[0].exists(), "one link");
    assert_eq!(s.words(), "\nAgent Usability Overlay\n\n1 of 3  Putting the overlay in place...\n2 of 3  Adding the mod that reads your limits...\n3 of 3  Starting it...\n\nDone. Look at the top of the Claude window.\nYour limits show once a NEW Code chat has replied. Chats already open do not have the mod.\nIt starts when Claude starts, and closes when Claude closes.\nIf the overlay is not running, find \"Agent Usability Overlay\" in the Start menu.\n");
    let ran: Vec<String> = s.log.borrow().iter().filter_map(|l| l.strip_prefix("claude ").map(|l| l.replace(&*p.mod_folder().to_string_lossy(), "MOD").replace('\\', "/"))).collect();
    assert_eq!(ran, ["plugin validate MOD/usage-button-feed", "plugin marketplace add MOD", "plugin install usage-button-feed@usage-button --scope user", "plugin update usage-button-feed@usage-button", "plugin list"]);

    // Once more, as an update by hand: the person's choices stay, and what they turned on stays on.
    fs::remove_file(app.join(LINKING_OFF)).unwrap();
    put(&app.join("choices.json"), "{\"count\":\"75\"}"); put(&p.mod_folder().join("gone.ts"), "x");
    s.has_marketplace.set(true); s.log.borrow_mut().clear();
    assert!(install(&s, &o));
    assert!(!app.join(LINKING_OFF).exists() && text(&app.join("choices.json")).contains("75") && !p.mod_folder().join("gone.ts").exists() && !app.join(BEFORE).exists());
    assert!(s.did("claude plugin marketplace update usage-button") && s.did("stop ") && !app.join(OLD).exists() && !app.join(FRESH).exists());
    assert_eq!(s.running.borrow().len(), 1);
}

#[test]
fn says_why_not() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    assert!(!install(&s, &Options { from: t.0.join("nowhere"), ..Default::default() }) && s.words().contains(install::MISSING));
    s.is_supported.set(false);
    assert!(!install(&s, &o) && s.words().contains("This needs 64-bit Windows 10 or 11."));
    s.is_supported.set(true);
    fs::remove_dir_all(s.root.join("local")).unwrap();
    assert!(!install(&s, &o) && s.words().contains("Claude Code was not found on this PC.\nOpen the Claude app, go to the Code tab, start one chat there, and then run Install again."));
    assert!(!s.places().target().exists() && s.running.borrow().is_empty(), "nothing was done");

    // Claude Code from npm or by itself, in PATH.
    put(&s.root.join("path/claude.cmd"), "x");
    s.can_validate.set(false); s.is_packaged.set(false);
    assert!(install(&s, &o));
    assert!(s.words().contains("The overlay works, but the mod could not be added, so it cannot show your limits or send prompts.\nYour Claude app is probably older than the mod needs. Update Claude, then run Install again.\nIt could not be set to start with Claude on this PC. Start it from the Start menu."));
    s.is_packaged.set(true); s.can_add_task.set(false); s.said.borrow_mut().clear();
    assert!(install(&s, &o) && s.words().contains("It could not be set to start with Claude"));
}

#[test]
fn no_questions() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    assert!(install(&s, &Options { no_questions: true, ..o }));
    assert!(s.running.borrow().is_empty() && s.tasks.borrow().is_empty() && s.places().menu_link().is_file() && !s.words().contains("starts when Claude") && !s.words().contains("could not be set"));
}

#[test]
fn carries_over_from_the_usual_folder_and_back() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    let app = s.places().app();
    csharp(&s, &app, true);
    let first = everything(&app);
    assert!(install(&s, &o), "{}", s.words());
    assert!(is_new(&app) && !app.join("ClaudeUsage.cs").exists() && !app.join(LINKING_OFF).exists(), "its linking was on, and stays on");
    for name in SETTINGS { assert_eq!(fs::read(app.join(name)).unwrap(), first[Path::new(name)], "{name}"); }
    assert_eq!(everything(&app.join(BEFORE)), first, "a full copy");
    assert!(s.words().contains("go-back") && back::can_go_back(&app));

    // Another install of this version keeps the copy of the C# one.
    assert!(install(&s, &o));
    assert_eq!(everything(&app.join(BEFORE)), first);

    put(&app.join("choices.json"), "{\"count\":\"100\"}"); put(&app.join("history.json"), "half a fi");
    back::go_back(&s).unwrap();
    assert!(is_csharp(&app) && s.is_running(&app.join(EXE)) && s.running.borrow().len() == 1);
    assert_eq!(text(&app.join("choices.json")), "{\"count\":\"100\"}", "choices made since then stay");
    let mut now = everything(&app);
    now.insert("choices.json".into(), first[Path::new("choices.json")].clone());
    assert_eq!(now, first, "all else is as it was, and a broken file is whole again");
    assert_eq!(back::go_back(&s).unwrap_err().0, "There is no version from before to go back to");
}

#[test]
fn carries_over_from_the_folder_of_the_task() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    let (other, app) = (s.root.join("tools/claude-usage"), s.places().app());
    csharp(&s, &other, true);
    put(&other.join("ideas/note.txt"), "own file");
    put(&other.join("sync.json"), "{\"half"); put(&other.join("sync.json.old"), "{\"whole\":1}");
    let first = everything(&other);
    assert_eq!(find::installed(&s), Some(other.clone()));
    assert!(install(&s, &o), "{}", s.words());
    assert_eq!(everything(&other), first, "that folder stays as it is");
    assert!(is_new(&app) && !s.is_running(&other.join(EXE)) && s.is_running(&app.join(EXE)));
    assert!(text(&app.join("pcs.json")).contains("mine") && text(&app.join("sync.json")).contains("whole") && !app.join("ideas").exists());
    assert_eq!(task::program(&s.task(task::NAME).unwrap()), Some(app.join(EXE)));
    assert!(s.words().contains(&format!("Your settings came along from {}", other.display())));
    back::go_back(&s).unwrap();
    assert!(is_csharp(&app) && app.join("ClaudeUsage.exe.config").is_file());

    // Settings that were here too are kept beside them. Linking that was off stays off.
    let t = Temp::new();
    let (s, o) = pc(&t);
    csharp(&s, &other_folder(&s), true);
    put(&other_folder(&s).join(LINKING_OFF), "");
    let app = s.places().app();
    put(&app.join(EXE), program(true, "unused")); put(&app.join("choices.json"), "{\"unused\":1}");
    assert!(install(&s, &o));
    assert!(text(&app.join("choices.json")).contains("mine") && text(&app.join("choices.json.old")).contains("unused") && app.join(LINKING_OFF).is_file());
}
fn other_folder(s: &Fake) -> PathBuf { s.root.join("elsewhere") }

#[test]
fn a_task_that_points_nowhere() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    s.add_task(task::NAME, &task::xml(&s.root.join("gone").join(EXE), "me")).unwrap();
    assert_eq!(find::installed(&s), None);
    csharp(&s, &s.places().app(), false);
    assert_eq!(find::installed(&s), Some(s.places().app()));
    s.add_task(task::NAME, &task::xml(&s.root.join("path/else.exe"), "me")).unwrap(); put(&s.root.join("path/else.exe"), "x");
    assert!(install(&s, &o) && s.places().app().join(BEFORE).is_dir());
}

#[test]
fn a_new_one_that_cannot_start() {
    for then in [Then::CannotStart, Then::Ends(1)] {
        let t = Temp::new();
        let (s, o) = pc(&t);
        let app = s.places().app();
        csharp(&s, &app, true);
        let first = everything(&app);
        s.next.borrow_mut().push_back(then);
        assert!(!install(&s, &o));
        assert!(s.words().ends_with("The new version could not start on this PC. The version from before is back and runs."), "{}", s.words());
        assert_eq!(everything(&app), first);
        assert!(s.is_running(&app.join(EXE)));

        // A later version of this one, over one that worked.
        let t = Temp::new();
        let (s, o) = pc(&t);
        let app = s.places().app();
        csharp(&s, &app, true);
        assert!(install(&s, &o));
        put(&o.from.join("app").join(EXE), program(false, "newer"));
        s.next.borrow_mut().push_back(then);
        assert!(!install(&s, &o) && is_new(&app) && s.is_running(&app.join(EXE)) && app.join(BEFORE).is_dir(), "the last one is back, not the C# one");

        let t = Temp::new();
        let (s, o) = pc(&t);
        s.next.borrow_mut().push_back(then);
        assert!(!install(&s, &o) && s.words().ends_with("The overlay could not start on this PC."));
    }
}

#[test]
fn a_locked_file() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    let app = s.places().app();
    csharp(&s, &app, true);
    let first = everything(&app);
    s.locked.borrow_mut().push(app.join(FRESH));
    assert!(!install(&s, &o) && s.words().contains("The overlay could not be put in place: Some files were in use. Try again."), "{}", s.words());
    let mut now = everything(&app);
    now.retain(|f, _| !f.starts_with(BEFORE));
    assert!(now == first && s.is_running(&app.join(EXE)), "the program is the old one still, and runs again");
    s.locked.borrow_mut().clear();
    assert!(install(&s, &o) && is_new(&app), "and the next try works");
}

#[cfg(windows)]
#[test]
fn a_file_windows_holds() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Temp::new();
    let s = Fake::new(&t.0.join("pc"));
    let app = s.places().app();
    put(&app.join(EXE), "old");
    // As Windows holds a running program: it can be renamed, not written.
    let hold = |f: &Path, share| fs::OpenOptions::new().read(true).share_mode(share).open(f).unwrap();
    let held = hold(&app.join(EXE), 1 | 4);
    files::replace(&s, b"new", &app).unwrap();
    assert!(text(&app.join(EXE)) == "new" && text(&app.join(OLD)) == "old" && !app.join(FRESH).exists());
    drop(held);
    // The last new one could not start: the old one still runs under its other name.
    let held = hold(&app.join(OLD), 1);
    files::replace(&s, b"newer", &app).unwrap();
    assert!(text(&app.join(EXE)) == "newer" && text(&app.join(OLD)) == "old" && !app.join(FRESH).exists(), "nothing left beside it");
    assert!(!files::put_back(&s, &app) && !app.join(OLD).metadata().unwrap().permissions().readonly());
    drop(held);
    put(&app.join(EXE), "blocked");
    assert!(files::put_back(&s, &app) && text(&app.join(EXE)) == "old" && !app.join(OLD).exists() && !files::put_back(&s, &app));
    // Held whole: nothing changes.
    let held = hold(&app.join(EXE), 1);
    assert!(files::replace(&s, b"new", &app).is_err());
    drop(held);
    assert_eq!(text(&app.join(EXE)), "old");
}

/// Windows also knows long names by a short one, such as OBRIEN~1. Not on every disk.
#[cfg(windows)]
#[test]
fn short_names() {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::GetShortPathNameW};
    let t = Temp::new();
    let mut b = [0u16; 1024];
    let n = unsafe { GetShortPathNameW(&HSTRING::from(t.0.as_os_str()), Some(&mut b)) } as usize;
    let short = PathBuf::from(String::from_utf16_lossy(&b[..n]));
    println!("short form exists here: {}", short.to_string_lossy().contains('~'));
    let (long_one, _) = pc(&t);
    csharp(&long_one, &long_one.places().app(), true);
    let task = long_one.tasks.borrow().clone();
    let (s, o) = (Fake::new(&short.join("pc")), Options { from: short.join("handed out"), ..Default::default() });
    *s.tasks.borrow_mut() = task; // Tells the long form, while the folders tell the short one.
    assert!(install(&s, &o) && is_new(&s.places().app()) && s.places().app().join(BEFORE).is_dir());
    assert!(!s.words().contains("came along from"), "the same folder");
}

#[test]
fn removes_only_its_own() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    let p = s.places();
    csharp(&s, &p.app(), true);
    assert!(install(&s, &Options { apps: vec![Ai::Claude, Ai::Antigravity], ready: choose::ALL.into(), ..o.clone() }));
    for f in [LAST_ERROR, STARTS, OLD, FRESH, "choices.json.old", "pcs.json.new", "limits.json.new"] { put(&p.app().join(f), "x"); }
    let (asked, store) = (p.claude().join("usage-button"), p.claude().join("plugins/store"));
    put(&asked.join("request.json"), "x"); put(&asked.join("stops.json"), "x"); put(&store.join("usage-button-feed_1.json"), "x"); put(&store.join("other_1.json"), "x");
    put(&p.save_points().join("a.zip"), "mine"); put(&p.menu_link(), "x"); put(&p.wait_link(), "x");
    for name in ["hooks.json", "plugin.json"] { put(&p.antigravity_plugin().join(name), "x"); }
    put(&p.app().join("antigravity-chats/a.json"), "x"); put(&p.app().join("antigravity-caps.json"), "x");
    assert!(uninstall(&s), "{}", s.words());
    assert!(!p.target().exists() && !asked.exists() && store.join("other_1.json").is_file() && !store.join("usage-button-feed_1.json").exists());
    assert!(!p.menu_link().exists() && !p.wait_link().exists() && !p.antigravity_plugin().exists() && s.tasks.borrow().is_empty() && s.running.borrow().is_empty());
    assert!(s.did("claude plugin uninstall usage-button-feed@usage-button") && s.did("claude plugin marketplace remove usage-button"));
    assert!(s.words().ends_with("The overlay is removed.\nYour save points are still in \"Claude save points\" in your user folder.") && p.save_points().join("a.zip").is_file());

    // A file of the person's own keeps its folder. A task for another copy stays, and so does that copy.
    let other = other_folder(&s);
    csharp(&s, &other, true);
    put(&p.app().join("my notes.txt"), "mine"); put(&p.app().join(EXE), "x");
    assert!(uninstall(&s) && p.app().join("my notes.txt").is_file() && !p.exe().exists() && s.task(task::NAME).is_some() && s.is_running(&other.join(EXE)));
    s.locked.borrow_mut().push(p.app().join("sync.json"));
    assert!(!uninstall(&s) && s.words().contains("Some parts could not be removed"));
}

#[test]
fn antigravity() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    let p = s.places();
    let o = Options { ready: vec![Ai::Claude, Ai::Antigravity], ..o };
    put(&p.local.join("Programs/antigravity/Antigravity.exe"), "x");
    assert!(install(&s, &o) && !p.wait_link().exists() && !s.did("connect ") && s.words().contains("click Connect Antigravity in the Usage menu"), "only for those who ask");
    fs::remove_dir_all(p.local.join("Claude-Data")).unwrap();
    assert!(!install(&s, &o), "without Claude Code only when asked for");
    let o = Options { apps: vec![Ai::Claude, Ai::Antigravity], ..o };
    assert!(install(&s, &o) && text(&p.wait_link()).ends_with("--wait Antigravity") && s.words().contains("Windows does not write down when Antigravity starts."));
    assert!(s.did("--wait Antigravity") && s.did(&format!("connect Antigravity with {}", p.exe().display())) && s.words().contains("Antigravity is connected."));
    put(&s.root.join("path/claude.exe"), "x");
    s.log.borrow_mut().clear();
    assert!(install(&s, &Options { apps: vec![Ai::Claude], ..o.clone() }) && p.wait_link().is_file() && s.did("--wait Antigravity") && !s.did("connect "), "stays on with the next install");

    // Only Antigravity: Claude is left alone.
    s.tasks.borrow_mut().clear(); s.log.borrow_mut().clear(); s.said.borrow_mut().clear();
    let only = Options { apps: vec![Ai::Antigravity], ..o };
    assert!(install(&s, &only) && s.did("connect ") && !s.did("claude ") && s.tasks.borrow().is_empty() && !s.words().contains("Claude"), "{}", s.words());
    fs::remove_file(p.wait_link()).unwrap(); s.can_connect.set(false);
    assert!(install(&s, &only) && s.words().contains("The plugin could not be added to Antigravity.") && !p.wait_link().exists());
}

/// What is not ready is left alone, whatever is asked for. And Antigravity only goes with who ticks it.
#[test]
fn leaves_alone_what_is_not_ready() {
    assert_eq!(choose::READY, [Ai::Claude, Ai::Antigravity]);
    let t = Temp::new();
    let (s, o) = pc(&t);
    let p = s.places();
    put(&p.local.join("Programs/antigravity/Antigravity.exe"), "x");
    put(&p.home.join(".gemini/settings.json"), "mine");
    let o = Options { ready: vec![Ai::Claude], ..o };
    assert!(!install(&s, &Options { apps: vec![Ai::Antigravity, Ai::ChatGpt], ..o.clone() }) && !p.target().exists() && s.words().contains("Google Antigravity: Not ready yet.") && s.words().contains("ChatGPT: Not yet."), "{}", s.words());
    assert!(install(&s, &Options { apps: choose::ALL.into(), ..o.clone() }) && s.words().contains("Done."), "Claude still goes on");
    assert!(install(&s, &Options { apps: vec![Ai::Claude], ready: choose::READY.into(), ..o }));
    assert!(!s.did("connect ") && !s.did("--wait") && !p.wait_link().exists() && everything(&p.home.join(".gemini")).len() == 1);
}

#[test]
fn what_can_be_ticked() {
    let t = Temp::new();
    let (s, _) = pc(&t);
    let p = s.places();
    let look = |ready: &[Ai]| choose::rows(&p, ready).iter().map(|r| (r.ai, r.can, r.is_on)).collect::<Vec<_>>();
    put(&p.local.join("Programs/antigravity/Antigravity.exe"), "x");
    assert_eq!(look(choose::READY), [(Ai::Claude, true, true), (Ai::Antigravity, true, false), (Ai::ChatGpt, false, false)]);
    assert_eq!(look(&[Ai::Claude])[1], (Ai::Antigravity, false, false));
    assert_eq!(look(&choose::ALL), [(Ai::Claude, true, true), (Ai::Antigravity, true, false), (Ai::ChatGpt, false, false)]);
    put(&p.antigravity_plugin().join("hooks.json"), "{}");
    assert_eq!(look(&choose::ALL)[1], (Ai::Antigravity, true, true), "connected before");
    fs::remove_dir_all(&p.local).unwrap();
    assert!(look(&choose::ALL).iter().all(|r| !r.1 && !r.2), "nothing on this PC");
    assert_eq!(choose::list("claude, ChatGPT,antigravity"), Some(vec![Ai::Claude, Ai::ChatGpt, Ai::Antigravity]));
    assert_eq!((choose::list("claude,word"), choose::list("")), (None, None));
}

#[test]
fn waits_for_an_app() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    put(&s.places().exe(), "x");
    let (there, app) = (s.root.join("Programs/Antigravity.exe"), s.places().app());
    let starts = || s.log.borrow().iter().filter(|l| l.starts_with("start ") && l.ends_with("--with Antigravity")).count();
    let mut turn = 0;
    let mut seen = vec![];
    wait_for_app(&s, &app, "Antigravity", || {
        match turn { 2 => { s.runs(&there); } 5 => s.running.borrow_mut().retain(|p| p.path != there), 7 => { s.runs(&there); } _ => {} }
        seen.push(starts()); turn += 1; turn < 10
    });
    assert_eq!(seen, [0, 0, 0, 1, 1, 1, 1, 1, 2, 2], "once each time it starts");
    assert_eq!(s.paused(), Duration::from_secs(45));
    let _one = s.take_turn("ClaudeUsageBar-wait-Antigravity", Duration::ZERO).unwrap();
    wait_for_app(&s, &app, "Antigravity", || panic!("there is one already"));
}

#[test]
fn dry_changes_nothing() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    csharp(&s, &other_folder(&s), true);
    csharp(&s, &s.places().app(), false);
    let (all, tasks, running) = (everything(&t.0), s.tasks.borrow().clone(), s.running.borrow().clone());
    s.log.borrow_mut().clear();
    assert!(install(&Dry(&s), &Options { apps: vec![Ai::Claude, Ai::Antigravity], ready: choose::ALL.into(), ..o }) && uninstall(&Dry(&s)));
    assert!(all == everything(&t.0) && tasks == *s.tasks.borrow() && running == *s.running.borrow());
    assert!(s.log.borrow().iter().all(|l| l.starts_with("looked for")), "{:?}", s.log.borrow());
    for what in ["would end ", "would write ", "would add the Windows task", "would run ", "would start ", "would rename "] { assert!(s.words().contains(what), "{what}"); }
}

#[test]
fn finds_claude_code() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    let p = s.places();
    assert_eq!(find::claude_code(&p), None);
    put(&t.0.join("path/claude.exe"), "x");
    assert_eq!(find::claude_code(&p), Some(t.0.join("path").join("claude.exe")));
    let mut last = None;
    for (n, at) in ["roaming/Claude/claude-code/1/claude.exe", "local/Packages/Claude_x/LocalCache/Roaming/Claude/claude-code/2/y/claude.exe", "local/Claude-Data/z/claude-code/3/claude.exe"].iter().enumerate() {
        let f: PathBuf = t.0.join(at).components().collect();
        put(&f, "x");
        fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1000 + n as u64)).unwrap();
        last = Some(f);
        assert_eq!(find::claude_code(&p), last, "the newest");
    }
    put(&t.0.join("local/Packages/Other_x/LocalCache/Roaming/Claude/claude-code/9/claude.exe"), "x");
    assert_eq!(find::claude_code(&p), last);
}

#[test]
fn a_marketplace_from_another_folder() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    s.has_marketplace.set(true);
    let known = s.places().claude().join("plugins/known_marketplaces.json");
    put(&known, serde_json::json!({ "usage-button": { "source": { "source": "directory", "path": "C:\\old\\mod" } } }).to_string());
    assert!(install(&s, &o) && s.did("marketplace remove usage-button") && !s.did("marketplace update"));
    s.has_marketplace.set(true); s.log.borrow_mut().clear();
    put(&known, serde_json::json!({ "usage-button": { "source": { "source": "directory", "path": s.places().mod_folder() } } }).to_string());
    assert!(install(&s, &o) && !s.did("marketplace remove") && s.did("marketplace update"));
}

#[test]
fn the_task() {
    let exe = Path::new("C:\\Users\\O'Brien & \u{416} <x>\\UsageButton\\app\\ClaudeUsage.exe");
    let xml = task::xml(exe, "PC\\O'Brien & \u{416}");
    if cfg!(windows) { assert_eq!(task::program(&xml).as_deref(), Some(exe)); }
    assert!(xml.contains("<UserId>PC\\O&apos;Brien &amp; \u{416}</UserId>") && xml.contains("EventID=201") && xml.contains("&apos;Claude_pzs8sxrjxfjjc!Claude&apos;") && xml.contains("<ExecutionTimeLimit>PT0S"));
    assert!(xml.contains("app</WorkingDirectory>") || !cfg!(windows));
    for bad in ["", "<Command>", "<Command>notepad.exe</Command>", "</Command><Command>"] { assert_eq!(task::program(bad), None, "{bad}"); }
}

#[test]
fn tells_dotnet() {
    assert!(files::is_dotnet(&program(true, "")) && !files::is_dotnet(&program(false, "")));
    let whole = program(true, "");
    for n in 0..whole.len() { files::is_dotnet(&whole[..n]); }
    for bad in [&b""[..], b"old", b"MZ", &[0xFF; 600]] { assert!(!files::is_dotnet(bad)); }
    assert!(!files::is_dotnet(&fs::read(std::env::current_exe().unwrap()).unwrap()), "this program");
}

#[test]
fn how_it_is_started() {
    let of = |a: &[&str]| Start::of(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(of(&["--sample", "a.png"]), Start::Sample("a.png".into()));
    assert_eq!(of(&["--picture", "a.png"]), Start::Picture("a.png".into()));
    assert_eq!((of(&["--after", "12"]), of(&["--with", "notepad"]), of(&["--try"]), of(&["--wait", "Antigravity"])), (Start::After("12".into()), Start::With("notepad".into()), Start::Try, Start::Wait("Antigravity".into())));
    for usual in [&[][..], &["--after"], &["--sample", "a", "b"], &["--try", "x"], &["x"]] { assert_eq!(of(usual), Start::Usual, "{usual:?}"); }
}

#[test]
fn one_at_a_time() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    let one = only_one(&s);
    assert!(one.is_some() && only_one(&s).is_none());
    drop(one);
    assert!(only_one(&s).is_some());
    for id in ["0", "999999", "", "x", "-1"] { after(&s, id); }
}

#[test]
fn an_update_that_cannot_start() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    let app = s.places().app();
    put(&app.join(EXE), "new"); put(&app.join(OLD), "old");
    s.next.borrow_mut().push_back(Then::Stays);
    assert_eq!(hand_over(&s, &app), None);
    assert!(s.did(&format!("--after {}", std::process::id())));
    s.running.borrow_mut().clear();
    s.next.borrow_mut().extend([Then::CannotStart, Then::CannotStart]);
    assert_eq!(hand_over(&s, &app), Some("Didn't work"));
    assert!(text(&app.join(EXE)) == "old" && !app.join(OLD).exists());
    assert_eq!(hand_over(&s, &app), Some("Close and open me"));
}

#[test]
fn a_version_that_keeps_falling_over() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    let app = s.places().app();
    put(&app.join(EXE), "new"); put(&app.join(OLD), "old");
    let me = s.runs(&app.join(EXE)); // It can't delete itself, only step aside.
    assert!(!begin(&s, &app) && !begin(&s, &app) && begin(&s, &app), "back at the third start");
    assert!(text(&app.join(EXE)) == "old" && !app.join(OLD).exists() && !app.join(STARTS).exists() && app.join(FRESH).exists());
    s.stop(me);
    // Nothing to go back to: it keeps trying.
    for _ in 0..5 { assert!(!begin(&s, &app)); }
    stands(&s, &app);
    assert!(!app.join(STARTS).exists() && !app.join(FRESH).exists());
    // Quick normal ends are no crashes.
    put(&app.join(OLD), "old");
    for _ in 0..5 { assert!(!begin(&s, &app)); ended(&s, &app); }
    assert!(app.join(OLD).exists());

    // Over the C# version: back to that, but not once this one has worked.
    for has_worked in [false, true] {
        let t = Temp::new();
        let (s, o) = pc(&t);
        let app = s.places().app();
        csharp(&s, &app, true);
        assert!(install(&s, &o));
        if has_worked { stands(&s, &app); }
        assert!(!begin(&s, &app) && !begin(&s, &app));
        assert_eq!(begin(&s, &app), !has_worked);
        assert!(if has_worked { is_new(&app) } else { is_csharp(&app) });
        if has_worked { back::go_back(&s).unwrap(); assert!(is_csharp(&app), "by hand it still can"); }
    }
}

#[test]
fn mistakes() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    let app = s.places().app();
    fs::create_dir_all(&app).unwrap();
    let mut m = Mistakes::default();
    for n in 0..19 { assert!(m.heard(&s, &app, n * 1000, "it broke"), "{n}"); }
    assert!(!m.heard(&s, &app, 19_000, "it broke"), "the 20th within a minute ends it");
    assert_eq!(text(&app.join(LAST_ERROR)), "2026-12-24T18:52:35\r\nit broke");
    let mut m = Mistakes::default();
    for n in 0..100 { assert!(m.heard(&s, &app, n * MINUTE / 15, "now and then")); }
}

#[test]
fn counts_as_the_app_only_when_it_is() {
    let t = Temp::new();
    let s = Fake::new(&t.0);
    for (at, is_it) in [("home/.local/bin", false), ("WinGet/Packages/Anthropic.ClaudeCode_x", false), ("claude-code/1.0", false), ("AnthropicClaude/app-1.0", true)] {
        let mut seen = Seen::default();
        let id = s.runs(&t.0.join(at).components().collect::<PathBuf>().join("claude.exe"));
        assert_eq!(seen.is_on(&s, "claude"), is_it, "{at}");
        s.log.borrow_mut().clear();
        assert_eq!(seen.is_on(&s, "claude"), is_it, "asked again the same: {at}");
        assert_eq!(s.did("looked for"), !is_it, "does not go through all programs again");
        s.stop(id);
        assert!(!seen.is_on(&s, "claude"), "no longer once it ended: {at}");
    }
}

#[test]
fn closes_with_its_app() {
    let mut l = Leaving::default();
    assert_eq!([true, false, true, false, false, false, true].map(|on| l.is_alone(on)), [false, false, false, false, true, true, false]);
}

#[test]
fn ends_and_restarts() {
    let none = Doing::default();
    assert!(!none.is_busy() && !none.holds_up() && none.restart(0) == Restart::StartNew);
    assert_eq!(Doing { is_ending: true, ..none }.restart(0), Restart::End);
    for d in [Doing { is_saving: true, ..none }, Doing { is_making_new: true, ..none }] { assert!(d.is_busy() && d.holds_up() && d.restart(9999) == Restart::Wait); }
    let sending = Doing { is_sending: true, is_ending: true, ..none };
    assert!(sending.is_busy() && !sending.holds_up() && sending.restart(9999) == Restart::Wait);
    let synced = Doing { is_syncing: true, is_replaced: true, ..none };
    assert!(synced.is_busy() && !synced.holds_up() && synced.restart(0) == Restart::StartNew && Doing { is_replaced: false, ..synced }.holds_up());
    let half_made = Doing { is_in_hand: true, ..none };
    assert_eq!((half_made.restart(600), half_made.restart(601)), (Restart::Wait, Restart::StartNew));
    assert_eq!((Doing { is_own_open: true, ..half_made }.restart(9999), Doing { is_ending: true, ..half_made }.restart(0)), (Restart::Wait, Restart::End));
}

#[test]
fn the_sample() {
    let s = sample::sample();
    assert_eq!((s.chats.len(), s.files.len(), s.limits.len(), s.waiting()), (7, 5, 2, 1));
    assert_eq!(s.open().unwrap().title, "Holiday plan");
    assert_eq!(s.files.iter().filter(|f| f.chats.len() > 1).count(), 1);
    let p = s.projects();
    let holiday = p.iter().find(|p| p.name == "Holiday").unwrap();
    assert_eq!((holiday.chats.len(), holiday.window_cost()), (4, 22.0));
    assert!(sample::sample_reset().is_fresh() && sample::sample_busy().waiting() == 0 && sample::sample_busy().is_busy());
    assert!(s.limits_at <= time::now());
}

#[test]
fn colors() {
    let t = Temp::new();
    let (s, o) = pc(&t);
    install(&s, &o);
    assert!(s.said.borrow().contains(&(Tone::Title, "Agent Usability Overlay".into())) && s.said.borrow().iter().any(|l| l.0 == Tone::Good));
}

/// After an update by itself: Install does not run then.
#[test]
fn a_new_name_after_an_update() {
    let t = Temp::new();
    let s = Fake::new(&t.0.join("pc"));
    let (p, app) = (s.places(), s.places().app());
    put(&p.menu_link_before(), "link");
    put(&app.join("Look.cs"), "of the C# version");
    put(&app.join("choices.json"), "{}");
    stands(&s, &app);
    assert!(p.menu_link().is_file() && !p.menu_link_before().exists() && !app.join("Look.cs").exists() && app.join("choices.json").is_file());
    put(&p.menu_link_before(), "link");
    stands(&s, &app);
    assert!(p.menu_link().is_file() && !p.menu_link_before().exists(), "never two links");
}
