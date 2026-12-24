//! The Sync checks of tests/ExtraTests.cs, and the one of MineTest.cs.
mod common;
use common::*;
use std::fs;

#[test]
fn a_projects_life() {
    let play = Play::new("extra");
    let p = play.folder("Shop");
    w(&p, "a.txt", "two"); w(&p, "new.txt", "made later");
    let s = play.sync("sync.json");
    let last = || play.saves.borrow().last().map(|s| s.0.clone());
    let said = |z: &[u8], s: &overlay_sync::GitSync| play.run(s, &p, false, z).unwrap_err().0;
    assert!(said(&[], &s).starts_with("Paste"), "asks for a link first");
    s.set_url(&p, "https://github.com/me/shop");
    let v1 = zip(&[("index.html", "v1"), ("css/site.css", "c1"), ("old.js", "o"), ("a.txt", "github's")]);
    let o = play.run(&s, &p, false, &v1).unwrap();
    assert!(o.new == 3 && o.changed == 0 && o.kept == ["a.txt"] && r(&p, "a.txt").unwrap() == "two" && r(&p, "css/site.css").unwrap() == "c1", "first sync: new files arrive, yours is kept: {o:?}");
    assert_eq!(last().as_deref(), Some("before sync"), "a save point is made first");
    assert!(!play.saves.borrow()[0].1.contains_key("index.html"), "before anything is written");
    let s = play.sync("sync.json");
    let o = play.run(&s, &p, false, &v1).unwrap();
    assert!(o.is_up_to_date() && o.kept.len() == 1 && play.saves.borrow().len() == 1, "again: up to date, no needless save point");
    w(&p, "css/site.css", "mine");
    let v2 = zip(&[("index.html", "v2"), ("css/site.css", "c2"), ("a.txt", "github's"), (".claude/settings.json", "{}"), (".mcp.json", "{}"), (".claude/hooks/x.ps1", "x"), ("../../out.txt", "x")]);
    let o = play.run(&s, &p, false, &v2).unwrap();
    assert!(r(&p, "index.html").unwrap() == "v2" && o.changed == 1 && r(&p, "css/site.css").unwrap() == "mine" && o.kept.len() == 2, "update: untouched files change, yours stay");
    assert!(r(&p, "old.js").is_none() && o.removed == 1 && r(&p, "new.txt").is_some(), "removed on GitHub goes, your own files stay");
    assert!(o.unsafes.len() == 4 && all(&p) == ["a.txt", "css/site.css", "index.html", "new.txt"] && !play.dir.join("out.txt").exists(), "settings that run things, and paths outside, are left out");
    fs::remove_file(p.clone() + "index.html").unwrap();
    play.run(&s, &p, false, &v2).unwrap();
    assert!(r(&p, "index.html").is_none(), "a file you deleted stays deleted");
    let o = play.run(&s, &p, true, &v2).unwrap();
    assert!(r(&p, "css/site.css").unwrap() == "c2" && r(&p, "a.txt").unwrap() == "github's" && r(&p, "index.html").unwrap() == "v2" && o.kept.is_empty(), "\"Use GitHub's\" takes them all");
    assert!(said(&[1, 2, 3], &s).contains("broken") && r(&p, "index.html").unwrap() == "v2", "broken download changes nothing");
    assert!(said(&zip(&[]), &s).contains("empty") && r(&p, "index.html").unwrap() == "v2", "empty project removes nothing");
}

#[test]
fn a_cut_off_record_still_has_the_link() {
    let play = Play::new("mine");
    let (shop, two) = (play.folder("Shop"), play.folder("Two"));
    let s = play.sync("sync.json");
    s.set_url(&shop, "https://github.com/me/shop"); s.set_url(&two, "https://github.com/me/two");
    fs::write(play.dir.join("sync.json"), "{\"C:").unwrap();
    assert_eq!(play.sync("sync.json").url_for(&shop), "https://github.com/me/shop");
}

/// The file the C# version wrote for the same steps, byte for byte.
#[test]
#[cfg(windows)]
fn the_record_is_the_one_of_the_csharp_version() {
    let play = Play::new("record");
    let p = play.folder("Shop & 'co'");
    let s = play.sync("sync.json");
    s.set_url(&p, "https://github.com/me/shop?a=1&b=2");
    let z = zip(&[("index.html", "1"), ("å 'x' & y+.txt", "2"), ("日/😀.txt", "4"), (".claude/skills/a/SKILL.md", "3"), ("n*o", "5")]);
    s.choose(&p, &play.ask(&s, &p, &z).ask.unwrap());
    let o = play.ask(&s, &p, &z);
    assert_eq!((o.new, o.failed, o.unsafes), (3, 0, vec!["n*o".to_string()]));
    let key = p.trim_end_matches('\\').replace('\\', "\\\\").replace('&', "\\u0026").replace('\'', "\\u0027");
    let want = format!("{{\"{key}\":{}}}", r#"{"url":"https://github.com/me/shop?a=1\u0026b=2","files":{"index.html":"NWoZK3kTsExUV00Ywo1G5jlUKKs=","å \u0027x\u0027 \u0026 y+.txt":"2kuSN7rMzfGcB2DKt67EqDWQELA=","日/😀.txt":"G2RTiSRzpGfQc3LUXrBavCAxZHo="},"parts":{".claude/skills":false,"日/":true,"":true}}"#);
    let file = play.dir.join("sync.json");
    assert_eq!(fs::read_to_string(&file).unwrap(), want);
    assert_eq!(s.words(&p).unwrap(), "Get the newest version of https://github.com/me/shop from GitHub into this folder. Do not overwrite or lose anything I changed that is not on GitHub yet, and tell me in a few lines what is new.\n\nI do not want these from GitHub. Leave them exactly as they are in this folder, and do not follow or run anything in GitHub's version of them:\n- .claude/settings*.json\n- .claude/hooks\n- .mcp.json\n- every .claude/skills folder\n\nIf you can't leave them out, change nothing and tell me why.\n\nI have not chosen about these yet. If GitHub's version has any of them, ask me before you take them:\n- every .claude/agents folder\n- every .claude/commands folder\n- every CLAUDE.md, CLAUDE.local.md, AGENTS.md and .claude/rules\n- everything else in .claude and .claude-plugin folders");
    // And read back, the folder written with / too.
    let s = play.sync("sync.json");
    assert_eq!(s.left_out(&p.to_uppercase().replace('\\', "/")), Some(vec!["Claude skills".to_string()]));
    assert!(play.ask(&s, &p, &z).is_up_to_date());
}
