//! The ready-made page of a GalleryWalk, and the lists that go with it. Claude writes only the ideas; the page, the numbers and the memory of
//! old ideas are the overlay's. Everything read back here was written by a chat, or came with someone's project, so it is checked.
use crate::{ask::{self, Idea, IDEAS}, local::Local, menu, paths::{self, is_link, read_text}, Choices};
use overlay_model::{json::{items, str}, one_line};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, fs, io::{self, ErrorKind, Write}, path::{Path, PathBuf}, time::Duration};

/// The pages of all looks in one. What only some have stands in ⟦Wall Slides⟧ to ⟦/⟧, never one in another; `page` leaves out the rest.
/// Claude reads a page before it publishes it, so each stays small and plain, and holds nothing of the other looks.
const SOURCE: &str = include_str!("../../../../files/gallery/source.html");
/// What a walk in a Claude project is told in the note, where the overlay can't send it.
const PROJECT: &str = "Project";
const SETTINGS: &str = r#"<script type="application/json" id="settings">"#;
const IN_PAGE: &str = r#"<script type="application/json" id="ideas">"#;
const MARK: &str = "<!-- GalleryWalk page, made by the Agent Usability Overlay.";
/// Names of old ideas, for Claude to read in place of the whole list.
pub const OLD: &str = "old-ideas.txt";
/// The words of a walk that starts in a new chat.
pub const WORDS: &str = "walk.md";
const LIST: &str = "ideas.jsonl";
const MARKS: &str = "marks.json";
/// No file of ideas is longer, and no list of names.
const MOST_BYTES: u64 = 4_000_000;
const MOST_OLD: usize = 600;
/// As many as the page shows.
const MOST_IN_ONE: usize = 500;
/// A walk that was never made leaves an empty page behind. It goes after this long.
const UNUSED: Duration = Duration::from_secs(2 * 24 * 3600);

/// What the person thought of an old idea.
pub const PICKED: &str = "picked";
pub const BUILT: &str = "built";
pub const NO: &str = "no";

/// A walk whose page is in place: the name of its folder in gallery-walk, and whether there is a list of old ideas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready { pub id: String, pub has_old: bool }

fn dir_of(folder: &str) -> PathBuf { Path::new(folder).join(IDEAS) }
/// Only names as made here lead to a folder.
pub fn is_id(id: &str) -> bool { id.len() == 15 && id.bytes().enumerate().all(|(i, b)| match i { 4 | 7 | 10 => b == b'-', 0..=9 => b.is_ascii_digit(), _ => matches!(b, b'0'..=b'9' | b'a'..=b'f') }) }
pub fn folder_of(folder: &str, id: &str) -> Option<PathBuf> { is_id(id).then(|| dir_of(folder).join(id)).filter(|d| d.is_dir() && !is_link(d) && !is_link(&dir_of(folder))) }

/// A file of a sane size, or nothing.
fn some(path: &Path) -> Option<String> { fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= MOST_BYTES)?; read_text(path).ok() }
fn inside<'a>(page: &'a str, start: &str) -> Option<&'a str> { let from = page.find(start)? + start.len(); page[from..].split("</script>").next() }
fn is_ours(page: &str) -> bool { page.lines().nth(1).is_some_and(|l| l.starts_with(MARK)) }

fn look(c: &Choices) -> &str { if c.look == "Slide show" { "Slides" } else { &c.look } }
/// Minimal shows no drawings, so Claude writes none: they are most of what it would write.
pub fn has_drawings(c: &Choices) -> bool { c.look != "Minimal" }
/// The page of one look (Wall, Minimal or Slides), with no trace of the others.
pub fn page(look: &str, is_project: bool) -> String {
    let mut parts = SOURCE.split('⟦');
    let mut s = parts.next().unwrap_or("").to_string();
    for part in parts {
        let (tags, text) = part.split_once('⟧').unwrap_or(("/", part));
        if tags == "/" || tags.split(' ').any(|t| t == look || is_project && t == PROJECT) { s += text; }
    }
    s
}
/// The name of a new walk's folder. One in a project has no folder, but such a name too.
pub fn new_id() -> String { format!("{}-{}", Local::now().day(), &crate::courier::new_number()[..4]) }

/// Puts the page of a new walk in the project's folder. `code` is what the overlay knows the picks by.
pub fn prepare(folder: &str, c: &Choices, code: &str) -> io::Result<Ready> {
    let dir = dir_of(folder);
    // A folder that is gone is not made again, and one that leads somewhere else is not written to.
    if folder.is_empty() || !Path::new(folder).is_dir() || is_link(&dir) { return Err(ErrorKind::NotFound.into()); }
    fs::create_dir_all(&dir)?;
    tidy(&dir);
    let _ = collect(folder);
    let past = ask::past(folder);
    let has_old = c.is_remembering && !past.is_empty();
    if has_old { paths::write(&dir.join(OLD), old_ideas(&past).as_bytes())?; }
    let first = past.iter().map(|i| i.number).max().unwrap_or(0).max(0).min(1_000_000) + 1;
    for _ in 0..20 {
        let id = new_id();
        match fs::create_dir(dir.join(&id)) { Err(e) if e.kind() == ErrorKind::AlreadyExists => continue, made => made? }
        let settings = json!({ "code": code, "walk": id, "first": first, "keep": c.is_remembering });
        let page = page(look(c), false);
        let (before, rest) = page.split_once(SETTINGS).ok_or(ErrorKind::InvalidData)?;
        let after = rest.split_once("</script>").ok_or(ErrorKind::InvalidData)?.1;
        paths::write(&dir.join(&id).join("index.html"), format!("{before}{SETTINGS}{settings}</script>{after}").as_bytes())?;
        return Ok(Ready { id, has_old });
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Takes away pages that never got ideas. Only what was put there by `prepare`: a folder with anything else in it stays.
fn tidy(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        if !is_id(&e.file_name().to_string_lossy()) || is_link(&path) { continue; }
        let names: Vec<String> = fs::read_dir(&path).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        if names.iter().any(|n| n != "index.html" && n != WORDS) { continue; }
        let page = path.join("index.html");
        let is_old = fs::metadata(&page).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > UNUSED));
        let is_empty = some(&page).is_some_and(|p| is_ours(&p) && inside(&p, IN_PAGE).is_some_and(|i| i.trim().is_empty()));
        if is_old && is_empty { for n in names { let _ = paths::delete(&path.join(n)); } let _ = fs::remove_dir(&path); }
    }
}

/// The names of old ideas, the newest last. What the person thought of them says what they like.
fn old_ideas(past: &[Idea]) -> String {
    let mut s = "Names of old ideas. Don't repeat or reword any of them. + is one I picked, - is not for me: lean toward what is like the +, and stay away from what is like the -.\n".to_string();
    for i in &past[past.len().saturating_sub(MOST_OLD)..] {
        s += match i.mark.as_str() { PICKED | BUILT => "+ ", NO => "- ", _ => "" };
        s += &one_line(ask::cut(&i.name, 80));
        s.push('\n');
    }
    s
}

/// One idea as the page has it.
struct Row { number: i32, name: String, what: String }

/// The ideas of one walk, numbered as the page does it: a broken one keeps its number, so the others are not moved.
fn rows(ideas: &Value, first: i32) -> Vec<Row> {
    let more = items(ideas, "more").iter().flat_map(|m| items(m, "ideas"));
    items(ideas, "ideas").iter().chain(more).take(MOST_IN_ONE).enumerate().filter_map(|(at, row)| {
        let word = |n: usize, most: usize| one_line(ask::cut(row.get(n).and_then(Value::as_str).unwrap_or(""), most));
        let name = word(0, 80);
        (!name.is_empty()).then(|| Row { number: first + at as i32, name, what: word(1, 600) })
    }).collect()
}

/// A walk's title, its ideas and whether they are to be remembered; None while there are none.
fn walk_in(dir: &Path) -> Option<(String, Vec<Row>, bool)> {
    let page = some(&dir.join("index.html")).filter(|p| is_ours(p))?;
    let settings: Value = serde_json::from_str(inside(&page, SETTINGS)?).ok()?;
    let ideas = some(&dir.join("ideas.json")).or_else(|| inside(&page, IN_PAGE).filter(|i| !i.trim().is_empty()).map(String::from))?;
    let ideas: Value = serde_json::from_str(ideas.trim()).ok()?;
    let first = settings.get("first").and_then(Value::as_i64).filter(|n| (1..=1_000_001).contains(n)).unwrap_or(1) as i32;
    let title = one_line(ask::cut(str(&ideas, "title"), 80));
    Some((if title.is_empty() { "GalleryWalk".into() } else { title }, rows(&ideas, first), settings.get("keep").and_then(Value::as_bool).unwrap_or(true)))
}

/// The names of a walk's ideas, by number; empty while they can't be read.
pub fn names(folder: &str, id: &str) -> HashMap<i32, String> { folder_of(folder, id).and_then(|d| walk_in(&d)).map_or(HashMap::new(), |w| w.1.into_iter().map(|r| (r.number, r.name)).collect()) }

/// Adds the ideas of new walks to ideas.jsonl, the full list. Lines are only ever added to it. Gives how many.
pub fn collect(folder: &str) -> io::Result<usize> {
    let dir = dir_of(folder);
    if folder.is_empty() || !dir.is_dir() || is_link(&dir) { return Ok(0); }
    let list = dir.join(LIST);
    let was = fs::metadata(&list).and_then(|m| m.modified()).ok();
    let mut walks: Vec<(String, PathBuf)> = fs::read_dir(&dir)?.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).filter(|(id, path)| {
        // One that is no newer than the list was looked at before.
        let is_new = |name: &str| fs::metadata(path.join(name)).and_then(|m| m.modified()).is_ok_and(|t| was.is_none_or(|w| t + Duration::from_secs(2) >= w));
        is_id(id) && path.is_dir() && !is_link(path) && (is_new("ideas.json") || is_new("index.html"))
    }).collect();
    if walks.is_empty() { return Ok(0); }
    walks.sort();
    let known: HashSet<(String, i32)> = ask::past(folder).into_iter().filter(|i| !i.from.is_empty()).map(|i| (i.from, i.number)).collect();
    let (mut lines, mut n) = (String::new(), 0);
    for (id, path) in walks {
        let Some((title, rows, is_kept)) = walk_in(&path) else { continue };
        if !is_kept { continue; }
        for r in rows.iter().filter(|r| !known.contains(&(id.clone(), r.number))) {
            lines += &json!({ "walk": format!("{} {title}", &id[..10]), "n": r.number, "name": r.name, "what": r.what, "page": format!("{IDEAS}/{id}/index.html"), "from": id }).to_string();
            lines.push('\n');
            n += 1;
        }
    }
    if n == 0 { return Ok(0); }
    // The line before may lack its end.
    let is_cut = paths::read(&list).is_ok_and(|t| t.last().is_some_and(|b| *b != b'\n'));
    let mut f = fs::OpenOptions::new().append(true).create(true).open(&list)?;
    f.write_all(format!("{}{lines}", if is_cut { "\n" } else { "" }).as_bytes())?;
    Ok(n)
}

// ---- What the person thought of old ideas ----

fn key(number: i32, name: &str) -> String { format!("{number} {}", one_line(name).to_lowercase()) }
fn marks(folder: &str) -> HashMap<String, String> {
    let all: Value = some(&dir_of(folder).join(MARKS)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let Value::Object(all) = all else { return HashMap::new() };
    all.into_iter().filter_map(|(k, v)| v.as_str().filter(|v| [PICKED, BUILT, NO].contains(v)).map(|v| (k, v.to_string()))).collect()
}
/// Keeps a mark for each of these ideas; "" takes it away. One that is built stays so when it is picked again.
pub fn mark(folder: &str, ideas: &[(i32, String, &str)]) -> io::Result<()> {
    let dir = dir_of(folder);
    if ideas.is_empty() { return Ok(()); }
    if !dir.is_dir() || is_link(&dir) { return Err(ErrorKind::NotFound.into()); }
    let file = dir.join(MARKS);
    // One that is there but can't be read is not written over.
    let mut all: std::collections::BTreeMap<String, String> = if file.exists() {
        serde_json::from_str::<Value>(&read_text(&file)?).ok().filter(Value::is_object).ok_or(ErrorKind::InvalidData)?; marks(folder).into_iter().collect()
    } else { Default::default() };
    for (number, name, to) in ideas {
        let key = key(*number, name);
        if to.is_empty() { all.remove(&key); } else if !(*to == PICKED && all.get(&key).is_some_and(|m| m == BUILT)) { all.insert(key, (*to).into()); }
    }
    let next = dir.join("marks.json.new");
    fs::write(&next, serde_json::to_string(&all)?)?;
    fs::rename(next, file)
}

/// Adds to each old idea what the person thought of it, whether Claude says it is built, and the link of its gallery.
pub(crate) fn complete(folder: &str, past: &mut [Idea]) {
    let marks = marks(folder);
    let mut walks: HashMap<String, (Option<String>, HashSet<i32>)> = HashMap::new();
    for i in past {
        i.mark = marks.get(&key(i.number, &i.name)).cloned().unwrap_or_default();
        if !is_id(&i.from) { continue; }
        let (link, built) = walks.entry(i.from.clone()).or_insert_with(|| {
            let Some(dir) = folder_of(folder, &i.from) else { return Default::default() };
            let small = |name: &str| fs::metadata(dir.join(name)).ok().filter(|m| m.len() < 20_000).and_then(|_| read_text(&dir.join(name)).ok());
            let link = small("link.txt").and_then(|t| t.lines().map(str::trim).find(|l| matches!(menu::page(l, ""), Some(menu::Page::Web(_)))).map(String::from));
            let built = small("built.txt").map_or(HashSet::new(), |t| t.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect());
            (link, built)
        });
        if let Some(link) = link { i.page = link.clone(); }
        if built.contains(&i.number) && i.mark != NO { i.mark = BUILT.into(); }
    }
}

/// The words that start a walk with its page in place. The first line begins as the mod wants it.
pub fn walk(c: &Choices, ready: &Ready) -> String {
    let at = format!("{IDEAS}/{}", ready.id);
    let mut s = format!("GalleryWalk: brainstorm at least {} unique ideas for what we are working on in this chat. Make one private artifact of them and give me its link; only when artifacts are not available, give me an HTML file.\n\n", c.count);
    s += &ask::level(c);
    s += &ask::styles(c);
    s += &format!("- The page is ready-made: {at}/index.html in this chat's folder. Read it. The note at its top says how to write {at}/ideas.json, which is all you write. Don't change the page. It is tested and follows the rules for artifacts, so it needs no design guide and no look in a browser. Take as few steps as you can, as each one reads this chat again.\n");
    if !has_drawings(c) { s += "- Look: Minimal, without drawings.\n"; }
    s += &format!("- Publish the two as one artifact, ideas.json beside index.html, with the title of the ideas as its title. Then write only its link in {at}/link.txt. If only one file can be published, or none, do what the note says and publish or show me index.html alone. If the page does not work at all, make a simple one yourself.\n");
    s += &format!("- Name 2 to 6 topics as the groups. Rank all ideas, the best for me first. Each has a short name, what it does in a plain sentence or two, what to know first{}.\n", if has_drawings(c) { ", how big the job is, and its own small drawing" } else { " and how big the job is" });
    if c.is_short { s += &format!("- Short first: write only the name{}, and leave what to know first empty. The full story comes later, in \"details\", only for ideas I pick.\n", if has_drawings(c) { ", one short line and the drawing" } else { " and one short line" }); }
    if c.is_plain { s += "- No big words: write every card for someone who does not write code.\n"; }
    if c.has_colors { s += "- Project colors: look up the project's own main colors, and give "; s += if has_drawings(c) { "3 to 5 of them" } else { "the strongest one" }; s += " in \"colors\".\n"; }
    if c.is_remembering { s += &if ready.has_old { format!("- Remember ideas: first read {IDEAS}/{OLD}, and do as its first line says. Leave {LIST} alone, the overlay keeps it.\n") } else { format!("- Leave {IDEAS}/{LIST} alone, the overlay keeps it.\n") }; }
    if !c.walk_extra.trim().is_empty() { s += &format!("- Also: {}\n", c.walk_extra.trim()); }
    s + "\nThen give me the link and your five favorites. Do not build any of them until I have picked."
}

/// Where Claude gets the page when it can't read this PC, as in a project. The one of this very version: an older overlay may not know what a newer page sends.
/// A version that is only made to try is not on GitHub under its number: build it with OVERLAY_PAGE_AT set to a commit that is there.
pub fn address(look: &str, version: u32) -> String {
    let at = option_env!("OVERLAY_PAGE_AT").map_or_else(|| format!("v{version}"), String::from);
    format!("{}/{at}/files/gallery/{}.html", overlay_model::HOME.replace("https://github.com/", "https://raw.githubusercontent.com/"), look.to_lowercase())
}

/// What starts a walk in the main chat of a project. There is no way in but the chat box, so the person sees it: only what they chose, and where the
/// rest is told, which is the note at the top of the page.
pub fn line(c: &Choices, code: &str, version: u32) -> String {
    let mut s = format!("GalleryWalk, {} ideas", c.count);
    if !c.picked.is_empty() { s += &format!(": {}", c.picked.join(", ")); }
    s += ".";
    if c.level != "Normal" { s += &format!(" {}.", c.level); }
    let help = c.help();
    if help.count != "0" { s += &format!(" {} helpers{}.", help.count, if help.model == "Same" { String::new() } else { format!(" on {}", help.model) }); }
    for (is_on, words) in [(c.is_short, "Short first."), (c.is_plain, "No big words."), (c.has_colors, "Project colors."), (!c.is_remembering, "Repeats are fine.")] { if is_on { s += &format!(" {words}"); } }
    if !c.walk_extra.trim().is_empty() { s += &format!(" Also: {}", c.walk_extra.trim()); if !s.ends_with(['.', '!', '?']) { s += "."; } }
    one_line(&format!("{s} Follow the note at the top of {} (code {code})", address(look(c), version)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{choices::*, test_dir};
    fn c() -> Choices { Choices::new(Path::new("")) }
    fn made(name: &str) -> (PathBuf, String) { let d = test_dir(name); let p = d.to_str().unwrap().to_string(); (d, p) }
    fn put(d: &Path, id: &str, name: &str, text: &str) { fs::write(d.join(IDEAS).join(id).join(name), text).unwrap(); }

    #[test]
    fn a_walk_in_a_project() {
        let mut c = c();
        c.picked.clear();
        let page = "https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/v29/files/gallery/wall.html";
        assert!(is_id(&new_id()) && address("Wall", 29) == page);
        assert_eq!(line(&c, "SECRET", 29), format!("GalleryWalk, 50 ideas. Follow the note at the top of {page} (code SECRET)"));
        (c.look, c.picked, c.walk_extra) = ("Slide show".into(), vec!["Layout".into(), "Motion".into()], "in\n Dutch".into());
        (c.is_short, c.is_plain, c.has_colors, c.is_remembering, c.level) = (true, true, true, false, "Deep".into());
        *c.help_mut() = Help { count: "2".into(), model: "Haiku".into() };
        assert_eq!(line(&c, "SECRET", 29), format!("GalleryWalk, 50 ideas: Layout, Motion. Deep. 2 helpers on Haiku. Short first. No big words. Project colors. Repeats are fine. Also: in Dutch. Follow the note at the top of {} (code SECRET)", address("Slides", 29)));
        // Each of these words is told about in the note.
        let whole = super::page("Minimal", true);
        let note = whole.split("-->").next().unwrap();
        for w in ["In a Claude project", "Short first:", "No big words:", "Project colors:", "Repeats are fine:", "Quick:", "Deep:", "helpers", "Picks come as a line too"] { assert!(note.contains(w), "{w}"); }
    }

    #[test]
    fn a_page_is_put_in_place() {
        let (d, p) = made("page");
        let mut c = c(); c.look = "Slide show".into();
        let r = prepare(&p, &c, "SECRET").unwrap();
        assert!(is_id(&r.id) && !r.has_old, "{}", r.id);
        let page = fs::read_to_string(d.join(IDEAS).join(&r.id).join("index.html")).unwrap();
        let set: Value = serde_json::from_str(inside(&page, SETTINGS).unwrap()).unwrap();
        assert_eq!((str(&set, "code"), str(&set, "walk"), set["first"].as_i64(), set["keep"].as_bool()), ("SECRET", r.id.as_str(), Some(1), Some(true)));
        assert!(is_ours(&page) && page.len() < super::page("Slides", false).len() + 200 && inside(&page, IN_PAGE) == Some("") && page.contains("prev"));
        for bad in ["", "../x", "2026-12-25-A3f1", "2026-12-25-a3f", "2026-12-25-a3f1x"] { assert!(!is_id(bad), "{bad}"); }
        assert!(prepare(d.join("gone").to_str().unwrap(), &c, "x").is_err() && !d.join("gone").exists());
        assert!(prepare("", &c, "x").is_err());
    }

    #[test]
    fn each_look_is_its_own_page() {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../files/gallery");
        for (look, most) in [("Wall", 24_000), ("Minimal", 18_000), ("Slides", 25_000)] {
            let (page, there) = (super::page(look, false), super::page(look, true));
            assert!(page.len() < most, "Claude reads all of it each time: {look} {}", page.len());
            assert!(is_ours(&page) && page.matches(SETTINGS).count() == 1 && page.matches(IN_PAGE).count() == 1 && !page.contains(['⟦', '⟧']));
            assert!(!page.contains("In a Claude project") && there.contains("In a Claude project"), "{look}");
            for (what, is_in) in [("function shape", look != "Minimal"), ("drawing", look != "Minimal"), ("mixnote", look != "Minimal"), ("const slide", look == "Slides"), ("Minimal", false)] { assert_eq!(page.contains(what), is_in, "{look}: {what}"); }
            // A project gets these from GitHub. After a change to source.html: UPDATE_GALLERY=1 cargo test -p overlay-actions each_look
            let file = at.join(format!("{}.html", look.to_lowercase()));
            if std::env::var_os("UPDATE_GALLERY").is_some() { fs::write(&file, &there).unwrap(); }
            assert!(fs::read_to_string(&file).unwrap().replace('\r', "") == there.replace('\r', ""), "{look}.html is not made from this source.html");
        }
        assert_eq!(SOURCE.matches('⟦').count(), 2 * SOURCE.matches("⟦/⟧").count(), "each part ends, and none is in another");
    }

    #[test]
    fn walk_words() {
        let (_, p) = made("walk-words");
        let mut c = c();
        let r = prepare(&p, &c, "SECRET").unwrap();
        let w = walk(&c, &r);
        let first = w.lines().next().unwrap();
        assert!(first.starts_with("GalleryWalk: brainstorm at least 50 unique ideas") && first.contains("one private artifact") && first.contains("give me its link"), "{first}");
        assert!(!w.contains("SECRET") && w.contains(&r.id) && w.contains("- Visual: ") && !w.contains("one tab for each"));
        for new in ["Short first", "No big words", "Project colors", "old-ideas.txt", "helper agents"] { assert!(!w.contains(new), "{new} is off at first"); }
        assert!(w.contains("small drawing") && !w.contains("- Look: "));
        c.look = "Minimal".into(); c.is_short = true; c.has_colors = true;
        let light = walk(&c, &r);
        assert!(light.contains("- Look: Minimal, without drawings.") && light.matches("drawing").count() == 1 && light.contains("the strongest one in \"colors\"") && !ask::walk(&c).contains("own small drawing"), "{light}");
        c.look = "Wall".into(); c.is_short = false; c.has_colors = false;
        (c.is_short, c.is_plain, c.has_colors, c.level, c.count) = (true, true, true, "Deep".into(), "200".into());
        c.picked = STYLES.iter().map(|s| s.0.into()).collect(); c.walk_extra = "x".repeat(1500);
        let w = walk(&c, &Ready { has_old: true, ..r });
        for on in ["Short first", "No big words", "Project colors", "old-ideas.txt", "4 helper agents"] { assert!(w.contains(on), "{on}"); }
        assert!(w.encode_utf16().count() < crate::courier::MOST_PROMPT, "{}", w.len());
    }

    #[test]
    fn helpers_for_each_level() {
        let mut c = c();
        for (level, n) in [("Quick", "0"), ("Normal", "0"), ("Deep", "4")] { c.level = level.into(); assert_eq!((c.help().count.as_str(), c.help().model.as_str(), ask::level(&c).contains("helper agents")), (n, "Same", n != "0")); }
        c.help_mut().model = "Haiku".into();
        assert!(ask::level(&c).contains("on the smaller model Haiku"));
        c.help_mut().count = "0".into();
        assert!(!ask::level(&c).contains("Haiku") && !ask::level(&c).contains("helper agents"));
        c.level = "Quick".into(); c.help_mut().count = "2".into();
        assert!(ask::level(&c).contains("2 helper agents") && !ask::level(&c).contains("without helpers"));
    }

    #[test]
    fn ideas_are_collected() {
        let (d, p) = made("collect");
        fs::create_dir(d.join(IDEAS)).unwrap();
        let old = "{\"walk\":\"2026-12-01 First\",\"n\":7,\"name\":\"Old one\",\"what\":\"x\",\"page\":\"https://claude.ai/artifact/abc\"}"; // Without a line end.
        fs::write(d.join(IDEAS).join(LIST), old).unwrap();
        let r = prepare(&p, &c(), "x").unwrap();
        assert!(r.has_old && fs::read_to_string(d.join(IDEAS).join(OLD)).unwrap().ends_with("\nOld one\n"));
        assert_eq!(collect(&p).unwrap(), 0);
        put(&d, &r.id, "ideas.json", "{\"title\":\"Half");
        assert_eq!(collect(&p).unwrap(), 0, "still being written");
        put(&d, &r.id, "ideas.json", r#"{"title":"New \n looks","groups":["A"],"ideas":[["Dark mode","It is dark.","",0,1,1,"K"],{"no":1},["Bells"," Rings. "]]}"#);
        assert_eq!((collect(&p).unwrap(), collect(&p).unwrap()), (2, 0));
        let past = ask::past(&p);
        assert_eq!(past.iter().map(|i| format!("{} {}", i.number, i.name)).collect::<Vec<_>>(), ["7 Old one", "8 Dark mode", "10 Bells"], "numbers as in the page");
        assert!(past[1].walk == format!("{} New looks", &r.id[..10]) && past[2].what == "Rings." && past[1].page == format!("gallery-walk/{}/index.html", r.id));
        assert!(fs::read_to_string(d.join(IDEAS).join(LIST)).unwrap().starts_with(old), "the old lines stay");
        put(&d, &r.id, "ideas.json", r#"{"title":"New looks","ideas":[["Dark mode"],{"no":1},["Bells"]],"more":[{"like":8,"ideas":[["Dim mode","Less."]]}]}"#);
        assert_eq!((collect(&p).unwrap(), ask::past(&p)[3].number), (1, 11), "more ideas later");
        put(&d, &r.id, "link.txt", "https://claude.ai/artifact/N5J8\n");
        assert_eq!((ask::past(&p)[1].page.as_str(), ask::past(&p)[0].page.as_str()), ("https://claude.ai/artifact/N5J8", "https://claude.ai/artifact/abc"));
        put(&d, &r.id, "link.txt", "https://evil.example/x");
        assert!(ask::past(&p)[1].page.starts_with("gallery-walk/"));

        let mut quiet = c(); quiet.is_remembering = false;
        let q = prepare(&p, &quiet, "x").unwrap();
        assert!(!q.has_old);
        put(&d, &q.id, "ideas.json", r#"{"title":"Secret","ideas":[["Not kept"]]}"#);
        assert_eq!(collect(&p).unwrap(), 0, "Remember was off");

        let one = prepare(&p, &c(), "x").unwrap();
        let file = d.join(IDEAS).join(&one.id).join("index.html");
        fs::write(&file, fs::read_to_string(&file).unwrap().replace(&format!("{IN_PAGE}</script>"), &format!("{IN_PAGE}{{\"title\":\"In one\",\"ideas\":[[\"a \\u003c b\"]]}}</script>"))).unwrap();
        assert_eq!((collect(&p).unwrap(), ask::past(&p)[4].name.as_str()), (1, "a < b"), "in the page itself");
    }

    #[test]
    fn marks_are_kept() {
        let (d, p) = made("marks");
        assert!(mark(&p, &[(1, "a".into(), PICKED)]).is_err());
        fs::create_dir(d.join(IDEAS)).unwrap();
        let line = |n: i32, name: &str| json!({ "walk": "w", "n": n, "name": name }).to_string();
        fs::write(d.join(IDEAS).join(LIST), [line(1, "Dark  Mode"), line(2, "Bells"), line(3, "Tea"), line(4, "Plain")].join("\n")).unwrap();
        mark(&p, &[(1, "Dark Mode".into(), PICKED), (2, "bells".into(), NO), (3, "Tea".into(), BUILT)]).unwrap();
        mark(&p, &[(3, "Tea".into(), PICKED), (4, "Plain".into(), "")]).unwrap();
        assert_eq!(ask::past(&p).iter().map(|i| i.mark.clone()).collect::<Vec<_>>(), [PICKED, NO, BUILT, ""]);
        let r = prepare(&p, &c(), "x").unwrap();
        assert!(r.has_old && fs::read_to_string(d.join(IDEAS).join(OLD)).unwrap().ends_with("\n+ Dark Mode\n- Bells\n+ Tea\nPlain\n"));
        mark(&p, &[(2, "Bells".into(), "")]).unwrap();
        assert_eq!(ask::past(&p)[1].mark, "");
        fs::write(d.join(IDEAS).join(MARKS), "broken").unwrap();
        assert!(mark(&p, &[(1, "a".into(), NO)]).is_err() && fs::read_to_string(d.join(IDEAS).join(MARKS)).unwrap() == "broken", "one it can't read is left");
        assert_eq!(ask::past(&p).len(), 4);

        put(&d, &r.id, "ideas.json", r#"{"title":"T","ideas":[["One"],["Two"]]}"#);
        put(&d, &r.id, "built.txt", "6\nnot 99999999999999\n");
        collect(&p).unwrap();
        assert_eq!(ask::past(&p)[4..].iter().map(|i| (i.number, i.mark.clone())).collect::<Vec<_>>(), [(5, String::new()), (6, BUILT.into())]);
    }

    #[test]
    fn empty_pages_go() {
        let (d, p) = made("tidy");
        let ids: Vec<String> = (0..4).map(|_| prepare(&p, &c(), "x").unwrap().id).collect();
        put(&d, &ids[1], "ideas.json", "{}");
        put(&d, &ids[2], "mine.txt", "x");
        for id in &ids[..3] { fs::File::options().write(true).open(d.join(IDEAS).join(id).join("index.html")).unwrap().set_modified(std::time::SystemTime::now() - 2 * UNUSED).unwrap(); }
        prepare(&p, &c(), "x").unwrap();
        assert_eq!(ids.iter().map(|i| d.join(IDEAS).join(i).exists()).collect::<Vec<_>>(), [false, true, true, true]);
    }
}
