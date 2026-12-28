//! What a click in a menu does and what the menus say, without the drawing. See ACTIONS.md.
use crate::{ask::{self, Idea}, choices::*, failed, keys, paths::{self, full}, Trouble};
use overlay_model::{time::{self, Ms}, Chat, FileUse};
use std::{fs, path::{Path, PathBuf}};

/// The signs to choose from, in Segoe Fluent Icons or Segoe MDL2 Assets.
pub const GLYPHS: [&str; 10] = ["\u{E945}", "\u{E82F}", "\u{E8FB}", "\u{E943}", "\u{E90F}", "\u{E721}", "\u{E8A5}", "\u{E790}", "\u{E734}", "\u{E7FC}"];
pub const OPEN_A_CHAT: &str = "Open a Code chat first";

fn count(n: usize, what: &str) -> String { format!("{n} {what}{}", if n == 1 { "" } else { "s" }) }

// ---- Save points ----

/// What the button says after SavePoint::save, with how many files were left out.
pub fn saved(left_out: usize) -> String { if left_out == 0 { "Saved".into() } else { format!("Saved, {} left out", count(left_out, "file")) } }
/// And after SavePoint::restore.
pub fn put_back(failed: usize) -> String { if failed == 0 { "Put back".into() } else { format!("{} not put back", count(failed, "file")) } }

// ---- GalleryWalk ----

pub fn level_hint(level: &str) -> &'static str {
    match level { "Deep" => "4 helpers brainstorm. Uses the most of your limit.", "Quick" => "Short ideas, without looking around. Uses the least of your limit.", _ => "Looks at your project first." }
}
/// The tip of a style: its words, with a big letter first.
pub fn style_tip(style: &str) -> String {
    let words = STYLES.iter().find(|s| s.0 == style).map_or("", |s| s.1);
    words.chars().take(1).flat_map(char::to_uppercase).chain(words.chars().skip(1)).collect()
}
/// A click on a style turns it on or off.
pub fn pick_style(c: &mut Choices, style: &str) {
    let was = c.picked.len();
    c.picked.retain(|p| p != style);
    if c.picked.len() == was { c.picked.push(style.into()); }
    c.save();
}
/// The box for an own number of ideas changed. Gives what must be in the box now. Saved when the person leaves the box.
pub fn type_count(c: &mut Choices, text: &str) -> String {
    if text.is_empty() { if !COUNTS.contains(&c.count.as_str()) { c.count = "50".into(); } return String::new(); }
    if c.set_count(text) { text.into() } else { type_count(c, "") } // Pasted words, or a zero.
}
/// The walks with their ideas, the newest first.
pub fn walks(past: &[Idea]) -> Vec<(String, Vec<&Idea>)> {
    let mut all: Vec<(String, Vec<&Idea>)> = Vec::new();
    for i in past { match all.iter_mut().find(|w| w.0 == i.walk) { Some(w) => w.1.push(i), None => all.push((i.walk.clone(), vec![i])) } }
    all.reverse();
    all
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// Opened in the browser.
    Web(String),
    /// Shown in its folder, never opened: a file a chat made may be a program.
    Reveal(PathBuf),
}
/// Where a click on a walk's name goes. The list may come from someone else's project, so only these are followed.
pub fn page(page: &str, folder: &str) -> Option<Page> {
    if let Some(rest) = page.strip_prefix("https://claude.ai/") {
        return (!rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b))).then(|| Page::Web(page.into()));
    }
    let page = if cfg!(windows) { page.replace('/', "\\") } else { page.into() };
    // Two marks begin the name of another PC, which would be told who is asking.
    if page.is_empty() || page.contains("://") || page.contains(":\\\\") || page.contains('?') && cfg!(windows) || page.starts_with("\\\\") || page.starts_with("//") { return None; }
    full(&Path::new(folder).join(page).to_string_lossy()).filter(|p| p.exists()).map(Page::Reveal)
}

/// When the open chat can't take the walk's prompt: leaves it in the project's folder, beside its page if it has one (`id`). Gives the link that opens a new chat to do it.
pub fn walk_in_new(chat: Option<&Chat>, text: &str, id: Option<&str>) -> Result<String, Trouble> {
    let (chat, folder) = with_folder(chat)?;
    let dir = Path::new(folder).join(ask::IDEAS);
    if !Path::new(folder).is_dir() { return Err(failed(())); } // Not made again, empty.
    fs::create_dir_all(&dir).map_err(failed)?;
    let words = format!("\"This chat\" below means the project in this folder, last worked on in the chat \"{}\".\n\n{text}", ask::cut(&chat.title, 80));
    let at = id.map_or("next-walk.md".to_string(), |id| format!("{id}/{}", crate::gallery::WORDS));
    paths::write(&dir.join(&at), words.as_bytes()).map_err(failed)?;
    Ok(ask::new_chat(folder, &format!("Do the GalleryWalk described in {}/{at}", ask::IDEAS)))
}
fn with_folder(chat: Option<&Chat>) -> Result<(&Chat, &str), Trouble> {
    chat.and_then(|c| Some((c, c.folder.as_deref().filter(|f| !f.is_empty())?))).ok_or_else(|| Trouble::new(OPEN_A_CHAT))
}

// ---- Continue with New ----

pub fn detail_hint(size: &str) -> &'static str {
    match size { "Short" => "Your last 3 requests and the files", "Long" => "Your last 60 requests, and where to find the rest", _ => "Your last 10 requests, the answers and the files" }
}
pub fn agents_hint(size: &str) -> &'static str {
    match size { "Short" => "The basics and main folders. Best for your limit", "Long" => "Every folder and file that matters. Uses the most", _ => "Also what each main folder is for" }
}
/// In place of the sizes, when the project has an AGENTS.md; None when it has none.
pub fn agents_there(folder: &str) -> Option<&'static str> {
    if !ask::has(folder, "AGENTS.md") { return None; }
    Some(if ask::has(folder, "CLAUDE.md") || ask::has(folder, ".claude/CLAUDE.md") { "AGENTS.md is already there, and stays as it is" } else { "AGENTS.md is already there, and stays as it is. Adds CLAUDE.md" })
}
pub fn action_hint(action: &str) -> &'static str {
    match action { "Just catch up" => "Tells you where things are, then waits", "Keep going" => "Works through everything that is left", _ => "Does one step, then shows you" }
}
/// Writes HANDOFF.md about the chat. Gives the link that opens the new one. Slow for a long chat. `files` are all of the snapshot.
pub fn continue_with_new(chat: Option<&Chat>, c: &Choices, files: &[FileUse]) -> Result<String, Trouble> {
    let (chat, folder) = with_folder(chat)?;
    let saved = chat.saved_at.as_deref().ok_or_else(|| Trouble::new(OPEN_A_CHAT))?;
    let own: Vec<FileUse> = files.iter().filter(|f| f.chats.contains(&chat.id)).cloned().collect();
    let setup = ask::setup(folder, &c.agents);
    ask::save(folder, &ask::note(saved, &chat.title, c, &own, &setup).map_err(failed)?).map_err(failed)?;
    Ok(ask::new_chat(folder, &ask::go_on(&chat.title, !setup.is_empty(), c)))
}

// ---- Settings ----

/// A click on a row turns a part of the title bar on or off.
pub fn turn_part(c: &mut Choices, part: &str) {
    if c.shows(part) { c.hidden.push(part.into()); } else { c.hidden.retain(|h| h != part); }
    c.save();
}
pub fn show_all(c: &mut Choices) { c.hidden.clear(); c.save(); }

// ---- My overlay buttons ----

/// Offered while the person has none: name, sign, prompt.
pub const STARTERS: [(&str, &str, &str); 3] = [
    ("Explain", "\u{E82F}", "Explain what you just did in this chat in simple words, and what it means for me. Keep it short."),
    ("Test it", "\u{E8FB}", "Test what you just made for real, the way I would use it. Tell me what works and what doesn't, and don't fix anything yet."),
    ("Clean up", "\u{E790}", "Look for things in this project that are no longer used or are there twice. Show me the list and wait for my OK before you remove anything."),
];
pub fn add_starter(c: &mut Choices, n: usize) {
    if let Some((name, icon, text)) = STARTERS.get(n) { c.own.push(OwnButton { name: (*name).into(), icon: (*icon).into(), text: (*text).into() }); c.save(); }
}
pub fn move_up(c: &mut Choices, n: usize) { if n > 0 && n < c.own.len() { c.own.swap(n, n - 1); c.save(); } }
pub fn delete_own(c: &mut Choices, n: usize) { if n < c.own.len() { c.own.remove(n); c.save(); } }

/// A button being made or changed: which one, None for a new one, and how it looks so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft { pub of: Option<usize>, pub button: OwnButton }
impl Draft {
    pub fn new() -> Draft { Draft { of: None, button: OwnButton { icon: GLYPHS[0].into(), ..Default::default() } } }
    pub fn change(c: &Choices, n: usize) -> Option<Draft> { c.own.get(n).map(|b| Draft { of: Some(n), button: b.clone() }) }
    /// Something was typed that would be lost. The overlay does not start anew under the person's hands then.
    pub fn is_begun(&self, c: &Choices) -> bool {
        let was = self.of.and_then(|n| c.own.get(n)).cloned().unwrap_or_default();
        was.name != self.button.name || was.text != self.button.text
    }
    /// Err has the words to show in red.
    pub fn save(&self, c: &mut Choices) -> Result<(), &'static str> {
        let b = OwnButton { name: self.button.name.trim().into(), icon: self.button.icon.clone(), text: self.button.text.trim().into() };
        if b.name.is_empty() || b.text.is_empty() { return Err("Give it a name and a prompt first"); }
        match self.of.filter(|n| *n < c.own.len()) {
            Some(n) => c.own[n] = b,
            None if c.own.len() < OwnButton::MOST => c.own.push(b),
            None => return Err("There is no room for more buttons"),
        }
        c.save();
        Ok(())
    }
}
impl Default for Draft { fn default() -> Self { Draft::new() } }

// ---- Keys ----

/// The words before a key's box: an own button goes by its name.
pub fn key_name(c: &Choices, n: usize) -> &str {
    match keys::action(n) { Some(keys::Action::Own(i)) if i < c.own.len() => &c.own[i].name, _ => keys::ACTIONS.get(n).copied().unwrap_or("") }
}
/// Why a key doesn't work, in red below its name; "" when it does.
pub fn key_trouble(c: &Choices, n: usize) -> &'static str {
    if c.keys.typing.contains(&n) { "types a sign on your keyboard" } else if c.keys.taken.contains(&n) { "used by another app" } else { "" }
}
/// What was pressed in a key's box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed<'a> { Escape, /** Backspace or Delete. */ Off, /** Ctrl, Alt or Shift alone. */ Held, /** A to Z, D0 to D9, F1 to F12, or anything else. */ Key(&'a str) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyBox { /** Leave the box. */ Leave, Wait, /** Show these words in the box. */ Say(&'static str), /** Saved: leave the box and take the keys at once, so the list tells if another app has them. */ Done }
pub fn press_key(c: &mut Choices, n: usize, ctrl: bool, alt: bool, shift: bool, what: Pressed) -> KeyBox {
    let combo = match what {
        Pressed::Escape => return KeyBox::Leave,
        Pressed::Held => return KeyBox::Wait,
        Pressed::Off => String::new(),
        Pressed::Key(k) => match keys::name(ctrl, alt, shift, k) { Some(k) => k, None => return KeyBox::Say("use two + a key") },
    };
    c.keys.set(n, &combo);
    c.save();
    KeyBox::Done
}

// ---- Logistics ----

/// The files more than one chat made or changed.
pub fn shared(files: &[FileUse]) -> Vec<&FileUse> { files.iter().filter(|f| f.chats.len() > 1).collect() }
/// "changed 5m ago"
pub fn file_when(f: &FileUse, now: Ms) -> String { format!("{} {} ago", if f.is_made { "made" } else { "changed" }, time::span(now - f.at)) }
/// A file's name and the folder it is in. Its path can be from either system.
pub fn file_name(path: &str) -> (&str, &str) {
    let mut parts = path.rsplit(['/', '\\']);
    (parts.next().unwrap_or(""), parts.next().unwrap_or(""))
}
/// The line below a list that shows some rows first; None when all fit.
pub fn more(all: usize, shown: usize, first: usize) -> Option<String> {
    if all <= first { None } else if shown >= all { Some("Show less".into()) } else { Some(format!("Show more ({})", all - shown)) }
}
/// How many rows show after a click on that line.
pub fn grow(all: usize, shown: usize, first: usize, step: usize) -> usize { if shown >= all { first } else { (shown + step).min(all) } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    fn c() -> Choices { Choices::new(Path::new("")) }

    #[test]
    fn show_more() {
        let (mut n, mut steps) = (8, Vec::new());
        for _ in 0..4 { steps.push(format!("{n} {}", more(35, n, 8).unwrap())); n = grow(35, n, 8, 20); }
        assert_eq!(steps.join(", "), "8 Show more (27), 28 Show more (7), 35 Show less, 8 Show more (27)");
        assert_eq!(more(8, 8, 8), None);
        let f = |n: usize| FileUse { path: "C:\\Shop\\a.txt".into(), chats: vec!["x".into(); n], ..Default::default() };
        assert_eq!(shared(&[f(1), f(2)]).len(), 1);
        assert_eq!((file_name("C:\\Shop\\a.txt"), file_name("/b/c"), file_when(&f(1), 300_000)), (("a.txt", "Shop"), ("c", "b"), "changed 5m ago".into()));
    }

    #[test]
    fn small_words() {
        assert_eq!([saved(0), saved(1), saved(2), put_back(0), put_back(1), put_back(3)].join("|"), "Saved|Saved, 1 file left out|Saved, 2 files left out|Put back|1 file not put back|3 files not put back");
        assert_eq!(style_tip("Function"), "New things it can do");
        let mut c = c();
        pick_style(&mut c, "Visual"); pick_style(&mut c, "Motion"); assert_eq!(c.picked, ["Function", "Motion"]);
        assert_eq!((type_count(&mut c, "33"), c.count.clone(), type_count(&mut c, "ab"), c.count.clone()), ("33".into(), "33".into(), String::new(), "50".into()));
        turn_part(&mut c, "Usage"); assert!(!c.shows("Usage")); turn_part(&mut c, "Usage"); assert!(c.shows("Usage"));
        turn_part(&mut c, "Sync"); show_all(&mut c); assert!(c.hidden.is_empty());
    }

    #[test]
    fn own_buttons() {
        let mut c = c();
        add_starter(&mut c, 0); add_starter(&mut c, 1); move_up(&mut c, 1);
        assert_eq!((c.own[0].name.as_str(), c.own[1].name.as_str()), ("Test it", "Explain"));
        let mut d = Draft::new();
        assert!(!d.is_begun(&c) && d.save(&mut c).is_err());
        d.button.name = " New ".into(); assert!(d.is_begun(&c) && d.save(&mut c).is_err());
        d.button.text = "do it\n".into(); d.save(&mut c).unwrap();
        assert_eq!((c.own[2].name.as_str(), c.own[2].text.as_str(), c.own[2].icon.as_str()), ("New", "do it", GLYPHS[0]));
        let mut d = Draft::change(&c, 1).unwrap(); assert!(!d.is_begun(&c)); d.button.name = "Say".into(); d.save(&mut c).unwrap();
        assert_eq!((c.own[1].name.as_str(), c.own.len(), key_name(&c, 7), key_name(&c, 0)), ("Say", 3, "Say", "GalleryWalk"));
        delete_own(&mut c, 0); assert_eq!((c.own.len(), key_name(&c, 8)), (2, "My overlay button 3"));
        while c.own.len() < 12 { add_starter(&mut c, 0); }
        let mut d = Draft::new(); (d.button.name, d.button.text) = ("x".into(), "x".into()); assert!(d.save(&mut c).is_err());
    }

    #[test]
    fn pressing_keys() {
        let mut c = c();
        assert_eq!(press_key(&mut c, 0, true, false, false, Pressed::Held), KeyBox::Wait);
        assert_eq!(press_key(&mut c, 0, true, false, false, Pressed::Key("K")), KeyBox::Say("use two + a key"));
        assert_eq!((press_key(&mut c, 0, true, true, false, Pressed::Key("S")), c.keys.chosen(0), c.keys.chosen(2)), (KeyBox::Done, "Ctrl+Alt+S", ""));
        assert_eq!((press_key(&mut c, 0, false, false, false, Pressed::Off), c.keys.chosen(0)), (KeyBox::Done, ""));
        assert_eq!(press_key(&mut c, 0, false, false, false, Pressed::Escape), KeyBox::Leave);
        c.keys.taken.insert(3); assert_eq!((key_trouble(&c, 3), key_trouble(&c, 4)), ("used by another app", ""));
    }

    #[test]
    fn pages() {
        let dir = test_dir("pages"); let p = dir.to_str().unwrap();
        fs::create_dir(dir.join(ask::IDEAS)).unwrap(); fs::write(dir.join(ask::IDEAS).join("a.html"), "x").unwrap();
        assert_eq!(page("https://claude.ai/code/artifact/a-1_b", p), Some(Page::Web("https://claude.ai/code/artifact/a-1_b".into())));
        assert_eq!(page("gallery-walk/a.html", p), Some(Page::Reveal(dir.join(ask::IDEAS).join("a.html"))));
        for bad in ["", "https://claude.ai/", "https://claude.ai/a?b", "https://evil.com/x", "http://claude.ai/x", "file:///c:/x", "//pc/share/x", "\\\\pc\\share\\x", "/\\pc\\share\\x", "\\/pc/share/x", "/??/UNC/pc/share/x", "gone.html"] { assert_eq!(page(bad, p), None, "{bad}"); }
        let idea = |w: &str, n| Idea { walk: w.into(), number: n, ..Default::default() };
        let all = [idea("a", 1), idea("b", 2), idea("a", 3)];
        assert_eq!(walks(&all).iter().map(|w| format!("{}{}", w.0, w.1.len())).collect::<Vec<_>>(), ["b1", "a2"]);
    }

    #[test]
    fn into_a_new_chat() {
        let dir = test_dir("new-chat"); let folder = dir.join("proj"); let t = dir.join("t.jsonl");
        fs::write(&t, "{\"type\":\"user\",\"message\":{\"content\":\"build it\"}}\n").unwrap();
        let mut chat = Chat { id: "a".into(), title: "T".repeat(79) + "\u{1F600}x", folder: Some(folder.to_str().unwrap().into()), saved_at: Some(t), ..Default::default() };
        assert!(walk_in_new(Some(&chat), "x", None).is_err() && !folder.exists(), "a folder that is gone is not made");
        fs::create_dir(&folder).unwrap();
        assert!(walk_in_new(Some(&chat), "GalleryWalk: x", None).unwrap().starts_with("claude://code/new?q=Do%20the%20GalleryWalk%20described%20in%20gallery-walk%2Fnext-walk.md&folder="));
        assert_eq!(fs::read_to_string(folder.join("gallery-walk/next-walk.md")).unwrap(), format!("\"This chat\" below means the project in this folder, last worked on in the chat \"{}\".\n\nGalleryWalk: x", "T".repeat(79)));
        let files = [FileUse { path: "mine.txt".into(), chats: vec!["a".into()], ..Default::default() }, FileUse { path: "other.txt".into(), chats: vec!["b".into()], ..Default::default() }];
        assert!(continue_with_new(Some(&chat), &c(), &files).unwrap().contains("HANDOFF.md%20and%20set%20up"));
        let note = fs::read_to_string(folder.join(ask::HANDOFF)).unwrap();
        assert!(note.contains("build it") && note.contains("mine.txt") && !note.contains("other.txt") && note.contains("Do this first"));
        chat.saved_at = None;
        for none in [None, Some(&chat), Some(&Chat::default())] { assert_eq!(continue_with_new(none, &c(), &[]).unwrap_err().0, OPEN_A_CHAT); }
        assert_eq!(agents_there(folder.to_str().unwrap()), None);
        fs::write(folder.join("AGENTS.md"), "").unwrap(); assert!(agents_there(folder.to_str().unwrap()).unwrap().ends_with("Adds CLAUDE.md"));
    }
}
