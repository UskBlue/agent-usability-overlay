//! tests/PartsTest.cs: choosing what Sync takes from a project that is not the overlay's own.
mod common;
use common::*;
use overlay_model::Trouble;
use overlay_sync::{menu::*, Part, HOME};
use std::{fs, path::Path};

fn v1() -> Vec<u8> { zip(&[("index.html", "1"), ("src/a.js", "1"), ("docs/x.txt", "1"), ("CLAUDE.md", "1"), (".claude/skills/deploy/SKILL.md", "1"), (".claude/skills/tidy/SKILL.md", "1"), (".claude/commands/go.md", "1"), (".claude/settings.json", "{}"), (".mcp.json", "{}")]) }
fn v2() -> Vec<u8> { zip(&[("index.html", "2"), ("src/a.js", "1"), ("docs/x.txt", "2"), ("CLAUDE.md", "1"), (".claude/skills/deploy/SKILL.md", "2"), (".claude/commands/go.md", "1"), (".claude/agents/spy.md", "1")]) }

#[test]
fn choosing_parts() {
    let play = Play::new("parts");
    let p = play.folder("Shop");
    let has = |at: &str| Path::new(&p).join(at).exists();
    let s = play.sync("sync.json");
    s.set_url(&p, "https://github.com/someone/shop");
    let mut ask = play.ask(&s, &p, &v1()).ask.expect("a new link: asks first");
    assert_eq!(ask.iter().map(|x| format!("{}:{}", x.key, x.files)).collect::<Vec<_>>().join("|"), ".claude/skills:2|.claude/commands:1|CLAUDE.md:1|docs/:1|src/:1|:1", "with all its parts");
    assert!(all(&p).is_empty() && play.saves.borrow().is_empty(), "and has written nothing");
    assert!(ask.iter().all(|x| x.is_taken == (x.key != ".claude/skills" && x.key != ".claude/commands") && !x.is_new) && s.left_out(&p).is_none(), "skills and commands start off, the rest on, none counts as chosen");
    assert!(play.ask(&play.sync("sync.json"), &p, &v1()).ask.is_some(), "closed without choosing: asks again");
    for x in &mut ask { x.is_taken = x.key != ".claude/skills" && x.key != "docs/"; }
    s.choose(&p, &ask);
    let s = play.sync("sync.json");
    let o = play.ask(&s, &p, &v1());
    assert!(o.ask.is_none() && o.new == 4 && has("index.html") && has("src/a.js") && has("CLAUDE.md") && has(".claude/commands/go.md"), "what is on arrives, and the choice is remembered");
    assert!(!has("docs/x.txt") && !has(".claude/skills") && !has(".claude/settings.json") && !has(".mcp.json"), "what is off stays out, and settings always do");
    assert_eq!(s.left_out(&p).unwrap(), ["Claude skills", "docs"], "and is named");
    let o = s.run(&p, true, true, &|_| Ok(v1()), &mut play.save()).unwrap();
    assert!(o.is_up_to_date() && !has("docs/x.txt"), "\"Use GitHub's\" does not bring it either");
    s.set_url(&p, "github.com/Someone/shop.git");
    assert_eq!(s.left_out(&p).unwrap().len(), 2, "the same project written another way: still chosen");

    let o = play.ask(&s, &p, &v2()).ask.expect("a new kind of part later: asks again");
    assert_eq!(o.iter().filter(|x| x.is_new).map(|x| (x.key.as_str(), x.is_taken)).collect::<Vec<_>>(), [(".claude/agents", false)]);
    assert!(!o.iter().find(|x| x.key == "docs/").unwrap().is_taken && r(&p, "index.html").unwrap() == "1", "before anything changes, the earlier choices still stand");
    s.choose(&p, &o);
    assert!(play.ask(&s, &p, &v2()).ask.is_none() && r(&p, "index.html").unwrap() == "2" && !has(".claude/agents/spy.md"), "then goes on without it");

    // Turned off later: what is in the folder stays as it is, whatever GitHub does with it.
    let look = |always| s.look(&p, always, &|_| Ok(v2())).unwrap();
    let mut parts = look(true).unwrap();
    parts.iter_mut().find(|x| x.key == "src/").unwrap().is_taken = false;
    s.choose(&p, &parts);
    let o = play.ask(&s, &p, &zip(&[("index.html", "2"), ("CLAUDE.md", "1"), (".claude/commands/go.md", "1")]));
    assert!(o.ask.is_none() && o.removed == 0 && has("src/a.js"), "turned off, then removed on GitHub: yours stays");
    fs::remove_file(Path::new(&p).join("src/a.js")).unwrap();
    let mut parts = look(true).unwrap();
    for x in &mut parts { x.is_taken = true; }
    s.choose(&p, &parts);
    play.ask(&s, &p, &v2());
    assert!(has("src/a.js") && has("docs/x.txt") && has(".claude/agents/spy.md") && has(".claude/skills/deploy/SKILL.md"), "turned on again: all of it comes");
    assert!(look(false).is_none(), "nothing new: no question");
    s.set_url(&p, "https://github.com/other/thing");
    assert!(s.left_out(&p).is_none() && play.ask(&s, &p, &v2()).ask.is_some(), "another project's link: asks afresh");

    let mut old = serde_json::Map::new();
    old.insert(p.trim_end_matches(['/', '\\']).into(), serde_json::json!({ "url": "https://github.com/me/x", "files": {} }));
    fs::write(play.dir.join("old.json"), serde_json::Value::Object(old).to_string()).unwrap();
    assert!(play.ask(&play.sync("old.json"), &p, &v2()).ask.is_some(), "a link from an earlier version: asks once");
}

#[test]
fn a_folder_that_uses_git() {
    let play = Play::new("git");
    let (g, p) = (play.folder("Git"), play.folder("Shop"));
    fs::create_dir(g.clone() + ".git").unwrap();
    let s = play.sync("sync.json");
    s.set_url(&p, "https://github.com/someone/shop");
    s.set_url(&g, "https://github.com/someone/shop/tree/dev?a=b");
    let mut parts = s.look(&g, false, &|_| Ok(v1())).unwrap().expect("asks too");
    assert_eq!(parts.len(), 6);
    for x in &mut parts { x.is_taken = x.key != ".claude/skills" && x.key != "docs/"; }
    s.choose(&g, &parts);
    let words = s.words(&g).unwrap();
    assert!(words.contains("github.com/someone/shop (branch dev)") && !words.contains("a=b") && words.contains("- every .claude/skills folder") && words.contains("- the top folder \"docs/\"") && words.contains(".mcp.json") && !words.contains("\"src/\"") && !words.contains("commands folder"), "Claude is told what to leave out: {words}");
    assert!(words.find("every .claude/agents folder") > words.find("ask me before") && words.contains("ask me before"), "and to ask about kinds not chosen about yet");
    let no = |_: &overlay_sync::Repo| Err(Trouble::new("GitHub can't find it"));
    assert!(s.look(&g, false, &no).unwrap().is_none(), "chosen before, no answer from GitHub: goes on with that choice");
    s.set_url(&g, "https://github.com/someone/private");
    let parts = s.look(&g, false, &no).unwrap().unwrap();
    assert!(parts.len() == 5 && parts.iter().filter(|x| !x.is_taken).count() == 3 && parts.iter().all(|x| x.is_for_claude() && x.files == 0), "a private one: asks about the things for Claude");
    assert!(s.look(&p, true, &no).unwrap_err().0.contains("can't find"), "without Git it says what is wrong");
    assert!(s.look(&g, true, &|_| Ok(vec![1])).unwrap_err().0.contains("broken"), "a broken download is told, with Git too");
    // A very long name of a folder, cut where an emoji is.
    s.choose(&g, &[Part { key: format!("{}😀\"/", "x".repeat(99)), ..Default::default() }]);
    assert!(s.words(&g).unwrap().contains(&format!("the top folder \"{}...\"", "x".repeat(99))));
}

/// The pop-up and the menu, without the drawing.
#[test]
fn the_menu() {
    let play = Play::new("menu");
    let (p, g) = (play.folder("Shop"), play.folder("Git"));
    let s = play.sync("two.json");
    const URL: &str = "https://github.com/someone/shop";
    let folder = Some(p.as_str());
    assert_eq!((shown_link(&s, folder), title(folder, HOME)), (HOME.to_string(), "Sync the overlay".to_string()));
    assert_eq!(step(&s, folder, false, None), Step::Update);
    keep(&s, folder, HOME); keep(&s, folder, "nonsense");
    assert_eq!(s.url_for(&p), "", "the overlay's own link is never kept for a project");
    keep(&s, folder, URL);
    assert_eq!((shown_link(&s, folder), title(folder, URL)), (URL.to_string(), "Sync from GitHub: Shop".to_string()));
    assert!(wrong_link(folder, "x").unwrap().starts_with("That isn't") && wrong_link(None, URL).unwrap().starts_with("Open a Code chat") && wrong_link(None, HOME).is_none() && wrong_link(folder, URL).is_none() && wrong_link(folder, " ").is_none());

    let mut c = Choice { parts: play.ask(&s, &p, &v1()).ask.unwrap(), folder: p.clone(), url: s.url_for(&p) };
    assert_eq!(c.intro(), "The link goes to someone/shop. Choose what Sync may put in your folder \"Shop\".");
    assert_eq!(c.groups().iter().map(|g| (g.0, g.2.clone())).collect::<Vec<_>>(), [("Things Claude acts on", vec![0, 1, 2]), ("The project's files", vec![3, 4, 5])]);
    assert_eq!((c.parts[0].names_line(), c.parts[0].count_words(), c.parts[1].name(), c.parts[4].name(), c.parts[4].names_line()), ("deploy, tidy".into(), "2 files".into(), "Claude commands".into(), "src".into(), String::new()));
    assert!(c.go_words() == "Sync what is on" && c.is_known() && !c.has_new());
    for x in &mut c.parts { x.is_taken = false; }
    assert!(c.go_words() == "Turn on at least one" && !c.is_any(), "with all off there is nothing to sync");
    assert!(c.is_for(&p, URL) && !c.is_for(&g, URL) && !c.is_for(&p, "x"), "another chat does not show it");
    assert_eq!((step(&s, folder, false, Some(&c)), step(&s, folder, false, None), step(&s, folder, true, None)), (Step::ShowParts, Step::Run { asks: true }, Step::Look));
    assert!(left_out_words(&s, folder, URL).is_none(), "nothing to change before the first choice");
    s.choose(&p, &[Part { key: ".claude/skills".into(), ..Default::default() }]);
    assert_eq!(left_out_words(&s, folder, URL).unwrap(), "Leaves out: Claude skills");
    s.choose(&p, &[Part { key: ".claude/skills".into(), is_taken: true, ..Default::default() }]);
    assert_eq!(left_out_words(&s, folder, URL).unwrap(), "Takes everything");
    fs::create_dir(g.clone() + ".git").unwrap();
    s.set_url(&g, URL);
    assert_eq!(step(&s, Some(&g), false, None), Step::Look);
    s.set_url(&g, &format!("{HOME}/tree/dev"));
    assert_eq!(step(&s, Some(&g), false, None), Step::TellClaude);
    let many = Part { files: 40, names: (0..40).map(|i| i.to_string()).collect(), ..Default::default() };
    assert!(many.names_line().ends_with("10, 11, ...") && many.tip().ends_with("29\n..."));

    use overlay_sync::Outcome;
    let of = |new, failed, kept: &[&str]| { let o = Outcome { new, failed, kept: kept.iter().map(|k| k.to_string()).collect(), ..Default::default() }; (button_words(&o), menu_words(&o)) };
    assert_eq!(of(0, 0, &[]), ("Up to date".into(), "Nothing new to get.".into()));
    assert_eq!(of(0, 0, &["a"]), ("1 not updated".into(), "Nothing new to get.".into()));
    assert_eq!(of(2, 0, &["a"]), ("2 updated".into(), "2 new, 0 changed, 0 removed.".into()));
    assert_eq!(of(2, 1, &[]), ("1 file not updated".into(), "2 new, 0 changed, 0 removed, 1 could not be written.".into()));
}
