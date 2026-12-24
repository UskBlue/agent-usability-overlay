// The part of tests/UpdateTest.cs that is about updates; its menus and settings are other crates'.
use super::*;
use crate::testing::*;
use serde_json::json;
use std::{cell::RefCell, collections::HashMap, path::PathBuf};

/// Stands in for a real signature: "signed" and how many bytes. Only for tests.
struct Pretend;
impl Signature for Pretend { fn is_good(&self, m: &[u8], s: &[u8]) -> bool { s == format!("signed {}", m.len()).as_bytes() } }

struct Place { _dir: Folder, app: PathBuf, hooks: PathBuf }
impl Place {
    fn new() -> Place {
        let dir = Folder::new();
        let (app, hooks) = (dir.at("UsageButton").join("app"), dir.at("UsageButton").join("mod").join("usage-button-feed").join("hooks"));
        fs::create_dir_all(&app).unwrap();
        fs::create_dir_all(&hooks).unwrap();
        fs::write(app.join(EXE), "old").unwrap();
        fs::write(app.join("choices.json"), "mine").unwrap();
        Place { _dir: dir, app, hooks }
    }
    fn exe(&self) -> String { fs::read_to_string(self.app.join(EXE)).unwrap() }
    fn is_untouched(&self) -> bool { self.exe() == "old" && fs::read_dir(&self.app).unwrap().count() == 2 && fs::read_dir(&self.hooks).unwrap().count() == 0 }
}
/// A release with these files, for this kind of PC when `platform` is empty.
struct Release { manifest: serde_json::Value, data: HashMap<String, Vec<u8>>, asked: RefCell<Vec<String>> }
fn release(version: u32, files: &[(&str, &str, &str)]) -> Release {
    let mut r = Release { manifest: json!({ "version": version, "files": [] }), data: HashMap::new(), asked: RefCell::default() };
    for (i, (kind, at, text)) in files.iter().enumerate() {
        let asset = format!("asset-{i}");
        let sum: String = Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        r.manifest["files"].as_array_mut().unwrap().push(json!({ "platform": if kind.is_empty() { platform() } else { kind.to_string() }, "at": at, "asset": asset, "size": text.len(), "sha256": sum }));
        r.data.insert(asset, text.as_bytes().to_vec());
    }
    r
}
impl Release {
    fn read(&self, want: Want) -> Result<Vec<u8>, Trouble> {
        let text = self.manifest.to_string().into_bytes();
        Ok(match want { Want::Manifest => text, Want::Signature => format!("signed {}", text.len()).into_bytes(), Want::File(v, f) => { self.asked.borrow_mut().push(format!("{v} {}", f.at)); self.data[&f.asset].clone() } })
    }
    fn run(&self, p: &Place) -> Result<bool, String> { run(&p.app, &|w| self.read(w), &Pretend).map_err(|t| t.0) }
}
fn exe_at() -> String { format!("app/{EXE}") }

#[test]
fn links() {
    for good in [HOME, "github.com/uskblue/Claude-Usability-Overlay/", &format!("{HOME}.git"), &format!(" {HOME}?tab=readme#x ")] { assert!(is_home(good), "{good}"); }
    for bad in ["", "https://github.com/me/shop", &format!("{HOME}/tree/dev"), &format!("{HOME}/x"), "https://evil.test/UskBlue/claude-usability-overlay"] { assert!(!is_home(bad), "{bad}"); }
    assert!(is_ours(&format!("{HOME}/tree/dev")) && !is_ours("https://github.com/me/shop"));
}

#[test]
fn newer() {
    let text = |n: u32| Ok(format!("x\n    public const int Version = {n};\n"));
    assert!(is_newer(|| text(VERSION + 1)) && has_answer());
    assert!(!is_newer(|| text(VERSION)) && !is_newer(|| text(1)) && !is_newer(|| Err(Trouble::new("x"))) && !is_newer(|| Ok(String::new())));
    assert!(!is_newer(|| Ok(format!("const int Version = {};{}", VERSION + 1, " ".repeat(MOST_TEXT)))), "too long");
    assert_eq!([number("const int Version = 1234567;"), number("const int Version = ;const int Version = 7;"), number("const int Version = 5"), number("Version = 5;")], [0, 7, 0, 0]);
    // The real file of the C# version, as it is beside this one.
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../files/app/Update.cs");
    if let Ok(real) = fs::read_to_string(source) { assert!(number(&real) >= 24); }
}

#[test]
fn nothing_changes() {
    let p = Place::new();
    let exe = exe_at();
    let new = VERSION + 1;
    for v in [VERSION, 1] { assert_eq!(release(v, &[("", &exe, "new")]).run(&p), Ok(false), "only a newer one"); }
    assert!(release(new, &[("another-system", &exe, "new"), ("", "app/x.txt", "x")]).run(&p).unwrap_err().contains("isn't there"), "none for this PC");
    let mut damaged = release(new, &[("", &exe, "new")]);
    damaged.data.insert("asset-0".into(), b"nEw".to_vec());
    assert!(damaged.run(&p).unwrap_err().contains("broken"), "a damaged file");
    damaged.data.insert("asset-0".into(), b"new and more".to_vec());
    assert!(damaged.run(&p).unwrap_err().contains("broken"), "another size");
    for at in ["app/../x", "../x", "app/a/b", "app/", "mod/../../x", "mod//x", "C:/x", "app/x:y", "app/NUL.txt", "app/x.", "app\\x", "other/x", "/x", "app/ClaudeUsage.exe "] { assert!(release(new, &[("", &exe, "new"), ("", at, "x")]).run(&p).unwrap_err().contains("broken"), "{at}"); }
    assert!(release(new, &[("", &exe, "new"), ("", &exe.to_uppercase().replace("APP/", "app/"), "x")]).run(&p).unwrap_err().contains("broken"), "one name twice");
    let mut huge = release(new, &[("", &exe, "new")]);
    huge.manifest["files"][0]["size"] = json!(MOST_BYTES + 1);
    assert!(huge.run(&p).unwrap_err().contains("broken") && huge.asked.borrow().is_empty(), "too big: not even read");
    let good = release(new, &[("", &exe, "new")]);
    assert!(run(&p.app, &|w| if w == Want::Signature { Ok(b"signed 5".to_vec()) } else { good.read(w) }, &Pretend).unwrap_err().0.contains("who made"), "a wrong signature");
    assert!(run(&p.app, &|w| good.read(w), &NoKey).unwrap_err().0.contains("who made"), "without a key nothing is taken");
    assert!(good.asked.borrow().is_empty());
    assert!(run(&p.app, &|w| Ok(match w { Want::Signature => b"signed 2".to_vec(), _ => vec![1, 2] }), &Pretend).unwrap_err().0.contains("broken"), "a broken manifest");
    assert_eq!(run(&p.app, &|_| Err(Trouble::new("Couldn't reach GitHub")), &Pretend), Err(Trouble::new("Couldn't reach GitHub")));
    assert!(p.is_untouched());
}

#[test]
fn put_in_place() {
    let p = Place::new();
    let r = release(VERSION + 1, &[("", &exe_at(), "new"), ("any", "app/readme.txt", "hello"), ("another-system", "app/other", "x"), ("any", "mod/usage-button-feed/hooks/register.ts", "ts")]);
    #[cfg(windows)]
    let held = { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).share_mode(1 | 4).open(p.app.join(EXE)).unwrap() }; // As Windows holds a running program.
    assert_eq!(r.run(&p), Ok(true), "a newer one is put in place while the old one runs");
    let text = |n: &str| fs::read_to_string(p.app.join(n)).unwrap_or_default();
    assert_eq!([p.exe(), text(OLD), text("readme.txt"), text("choices.json"), fs::read_to_string(p.hooks.join("register.ts")).unwrap()], ["new", "old", "hello", "mine", "ts"]);
    assert!(!p.app.join(FRESH).exists() && !p.app.join("other").exists());
    #[cfg(windows)] drop(held);
    after("0", &p.app);
    after("999999", &p.app);
    after("x", &p.app);
    assert!(!p.app.join(OLD).exists() && p.exe() == "new", "the old program is cleared away");

    // Without the mod, its files are not even read.
    let q = Place::new();
    fs::remove_dir_all(q.app.parent().unwrap().join("mod")).unwrap();
    let r = release(VERSION + 1, &[("", &exe_at(), "new"), ("any", "mod/usage-button-feed/x.ts", "ts")]);
    assert_eq!(r.run(&q), Ok(true));
    assert!(!q.app.parent().unwrap().join("mod").exists() && r.asked.borrow().len() == 1);
}

#[test]
fn back_again() {
    let p = Place::new();
    assert!(!put_back(&p.app) && p.exe() == "old", "nothing to put back");
    release(VERSION + 1, &[("", &exe_at(), "new")]).run(&p).unwrap();
    assert!(put_back(&p.app) && p.exe() == "old" && !p.app.join(OLD).exists());

    // The old one still runs under its other name when the last new one could not start.
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        fs::write(p.app.join(OLD), "older").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(p.app.join(OLD)).unwrap();
        assert_eq!(release(VERSION + 1, &[("", &exe_at(), "new")]).run(&p), Ok(true));
        assert!(p.exe() == "new" && fs::read_to_string(p.app.join(OLD)).unwrap() == "older");
        drop(held);
        // One that can't be replaced at all stays as it is.
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(p.app.join(EXE)).unwrap();
        assert_eq!(release(VERSION + 1, &[("", &exe_at(), "newer")]).run(&p), Err("Some files were in use. Try again".into()));
        drop(held);
        assert_eq!(p.exe(), "new");
    }
    assert!(start_new(&p.app.join("no such folder")).is_err());
}

#[test]
fn waits_for_the_old_one() {
    let p = Place::new();
    let mut old = process::Command::new(std::env::current_exe().unwrap()).args(["--ignored", "--exact", "update::tests::short"]).stdout(process::Stdio::null()).spawn().unwrap();
    let clock = std::time::Instant::now();
    after(&old.id().to_string(), &p.app);
    assert!(old.try_wait().unwrap().is_some() && clock.elapsed().as_secs() < 10);
}
#[test]
#[ignore = "only started by the test above"]
fn short() { sleep(1000); }

#[test]
fn where_it_reads() {
    use crate::get::{Reply, Url};
    struct Seen(std::sync::Mutex<Vec<String>>, u16);
    impl Transport for Seen { fn ask(&self, u: &Url, _: Duration, _: bool) -> Result<Reply, GetError> { self.0.lock().unwrap().push(format!("{}{}", u.host, u.path)); Ok(Reply { status: self.1, size: Some(3), location: None, body: Box::new(&b"abc"[..]) }) } }
    let f = File { platform: "any".into(), at: "app/x".into(), asset: "x-1.exe".into(), size: 3, sha256: String::new() };
    let t = Seen(Default::default(), 200);
    read_published(&t).unwrap();
    for w in [Want::Manifest, Want::Signature, Want::File(25, &f)] { assert_eq!(read_release(&t, w).unwrap(), b"abc"); }
    assert_eq!(read_release(&t, Want::File(25, &File { size: 2, ..f.clone() })).unwrap_err().0, BROKEN);
    let r = |s: &str| Repo::parse(s).unwrap();
    r("github.com/me/shop").download(&t).unwrap();
    r("github.com/me/shop/tree/a%23b/c+d").download(&t).unwrap();
    let all = t.0.into_inner().unwrap();
    assert_eq!(all[5..], ["codeload.github.com/me/shop/zip/HEAD", "codeload.github.com/me/shop/zip/refs/heads/a%23b/c%2Bd"]);
    assert_eq!(all[..4], ["raw.githubusercontent.com/UskBlue/claude-usability-overlay/HEAD/files/app/Update.cs", "github.com/UskBlue/claude-usability-overlay/releases/latest/download/overlay-release.json",
        "github.com/UskBlue/claude-usability-overlay/releases/latest/download/overlay-release.json.sig", "github.com/UskBlue/claude-usability-overlay/releases/download/v25/x-1.exe"]);
    assert!(r("github.com/me/shop").download(&Seen(Default::default(), 404)).unwrap_err().0.contains("private"));
    assert_eq!(r("github.com/me/shop").download(&Seen(Default::default(), 500)).unwrap_err().0, "Couldn't reach GitHub");
}

/// The mod keeps its own description in .claude-plugin; no other hidden name is let in.
#[test]
fn the_mods_own_folder() {
    for good in ["mod/.claude-plugin/marketplace.json", "mod/usage-button-feed/.claude-plugin/plugin.json", "app/ClaudeUsage.exe"] { assert!(is_safe(good), "{good}"); }
    for bad in ["mod/.git/config", "mod/../x", "mod/.claude-plugin/../../x", "mod/.claude-plugin./x", "app/.claude-plugin", "mod/.claude/settings.json", ".claude-plugin/x"] { assert!(!is_safe(bad), "{bad}"); }
}
