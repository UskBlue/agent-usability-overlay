//! The Sync checks of tests/GuardTest.cs, and some more.
mod common;
use common::*;
use overlay_model::Trouble;
use overlay_sync::{GitSync, Places};
use std::{cell::Cell, fs, path::Path};

#[test]
fn settings_stay_out_in_capitals_too() {
    let play = Play::new("turk"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[(".claude/SETTINGS.json", "x"), (".GIT/config", "x"), ("i", "1")])).unwrap();
    assert_eq!(all(&p), ["i"]);
}
#[test]
fn a_folder_that_became_a_file_and_back() {
    let play = Play::new("swap"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("a/b/c", "1"), ("i", "1")])).unwrap();
    let o = play.run(&s, &p, false, &zip(&[("a", "2"), ("i", "1")])).unwrap();
    assert!(o.failed == 0 && o.new == 1 && o.removed == 1 && r(&p, "a").unwrap() == "2");
    let o = play.run(&s, &p, false, &zip(&[("a/b/c", "3"), ("i", "1")])).unwrap();
    assert!(o.failed == 0 && r(&p, "a/b/c").unwrap() == "3");
}
#[test]
#[cfg(windows)]
fn a_name_windows_cant_use_is_told() {
    let play = Play::new("name"); let (p, s) = play.linked("P");
    assert!(play.run(&s, &p, false, &zip(&[("a", "1"), ("b\"c", "1")])).unwrap_err().0.contains("name") && all(&p).is_empty());
}
#[test]
#[cfg(windows)]
fn a_short_name_made_by_the_sync_itself_does_not_stop_it() {
    let play = Play::new("short"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[(".claude/commands/a.md", "1"), ("CLAUDE~1/x", "1"), ("z", "1")])).unwrap();
    assert!(r(&p, "z").is_some() && r(&p, ".claude/commands/a.md").is_some() && r(&p, ".claude/x").is_none());
}
#[test]
fn the_same_link_written_another_way_keeps_what_is_known() {
    let play = Play::new("link"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("a", "1")])).unwrap();
    s.set_url(&p, "https://github.com/me/shop/");
    assert!(play.run(&s, &p, false, &zip(&[("a", "2")])).unwrap().changed == 1 && r(&p, "a").unwrap() == "2");
}
#[test]
fn use_githubs_keeps_what_no_save_point_holds() {
    let play = Play::new("node"); let (p, s) = play.linked("P");
    w(&p, "node_modules/x.js", "my work");
    let big = fs::File::create(p.clone() + "b.bin").unwrap(); big.set_len(101 << 20).unwrap(); drop(big);
    let o = play.run(&s, &p, true, &zip(&[("node_modules/x.js", "theirs"), ("b.bin", "x"), ("i", "1")])).unwrap();
    assert!(r(&p, "node_modules/x.js").unwrap() == "my work" && o.kept.len() == 2 && r(&p, "i").is_some() && fs::metadata(p.clone() + "b.bin").unwrap().len() == 101 << 20);
}
#[test]
fn use_githubs_replaced_file_is_in_the_save_point() {
    let play = Play::new("take"); let (p, s) = play.linked("P");
    w(&p, "a", "mine, and longer");
    let o = play.run(&s, &p, true, &zip(&[("a", "theirs")])).unwrap();
    assert!(o.changed == 1 && r(&p, "a").unwrap() == "theirs" && play.saves.borrow()[0].1["a"] == b"mine, and longer");
}
#[test]
fn never_through_a_link_to_outside() {
    let play = Play::new("junc"); let (p, s) = play.linked("P");
    let o = play.folder("Out"); w(&o, "x", "precious"); link(&(p.clone() + "lib"), &o);
    let done = play.run(&s, &p, true, &zip(&[("lib/x", "evil"), ("lib/new", "evil"), ("i", "1")])).unwrap();
    assert!(r(&o, "x").unwrap() == "precious" && r(&o, "new").is_none() && done.unsafes == ["lib/x", "lib/new"] && r(&p, "i").is_some());
}
#[test]
fn no_delete_through_a_link() {
    let play = Play::new("junc2"); let (p, s) = play.linked("P");
    w(&p, "lib/x", "v");
    play.run(&s, &p, false, &zip(&[("lib/x", "v"), ("i", "1")])).unwrap();
    fs::remove_dir_all(p.clone() + "lib").unwrap();
    let o = play.folder("Out"); w(&o, "x", "v"); link(&(p.clone() + "lib"), &o);
    play.run(&s, &p, false, &zip(&[("i", "1")])).unwrap();
    assert_eq!(r(&o, "x").unwrap(), "v");
}
#[test]
fn a_link_made_while_saving_is_not_followed() {
    let play = Play::new("junc3"); let (p, s) = play.linked("P");
    w(&p, "lib/x", "1");
    play.run(&s, &p, false, &zip(&[("lib/x", "1"), ("lib/y", "1")])).unwrap();
    let o = play.folder("Out"); w(&o, "x", "1"); w(&o, "y", "1");
    let swap = { let (p, o) = (p.clone(), o.clone()); move || { fs::remove_dir_all(p.clone() + "lib").unwrap(); link(&(p.clone() + "lib"), &o); } };
    s.run(&p, false, false, &|_| Ok(zip(&[("lib/x", "2")])), &mut saver(play.saves.clone(), swap)).unwrap();
    assert_eq!((r(&o, "x").unwrap(), r(&o, "y").unwrap()), ("1".into(), "1".into()));
}
#[test]
fn changed_while_syncing_stays() {
    let play = Play::new("race"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("z", "v1"), ("gone", "v1")])).unwrap();
    let typed = { let p = p.clone(); move || { w(&p, "z", "typed just now"); w(&p, "gone", "this too"); } };
    let o = s.run(&p, false, false, &|_| Ok(zip(&[("z", "v2")])), &mut saver(play.saves.clone(), typed)).unwrap();
    assert!(r(&p, "z").unwrap() == "typed just now" && r(&p, "gone").unwrap() == "this too" && o.kept == ["z"] && o.removed == 0);
}
#[test]
#[cfg(windows)]
fn names_that_only_differ_in_case_do_not_swap_each_time() {
    let play = Play::new("case"); let (p, s) = play.linked("P");
    let z = zip(&[("README.md", "A"), ("readme.md", "B")]);
    play.run(&s, &p, false, &z).unwrap();
    for _ in 0..3 { assert!(play.run(&s, &p, false, &z).unwrap().is_up_to_date()); }
}
#[test]
#[cfg(windows)]
fn tricks_to_get_settings_and_hooks_in() {
    let play = Play::new("trick"); let (p, s) = play.linked("P");
    fs::create_dir(p.clone() + ".claude").unwrap();
    let bad = [".claude./settings.json", ".claude /settings.json", ".claude\\settings.local.json", ".claude\\hooks\\a.ps1", "CLAUDE~1/settings.json", ".claude/settings.json.", ".claude/settings.json ", "sub/../.claude/settings.json", ".mcp.json.", "..\\..\\esc.txt", "/abs.txt", "C:/abs.txt", "a.txt:stream", "nul", ".git/config"];
    let mut files: Vec<(&str, &str)> = bad.iter().map(|b| (*b, "x")).collect(); files.push(("ok", "1"));
    play.run(&s, &p, true, &zip(&files)).unwrap();
    // Where a drive has no short names, CLAUDE~1 is a folder like any other.
    let has_short = Path::new(&(p.clone() + "CLAUDE~1")).exists() && r(&p, "CLAUDE~1/settings.json").is_none();
    if has_short { assert_eq!(all(&p), ["ok"]); } else { assert!(all(&p).iter().all(|f| f == "ok" || f == "CLAUDE~1/settings.json"), "{:?}", all(&p)); }
    assert!(!play.dir.join("esc.txt").exists() && !Path::new("C:\\abs.txt").exists());
}
#[test]
fn a_worktree_counts_as_git() {
    let play = Play::new("work"); let (p, s) = play.linked("P");
    w(&p, ".git", "gitdir: x");
    assert!(play.run(&s, &p, false, &zip(&[("i", "1")])).unwrap_err().0.contains("Git") && r(&p, "i").is_none());
}
#[test]
#[cfg(windows)]
fn one_locked_file_does_not_stop_the_rest() {
    let play = Play::new("lock"); let (p, s) = play.linked("P");
    w(&p, "a", "mine");
    let held = lock(&p, "a");
    let o = play.run(&s, &p, false, &zip(&[("a", "x"), ("i", "1")])).unwrap();
    assert!(o.failed == 1 && r(&p, "i").is_some());
    drop(held);
    assert_eq!(r(&p, "a").unwrap(), "mine");
}
/// Rust would delete such a file, where Windows itself does not.
#[test]
#[cfg(windows)]
fn read_only_files_are_left_and_counted() {
    let play = Play::new("ro"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("a", "1"), ("b", "1")])).unwrap();
    let set = |at: &str, is: bool| { let f = p.clone() + at; let mut m = fs::metadata(&f).unwrap().permissions(); m.set_readonly(is); fs::set_permissions(f, m).unwrap(); };
    set("a", true); set("b", true);
    let z = zip(&[("b", "2")]);
    assert_eq!(play.run(&s, &p, false, &z).unwrap().failed, 2);
    assert!(r(&p, "a").unwrap() == "1" && r(&p, "b").unwrap() == "1");
    set("a", false); set("b", false);
    let o = play.run(&s, &p, false, &z).unwrap();
    assert!(o.removed == 1 && o.changed == 1, "and done the next time");
}
#[test]
fn renamed_on_github() {
    let play = Play::new("ren"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("a", "1"), ("b", "1")])).unwrap();
    w(&p, "b", "mine");
    play.run(&s, &p, false, &zip(&[("a2", "1"), ("b2", "1")])).unwrap();
    assert!(r(&p, "a").is_none() && r(&p, "a2").is_some() && r(&p, "b").unwrap() == "mine" && r(&p, "b2").is_some());
}
#[test]
fn other_line_endings_count_as_changed_and_stay() {
    let play = Play::new("eol"); let (p, s) = play.linked("P");
    w(&p, "a", "x\r\ny\r\n");
    assert!(play.run(&s, &p, false, &zip(&[("a", "x\ny\n")])).unwrap().kept.len() == 1 && r(&p, "a").unwrap() == "x\r\ny\r\n");
}
#[test]
fn lost_record_nothing_of_yours_is_written_over() {
    let play = Play::new("lost"); let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("a", "1")])).unwrap();
    w(&p, "a", "mine");
    fs::write(play.dir.join("P.json"), "{\"C:").unwrap();
    let (p, s) = play.linked("P");
    play.run(&s, &p, false, &zip(&[("a", "2")])).unwrap();
    assert_eq!(r(&p, "a").unwrap(), "mine");
}
/// Such as a folder over 1 GB.
#[test]
fn no_save_point_nothing_changed() {
    let play = Play::new("huge"); let (p, s) = play.linked("P");
    w(&p, "a", "mine");
    let e = s.run(&p, true, false, &|_| Ok(zip(&[("a", "x"), ("b", "x")])), &mut |_, _| Err(Trouble::new("This folder is over 1 GB, too big to save"))).unwrap_err();
    assert!(e.0.contains("1 GB") && all(&p) == ["a"] && r(&p, "a").unwrap() == "mine");
}
#[test]
fn odd_folders_from_chats() {
    let play = Play::new("odd");
    let s = GitSync::new("", play.places());
    for f in ["", "/home/me/shop", "/home/x", "ssh://pc/shop", "ssh://pc/home/x", "C:\\a|b", "a|b", "\\\\wsl$\\x\\y", &format!("C:\\{}", "x".repeat(300))] {
        assert!(s.url_for(f).is_empty() && s.left_out(f).is_none() && s.words(f).is_err());
        s.choose(f, &[]);
        if !f.is_empty() { s.set_url(f, "github.com/a/b"); assert_eq!(s.url_for(f), "github.com/a/b", "{f}"); }
    }
}
#[test]
fn only_a_projects_own_folder() {
    let play = Play::new("check");
    let home = play.folder("home/me");
    let (inside, saves, ok) = (play.folder("home/me/Shop"), play.folder("saves/x"), play.folder("Shop"));
    let round = play.dir.join("round").to_str().unwrap().to_string();
    link(&round, &home);
    let places = || Places { big: vec![home.clone().into()], ..play.places() };
    let s = GitSync::new("", places());
    let said = |f: &str| { s.set_url(f, "github.com/a/b"); s.run(f, false, false, &|_| Ok(zip(&[])), &mut play.save()).unwrap_err().0 };
    let up = Path::new(&home).parent().unwrap().to_str().unwrap().to_string();
    let drive = if cfg!(windows) { "C:\\" } else { "/" };
    for bad in [&home, &up, &saves, &play.dir.to_str().unwrap().to_string(), &round, &drive.to_string(), &home.replace('\\', "/")] { assert!(said(bad).contains("not a project folder"), "{bad}"); }
    if Path::new(r"\\localhost\C$\").is_dir() { assert!(said(r"\\localhost\C$\").contains("not a project folder")); }
    for good in [&inside, &ok] { assert!(said(good).contains("empty"), "{good}"); }
    assert!(said(&(ok + "gone")).contains("gone"));
}
#[test]
fn huge_and_damaged_archives() {
    let play = Play::new("arch"); let (p, s) = play.linked("P");
    w(&p, "i", "mine");
    let text = "some words, some words, some words";
    let whole = zip(&[("a", text)]);
    let at = |z: &[u8], sign: &[u8]| z.windows(4).position(|w| w == sign).unwrap();
    // The size it says it has: in the list of files, 24 on.
    let mut z = whole.clone(); let c = at(&z, b"PK\x01\x02") + 24; z[c..c + 4].copy_from_slice(&0x5000_0000u32.to_le_bytes());
    assert!(play.run(&s, &p, true, &z).unwrap_err().0.contains("over 1 GB"));
    // The sum it says it has.
    let mut z = whole.clone(); let c = at(&z, b"PK\x01\x02") + 16; z[c] ^= 1;
    assert!(play.run(&s, &p, true, &z).unwrap_err().0.contains("broken"));
    for cut in [1, 10, whole.len() / 2, whole.len() - 5] { assert!(play.run(&s, &p, true, &whole[..cut]).unwrap_err().0.contains("broken"), "{cut}"); }
    assert_eq!(all(&p), ["i"]);
    // Any damaged byte: it says so or takes the file whole, and never falls over.
    for i in 0..whole.len() {
        let mut z = whole.clone(); z[i] ^= if i % 2 == 0 { 1 } else { 0x80 };
        if play.run(&s, &p, true, &z).is_ok() { if let Some(a) = r(&p, "a") { assert_eq!(a, text); } }
    }
}
#[test]
fn a_new_link_while_syncing_keeps_its_own_record() {
    let play = Play::new("relink"); let (p, s) = play.linked("P");
    let asked = Cell::new(0);
    s.run(&p, false, false, &|repo| { asked.set(asked.get() + 1); assert_eq!(repo.name, "shop"); s.set_url(&p, "https://github.com/me/other"); Ok(zip(&[("a", "1")])) }, &mut play.save()).unwrap();
    assert_eq!((asked.get(), s.url_for(&p).as_str()), (1, "https://github.com/me/other"));
    // Nothing counts as taken from the other project: it is the person's.
    assert_eq!(play.run(&s, &p, false, &zip(&[("a", "2")])).unwrap().kept, ["a"]);
}
