//! The gallery page in a real browser, without a window: Chrome or Edge in its headless way, with a profile of its own. Skipped where there is none.
use overlay_actions::{gallery, picks::{Got, Walks}, Choices};
use std::{fs, path::{Path, PathBuf}, process::Command};

const CODE: &str = "ABCDEFGHJKMNPQRSTUVW";

fn browser() -> Option<PathBuf> {
    let folders = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].into_iter().filter_map(std::env::var_os).map(PathBuf::from);
    let mut all: Vec<PathBuf> = folders.flat_map(|f| [f.join("Google/Chrome/Application/chrome.exe"), f.join("Microsoft/Edge/Application/msedge.exe")]).collect();
    all.extend(["/usr/bin/google-chrome", "/usr/bin/chromium"].map(PathBuf::from));
    all.into_iter().find(|p| p.is_file())
}
fn unbase(s: &str) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (vec![], 0u32, 0);
    for b in s.bytes() {
        let Some(v) = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|c| *c == b) else { continue };
        (bits, n) = (bits << 6 | v as u32, n + 6);
        if n >= 8 { n -= 8; out.push((bits >> n) as u8); bits &= (1 << n) - 1; }
    }
    out
}

#[test]
fn the_wall_in_a_browser() { try_page("Wall", "Wall", &["1. Explain 5, \"Fifth\"", "2. Build 3, \"Third\". My comment: said here", "3. Mix 2, \"Second\" with 4, \"Fourth\"", "4. Build 1, \"First\". My comment: on the first"]); }
#[test]
fn the_slides_in_a_browser() { try_page("Slide show", "Slides", &["1. Explain 5, \"Fifth\"", "2. Build 3, \"Third\"", "3. Mix 2, \"Second\" with 4, \"Fourth\"", "4. Build 1, \"First\""]); }
#[test]
fn the_minimal_page_in_a_browser() { try_page("Minimal", "Minimal", &["1. Build 3, \"Third\". My comment: said here", "2. Explain 5, \"Fifth\"", "3. Build 1, \"First\". My comment: on the first"]); }

fn try_page(chosen: &str, look: &str, steps: &[&str]) {
    let Some(browser) = browser() else { println!("No browser here, so the page was not tried."); return };
    let dir = std::env::temp_dir().join(format!("overlay-page-{look}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let folder = dir.to_str().unwrap();
    let id = gallery::prepare(folder, &{ let mut c = Choices::new(Path::new("")); c.look = chosen.into(); c }, CODE).unwrap().id;
    let home = gallery::folder_of(folder, &id).unwrap();
    let ideas: Vec<String> = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth"].iter().enumerate().map(|(i, n)| format!(r#"["{n}","Does it.","",{},{},1,"Y|b 20 20 90 60 B"]"#, i % 2, [2, 2, 1, 2, 1, 3][i])).collect();
    let ideas = format!(r#"{{"title":"Test","groups":["A","B"],"ideas":[{}]}}"#, ideas.join(","));
    fs::write(home.join("ideas.json"), &ideas).unwrap();
    // A page from a file may not fetch, so the ideas go in the page, as the note in it says.
    let page = fs::read_to_string(home.join("index.html")).unwrap();
    let page = page.replace(r#"id="ideas"></script>"#, &format!(r#"id="ideas">{ideas}</script><script>const LOOK = '{look}';{}</script>"#, include_str!("page.js")));
    let file = dir.join("try.html");
    fs::write(&file, page).unwrap();
    let out = Command::new(browser).args(["--headless=new", "--disable-gpu", "--no-first-run", "--disable-extensions", "--host-resolver-rules=MAP * ~NOTFOUND", "--window-size=1200,900", "--virtual-time-budget=5000", "--dump-dom"])
        .arg(format!("--user-data-dir={}", dir.join("profile").display())).arg(format!("file:///{}", file.display().to_string().replace('\\', "/"))).output().unwrap();
    let dom = String::from_utf8_lossy(&out.stdout).into_owned();
    let part = |id: &str| dom.split(&format!("<pre id=\"{id}\">")).nth(1).and_then(|t| t.split("</pre>").next()).unwrap_or_else(|| panic!("no answer: {dom:.600} {}", String::from_utf8_lossy(&out.stderr))).to_string();
    assert_eq!(part("said"), "fine");

    // What the page copies is read by the overlay, and keeps the person's order.
    let mut walks = Walks::new(&dir.join("walks.json"));
    walks.add(CODE, &id, folder, "chat", 1000);
    let copied = String::from_utf8(unbase(&part("copied"))).unwrap();
    let Got::Picks(walk, picks) = walks.take(&copied, 2000) else { panic!("{copied}") };
    let words = picks.keep(&walk);
    let at: Vec<usize> = steps.iter().map(|w| words.find(w).unwrap_or_else(|| panic!("{w}: {words}"))).collect();
    assert!(at.is_sorted() && words.contains("4, \"Fourth\". My comment: not picked, <b>but</b> \"noted\"") && words.contains("Not for me: 6, \"Sixth\""), "{words}");
    let _ = fs::remove_dir_all(&dir);
}
