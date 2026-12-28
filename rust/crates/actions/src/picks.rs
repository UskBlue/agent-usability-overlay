//! "Send my picks" in a gallery. The page can only put text on the clipboard, so that text is the way in, and it is not trusted: it has to carry the
//! code that the overlay made for that one walk, within its time, in a strict form and only once. The words for the chat are made anew from what was read.
use crate::{gallery::{self, NO, PICKED}, settings};
use overlay_model::{json::{items, str}, one_line, time::{Ms, DAY}};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

/// What such a text begins with. Nothing else on the clipboard is read further than this.
pub const START: &str = "GalleryWalk picks ";
/// In letters. A walk of 200 ideas with a note on each stays below it.
pub const MOST: usize = 200_000;
/// A walk takes picks for this long, and this many times.
const OPEN_FOR: Ms = 7 * DAY;
const MOST_SENDS: usize = 30;
const MOST_WALKS: usize = 20;
/// Where the last picks of a walk are kept to read, in its folder.
pub const KEPT: &str = "picks.md";

/// A walk that still takes picks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walk {
    pub code: String,
    /// Its folder in the project's gallery-walk.
    pub id: String,
    pub folder: String,
    /// The chat it was sent to; "" while it began in a new chat that is not known yet.
    pub chat: String,
    /// The Claude project whose main chat it was sent to; "" for a walk in a chat. Such a walk has no folder on this PC.
    pub project: String,
    pub at: Ms,
    /// The sends that came in already.
    seen: Vec<String>,
}

#[derive(Debug)]
pub struct Walks { file: PathBuf, all: Vec<Walk> }

/// What a text turned out to be.
#[derive(Debug, PartialEq)]
pub enum Got {
    /// Not from a walk that is open: leave it alone.
    Nothing,
    /// The same press again.
    Again,
    /// From a walk, but not in good form.
    Broken,
    Picks(Walk, Box<Picks>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pick { pub number: i32, pub name: String, pub note: String, pub go: i32, /** Its place among all that is to be done, from 1; 0 when it has none. */ pub at: i32 }
/// Two ideas to make one of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mix { pub a: Pick, pub b: Pick, pub note: String, pub go: i32, pub at: i32 }
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picks {
    title: String,
    /// Ten more like this one. The rest only tells the taste then.
    pub more: Option<Pick>,
    pub build: Vec<Pick>, pub explain: Vec<Pick>, pub no: Vec<Pick>, pub notes: Vec<Pick>,
    pub mix: Vec<Mix>,
    /// The person's own order, from comparing two at a time.
    pub top: Vec<Pick>,
}

fn is_code(s: &str) -> bool { (16..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) }

impl Walks {
    pub fn new(file: &Path) -> Walks {
        let map = Value::Object(settings::read(file).unwrap_or_default());
        let all = items(&map, "walks").iter().map(|w| Walk {
            code: str(w, "code").into(), id: str(w, "id").into(), folder: str(w, "folder").into(), chat: str(w, "chat").into(), project: str(w, "project").into(), at: w.get("at").and_then(Value::as_i64).unwrap_or(0),
            seen: items(w, "seen").iter().filter_map(Value::as_str).map(String::from).collect(),
        }).filter(|w| is_code(&w.code) && gallery::is_id(&w.id) && w.folder.is_empty() != w.project.is_empty()).collect();
        Walks { file: file.into(), all }
    }
    fn save(&self) {
        let all: Vec<Value> = self.all.iter().map(|w| json!({ "code": w.code, "id": w.id, "folder": w.folder, "chat": w.chat, "project": w.project, "at": w.at, "seen": w.seen })).collect();
        settings::write(&self.file, &json!({ "walks": all }));
    }
    /// Forgets those whose time is over.
    fn clean(&mut self, now: Ms) { self.all.retain(|w| w.at <= now + DAY && now - w.at < OPEN_FOR && w.seen.len() < MOST_SENDS); }
    /// Whether to look at what is copied at all.
    pub fn is_open(&mut self, now: Ms) -> bool { self.clean(now); !self.all.is_empty() }
    pub fn add(&mut self, code: &str, id: &str, folder: &str, chat: &str, now: Ms) { self.push(Walk { code: code.into(), id: id.into(), folder: folder.into(), chat: chat.into(), project: String::new(), at: now, seen: vec![] }); }
    /// One in the main chat of a Claude project.
    pub fn add_project(&mut self, code: &str, id: &str, project: &str, now: Ms) { self.push(Walk { code: code.into(), id: id.into(), folder: String::new(), chat: String::new(), project: project.into(), at: now, seen: vec![] }); }
    fn push(&mut self, walk: Walk) {
        if !is_code(&walk.code) { return; }
        self.clean(walk.at);
        self.all.push(walk);
        let n = self.all.len();
        self.all.drain(..n.saturating_sub(MOST_WALKS));
        self.save();
    }
    /// The chat a walk went on in, once that is known.
    pub fn found(&mut self, id: &str, chat: &str) { for w in &mut self.all { if w.id == id { w.chat = chat.into(); } } self.save(); }

    /// Reads a text that was copied. Each press counts once.
    pub fn take(&mut self, text: &str, now: Ms) -> Got {
        self.clean(now);
        if text.len() > MOST * 4 || text.encode_utf16().count() > MOST { return Got::Nothing; }
        let Some((code, rest)) = text.strip_prefix(START).and_then(|t| t.split_once('\n')) else { return Got::Nothing };
        let Some(walk) = self.all.iter_mut().find(|w| w.code == code.trim_end_matches('\r')) else { return Got::Nothing };
        let names = if walk.folder.is_empty() { HashMap::new() } else { gallery::names(&walk.folder, &walk.id) };
        let Some((id, picks)) = parse(rest, &names) else { return Got::Broken };
        if walk.seen.contains(&id) { return Got::Again; }
        walk.seen.push(id);
        let walk = walk.clone();
        self.save();
        Got::Picks(walk, Box::new(picks))
    }
}

/// Only an object with exactly these parts. The names are those of the walk's own ideas, where they can be read.
fn parse(text: &str, names: &HashMap<i32, String>) -> Option<(String, Picks)> {
    let Value::Object(all) = serde_json::from_str(text.trim()).ok()? else { return None };
    fn only(map: &Map<String, Value>, keys: &[&str]) -> bool { map.keys().all(|k| keys.contains(&k.as_str())) }
    fn words(v: Option<&Value>, most: usize) -> Option<String> { match v { None => Some(String::new()), Some(Value::String(s)) if s.encode_utf16().count() <= most => Some(one_line(s)), _ => None } }
    fn place(map: &Map<String, Value>, key: &str) -> Option<i32> { map.get(key).map_or(Some(0), |g| g.as_i64().filter(|g| (1..=1000).contains(g)).map(|g| g as i32)) }
    let one = |v: &Value| -> Option<Pick> {
        let map = v.as_object().filter(|m| only(m, &["n", "name", "note", "go", "at"]))?;
        let number = map.get("n")?.as_i64().filter(|n| (1..=2_000_000).contains(n))? as i32;
        let name = words(map.get("name"), 200)?;
        let name = if names.is_empty() { name } else { names.get(&number)?.clone() };
        (!name.is_empty()).then_some(Pick { number, name, note: words(map.get("note"), 2000)?, go: place(map, "go")?, at: place(map, "at")? })
    };
    let rows = |key: &str| -> Option<Vec<Pick>> {
        match all.get(key) { None => Some(vec![]), Some(Value::Array(a)) if a.len() <= 500 => a.iter().map(one).collect(), _ => None }
    };
    if !only(&all, &["id", "title", "more", "build", "explain", "no", "notes", "mix", "top"]) { return None; }
    let id = all.get("id")?.as_str().filter(|s| (8..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))?.to_string();
    let mix = match all.get("mix") {
        None => vec![],
        Some(Value::Array(a)) if a.len() <= 100 => a.iter().map(|m| {
            let map = m.as_object().filter(|m| only(m, &["a", "b", "note", "go", "at"]))?;
            Some(Mix { a: one(map.get("a")?)?, b: one(map.get("b")?)?, note: words(map.get("note"), 2000)?, go: place(map, "go")?, at: place(map, "at")? })
        }).collect::<Option<_>>()?,
        _ => return None,
    };
    let mut more = rows("more")?;
    if more.len() > 1 { return None; }
    let (build, explain, no, notes) = (rows("build")?, rows("explain")?, rows("no")?, rows("notes")?);
    // Only numbers: the names are known from the walk, or from the picks themselves.
    let mut top = vec![];
    for n in match all.get("top") { None => &[][..], Some(Value::Array(a)) if a.len() <= 10 => a, _ => return None } {
        let n = n.as_i64()? as i32;
        let known = [&build, &explain, &no, &notes].into_iter().flatten().find(|p| p.number == n).map(|p| p.name.clone());
        if let Some(name) = names.get(&n).cloned().or(known) { top.push(Pick { number: n, name, ..Default::default() }); }
    }
    let p = Picks { title: words(all.get("title"), 300)?, more: more.pop(), build, explain, no, notes, mix, top };
    (p.more.is_some() || !(p.build.is_empty() && p.explain.is_empty() && p.no.is_empty() && p.notes.is_empty() && p.mix.is_empty())).then_some((id, p))
}

impl Pick {
    fn plain(&self) -> String { format!("{}, \"{}\"", self.number, self.name.replace('"', "'")) }
    fn noted(&self) -> String { format!("{}{}", self.plain(), comment(&self.note)) }
}
fn comment(note: &str) -> String { if note.is_empty() { String::new() } else { format!(". My comment: {note}") } }
fn list(of: &[Pick]) -> String { of.iter().map(Pick::plain).collect::<Vec<_>>().join("; ") }

impl Picks {
    /// All that is to be done, in the person's order, each with its part. A page of an older version gives no places: then picks, mixes and what to explain.
    fn steps(&self) -> Vec<(i32, String)> {
        let mut all: Vec<(i32, i32, String)> = self.build.iter().map(|p| (p.at, p.go, format!("Build {}", p.noted())))
            .chain(self.mix.iter().map(|m| (m.at, m.go, format!("Mix {} with {} into one, and build that{}", m.a.plain(), m.b.plain(), comment(&m.note)))))
            .chain(self.explain.iter().map(|p| (p.at, p.go, format!("Explain {} more, and don't build it yet{}", p.plain(), comment(&p.note))))).collect();
        all.sort_by_key(|s| s.0);
        all.into_iter().map(|s| (s.1, s.2)).collect()
    }

    /// The person has set no order, so Claude chooses it. A page of version 28 always gives the parts.
    fn is_free(&self) -> bool {
        let places = || self.build.iter().chain(&self.explain).map(|p| (p.at, p.go)).chain(self.mix.iter().map(|m| (m.at, m.go)));
        places().count() > 1 && places().all(|p| p == (0, 0))
    }
    fn listed(&self) -> String {
        let (steps, is_free) = (self.steps(), self.is_free());
        let goes = steps.iter().any(|p| p.0 > 1);
        let (mut s, mut last) = (String::new(), 0);
        for (i, (go, words)) in steps.iter().enumerate() {
            if goes && *go != last { s += &format!("Part {go}:\n"); last = *go; }
            s += &if is_free { format!("- {words}\n") } else { format!("{}. {words}\n", i + 1) };
        }
        s
    }

    /// The words for the main chat of a project, where the person sees them being typed: only what they chose. What to do with it is told in the page's note.
    fn short(&self) -> String {
        let of = if self.title.is_empty() { String::new() } else { format!(" from \"{}\"", self.title.replace('"', "'")) };
        let mut s = match &self.more { Some(like) => format!("GalleryWalk: ten more ideas like {}{of}.\n", like.noted()), None => format!("GalleryWalk: my picks{of}.\n") };
        if self.more.is_some() { if !self.build.is_empty() { s += &format!("I picked: {}\n", list(&self.build)); } }
        else {
            if self.is_free() { s += "Choose the best order yourself:\n"; }
            s += &self.listed();
            if !self.notes.is_empty() { s += &format!("Comments: {}\n", self.notes.iter().map(Pick::noted).collect::<Vec<_>>().join("; ")); }
        }
        if !self.no.is_empty() { s += &format!("Not for me: {}\n", self.no.iter().map(Pick::noted).collect::<Vec<_>>().join("; ")); }
        if !self.top.is_empty() && self.more.is_none() { s += &format!("My own order, best first: {}\n", list(&self.top)); }
        s
    }

    /// The words for the chat. The first line begins as the mod wants it.
    pub fn words(&self, walk: &Walk) -> String {
        if !walk.project.is_empty() { return self.short(); }
        let at = format!("{}/{}", crate::ask::IDEAS, walk.id);
        let ideas = format!("{at}/ideas.json");
        let again = format!("Then publish it again to the same artifact, whose link is in {at}/link.txt, and give me the link.");
        if let Some(like) = &self.more {
            let mut s = format!("GalleryWalk: brainstorm ten more ideas in the direction of idea {}.\n\n", like.noted());
            s += &format!("- Read {ideas}, and don't repeat what is in it. Add the ten at the end of \"more\" as {{\"like\":{},\"ideas\":[...]}}, best first, in the same form. Leave all else in it as it is.\n", like.number);
            if !self.build.is_empty() { s += &format!("- What I picked so far, so lean toward it: {}\n", list(&self.build)); }
            if !self.no.is_empty() { s += &format!("- Not for me, so stay away from what is like it: {}\n", list(&self.no)); }
            return s + &format!("- {again} Do not build any of them until I have picked.\n");
        }
        let mut s = format!("GalleryWalk: my picks. More on each idea is in {ideas}.\n");
        let steps = self.steps();
        if !steps.is_empty() {
            s += if self.is_free() { "\nDo these, in the order you find best:\n" } else if steps.len() > 1 { "\nDo these, in this order:\n" } else { "\n" };
            s += &self.listed();
            if self.is_free() { s += "Finish and test each before the next.\n"; }
            else if steps.iter().any(|p| p.0 > 1) { s += "Do one part at a time: finish and test it, tell me in short, then go on with the next.\n"; }
        }
        if !self.explain.is_empty() { s += &format!("\nTo explain one, put its longer story in \"details\" in {ideas}, by its number. {again}\n"); }
        if !self.notes.is_empty() { s += "\nComments on ideas I did not pick:\n"; for p in &self.notes { s += &format!("- {}\n", p.noted()); } }
        if !self.no.is_empty() {
            s += &format!("\nNot for me: {}\n", list(&self.no));
            for p in self.no.iter().filter(|p| !p.note.is_empty()) { s += &format!("- {}\n", p.noted()); }
        }
        if !self.top.is_empty() { s += &format!("\nMy own order, best first: {}\n", list(&self.top)); }
        if !self.build.is_empty() { s += &format!("\nEach time one is built and works, add its number to {at}/built.txt.\n"); }
        s
    }

    /// Keeps them to read in the walk's folder, and what they say about the ideas. Gives the words to send: a long text stays in the file.
    pub fn keep(&self, walk: &Walk) -> String {
        let all = self.words(walk);
        if !walk.project.is_empty() { return all; }
        let is_kept = gallery::folder_of(&walk.folder, &walk.id).is_some_and(|d| crate::paths::write(&d.join(KEPT), all.as_bytes()).is_ok());
        let marks: Vec<(i32, String, &str)> = self.build.iter().chain(self.mix.iter().flat_map(|m| [&m.a, &m.b])).map(|p| (p.number, p.name.clone(), PICKED)).chain(self.no.iter().map(|p| (p.number, p.name.clone(), NO))).collect();
        let _ = gallery::mark(&walk.folder, &marks);
        if is_kept && all.encode_utf16().count() > crate::courier::MOST_PROMPT { format!("GalleryWalk: my picks are in {}/{}/{KEPT}. Read that file and do what it says.", crate::ask::IDEAS, walk.id) } else { all }
    }
}

/// Whether a chat began with this walk: its first words name the walk's folder.
pub fn began(saved: &Path, id: &str) -> bool {
    use std::io::Read;
    let mut start = vec![];
    fs::File::open(saved).is_ok_and(|f| f.take(400_000).read_to_end(&mut start).is_ok()) && gallery::is_id(id) && String::from_utf8_lossy(&start).lines().take(60).any(|l| l.contains("\"user\"") && l.contains(&format!("{}/{id}/{}", crate::ask::IDEAS, gallery::WORDS)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ask, choices::Choices, courier::MOST_PROMPT, test_dir};
    const CODE: &str = "ABCDEFGHJKMNPQRSTUVW";

    fn walk(name: &str) -> (PathBuf, String, Walks, String) {
        let d = test_dir(name);
        let p = d.to_str().unwrap().to_string();
        let r = gallery::prepare(&p, &Choices::new(Path::new("")), CODE).unwrap();
        fs::write(d.join(ask::IDEAS).join(&r.id).join("ideas.json"), r#"{"title":"T","ideas":[["One"],["Two"],["Three"],["Four"]]}"#).unwrap();
        let mut w = Walks::new(&d.join("walks.json"));
        w.add(CODE, &r.id, &p, "chat-1", 1000);
        (d, r.id, w, p)
    }
    fn text(json: &str) -> String { format!("{START}{CODE}\n{json}") }

    #[test]
    fn without_an_own_order_claude_chooses() {
        let (d, id, mut w, _) = walk("free");
        let build = r#""title":"T","build":[{"n":1,"name":"One"},{"n":2,"name":"Two","note":"blue"}]"#;
        let Got::Picks(k, p) = w.take(&text(&format!(r#"{{"id":"abcdefgh1",{build},"explain":[{{"n":3,"name":"Three"}}]}}"#)), 2000) else { panic!() };
        let s = p.words(&k);
        assert!(s.contains("\nDo these, in the order you find best:\n- Build 1, \"One\"\n- Build 2, \"Two\". My comment: blue\n- Explain 3, \"Three\" more, and don't build it yet\nFinish and test each before the next.\n") && !s.contains("this order"), "{s}");
        w.add_project("PRJCTABCDEFGHJKMNPQR", &id, "p1", 2000);
        let Got::Picks(k, p) = w.take(&format!("GalleryWalk picks PRJCTABCDEFGHJKMNPQR\n{{\"id\":\"abcdefgh2\",{build}}}"), 2000) else { panic!() };
        assert_eq!(p.words(&k), "GalleryWalk: my picks from \"T\".\nChoose the best order yourself:\n- Build 1, \"One\"\n- Build 2, \"Two\". My comment: blue\n");
        // With one thing to do there is no order.
        let Got::Picks(k, p) = w.take(&text(r#"{"id":"abcdefgh3","title":"T","build":[{"n":1,"name":"One"}]}"#), 2000) else { panic!() };
        assert!(p.words(&k).contains("\n1. Build 1, \"One\"\n") && !p.words(&k).contains("order"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn good_picks() {
        let (d, id, mut w, p) = walk("picks");
        assert!(w.is_open(2000));
        let t = text(r#"{"id":"abcdefgh1","title":"T","more":[],"build":[{"n":2,"name":"Lies","note":"make it\nblue","go":1,"at":2},{"n":1,"name":"One","go":2,"at":4}],"explain":[{"n":3,"name":"Three","go":2,"at":3}],"no":[{"n":4,"name":"Four"}],"notes":[],"mix":[{"a":{"n":1,"name":"One"},"b":{"n":3,"name":"Three"},"note":"both","go":1,"at":1}],"top":[2,1]}"#);
        let Got::Picks(walk, picks) = w.take(&t, 2000) else { panic!() };
        assert_eq!((walk.chat.as_str(), walk.id.as_str()), ("chat-1", id.as_str()));
        let s = picks.keep(&walk);
        assert_eq!(s, format!("GalleryWalk: my picks. More on each idea is in gallery-walk/{id}/ideas.json.\n\nDo these, in this order:\nPart 1:\n1. Mix 1, \"One\" with 3, \"Three\" into one, and build that. My comment: both\n2. Build 2, \"Two\". My comment: make it blue\nPart 2:\n3. Explain 3, \"Three\" more, and don't build it yet\n4. Build 1, \"One\"\nDo one part at a time: finish and test it, tell me in short, then go on with the next.\n\nTo explain one, put its longer story in \"details\" in gallery-walk/{id}/ideas.json, by its number. Then publish it again to the same artifact, whose link is in gallery-walk/{id}/link.txt, and give me the link.\n\nNot for me: 4, \"Four\"\n\nMy own order, best first: 2, \"Two\"; 1, \"One\"\n\nEach time one is built and works, add its number to gallery-walk/{id}/built.txt.\n"));
        assert!(!s.contains(CODE) && fs::read_to_string(d.join(ask::IDEAS).join(&id).join(KEPT)).unwrap() == s);
        gallery::collect(&p).unwrap();
        assert_eq!(ask::past(&p).iter().map(|i| i.mark.clone()).collect::<Vec<_>>(), [PICKED, PICKED, PICKED, NO]);
        assert_eq!(w.take(&t, 2000), Got::Again);
        assert_eq!(Walks::new(&d.join("walks.json")).take(&t, 2000), Got::Again, "also after a restart");
    }

    /// The main chat of a project has no folder here: nothing is written, and nothing on this PC is pointed at.
    #[test]
    fn picks_in_a_project() {
        let d = test_dir("project-picks");
        let mut w = Walks::new(&d.join("walks.json"));
        w.add_project(CODE, "2026-12-25-a3f1", "chan_1", 1000);
        let mut w = Walks::new(&d.join("walks.json"));
        let Got::Picks(walk, p) = w.take(&text(r#"{"id":"abcdefgh1","title":"T","build":[{"n":1,"name":"One","go":1,"at":2}],"explain":[{"n":2,"name":"Two","note":"why?","go":1,"at":1}]}"#), 2000) else { panic!() };
        assert_eq!((walk.project.as_str(), walk.folder.as_str()), ("chan_1", ""));
        assert_eq!(p.keep(&walk), "GalleryWalk: my picks from \"T\".\n1. Explain 2, \"Two\" more, and don't build it yet. My comment: why?\n2. Build 1, \"One\"\n");
        let Got::Picks(walk, p) = w.take(&text(r#"{"id":"abcdefgh2","title":"T","more":[{"n":2,"name":"Two"}],"build":[{"n":1,"name":"One","go":1,"at":1}],"no":[{"n":3,"name":"Three","note":"too big"}]}"#), 2000) else { panic!() };
        assert_eq!(p.keep(&walk), "GalleryWalk: ten more ideas like 2, \"Two\" from \"T\".\nI picked: 1, \"One\"\nNot for me: 3, \"Three\". My comment: too big\n");
        assert!(!d.join(ask::IDEAS).exists());
    }

    /// As the page of version 28 wrote it, in a browser. Such pages still send their picks.
    #[test]
    fn from_the_page() {
        let d = test_dir("from-the-page");
        let mut w = Walks::new(&d.join("walks.json"));
        w.add(CODE, "2026-12-25-a3f1", d.to_str().unwrap(), "c", 1000);
        for (id, more) in [("my2arezvksvpe4xl", ""), ("my2arf5yguzu10rc", r#"{"n":115,"name":"First one"}"#)] {
            let t = text(&(format!("{{\"id\":\"{id}\",\"title\":\"A walk\",\"more\":[{more}],") + r#""build":[{"n":118,"name":"Ready page","go":1},{"n":119,"name":"Send","note":"yes, <b>\"but\"</b> blue é","go":2}],"explain":[{"n":116,"name":"Ranking"}],"no":[{"n":117,"name":"Tabs"}],"notes":[],"mix":[{"a":{"n":120,"name":"Memory"},"b":{"n":121,"name":"Pick"},"note":"both please"}],"top":[115,118,120]}"#));
            let Got::Picks(_, p) = w.take(&t, 2000) else { panic!("{t}") };
            assert_eq!((p.build.len(), p.mix.len(), p.more.is_some(), p.build[1].note.as_str()), (2, 1, !more.is_empty(), "yes, <b>\"but\"</b> blue é"));
        }
    }

    #[test]
    fn more_like_this() {
        let (_, _, mut w, _) = walk("more");
        let Got::Picks(walk, p) = w.take(&text(r#"{"id":"abcdefgh2","title":"","more":[{"n":2,"name":"Two","note":"wilder"}],"build":[{"n":1,"name":"One"}],"no":[{"n":4,"name":"Four"}]}"#), 2000) else { panic!() };
        let s = p.words(&walk);
        assert!(s.starts_with("GalleryWalk: brainstorm ten more ideas in the direction of idea 2, \"Two\". My comment: wilder.\n"), "{s}");
        assert!(s.contains("{\"like\":2,\"ideas\":[...]}") && s.contains("lean toward it: 1, \"One\"") && s.contains("stay away from what is like it: 4, \"Four\"") && !s.contains("Do these"));
    }

    #[test]
    fn bad_texts() {
        let (_, _, mut w, _) = walk("bad-picks");
        for t in ["", "hello", START, "GalleryWalk picks \n{}", &format!("{START}WRONGWRONGWRONGWRONG\n{{}}"), &format!(" {}", text("{}")), &format!("{START}{CODE}")] { assert_eq!(w.take(t, 2000), Got::Nothing, "{t}"); }
        assert_eq!(w.take(&text(&" ".repeat(MOST)), 2000), Got::Nothing);
        let long = format!(r#"{{"id":"abcdefgh","build":[{{"n":1,"name":"One","note":"{}"}}]}}"#, "x".repeat(2001));
        for j in ["", "[]", "{}", r#"{"id":"abcdefgh"}"#, r#"{"id":"x","build":[{"n":1,"name":"One"}]}"#, r#"{"id":"abcd efgh","build":[{"n":1,"name":"One"}]}"#, r#"{"id":"abcdefgh","build":[{"n":9,"name":"Not there"}]}"#,
            r#"{"id":"abcdefgh","build":[{"n":-1,"name":"One"}]}"#, r#"{"id":"abcdefgh","build":[{"n":1,"name":5}]}"#, r#"{"id":"abcdefgh","build":[{"n":1,"name":"One","run":"x"}]}"#, r#"{"id":"abcdefgh","build":[{"n":1,"name":"One"}],"also":"do this"}"#,
            r#"{"id":"abcdefgh","build":"One"}"#, r#"{"id":"abcdefgh","more":[{"n":1,"name":"One"},{"n":2,"name":"Two"}]}"#, r#"{"id":"abcdefgh","mix":[{"a":{"n":1,"name":"One"}}]}"#, r#"{"id":"abcdefgh","build":[{"n":1,"name":"One","go":0}]}"#, &long] { assert_eq!(w.take(&text(j), 2000), Got::Broken, "{j}"); }
        assert!(matches!(w.take(&text(r#"{"id":"abcdefgh","build":[{"n":1,"name":"One"}]}"#), 2000), Got::Picks(..)), "none of those used it up");
    }

    #[test]
    fn walks_end() {
        let (d, id, mut w, p) = walk("ends");
        let t = text(r#"{"id":"abcdefgh","build":[{"n":1,"name":"One"}]}"#);
        assert_eq!(w.take(&t, 1000 + OPEN_FOR), Got::Nothing, "a week later");
        assert!(!w.is_open(1000 + OPEN_FOR));
        for i in 0..30 { w.add(&format!("{CODE}{i}"), &id, &p, "", 5000); }
        assert_eq!(Walks::new(&d.join("walks.json")).all.len(), MOST_WALKS);
        w.add("short", &id, &p, "", 5000);
        assert!(w.all.iter().all(|w| w.code != "short"));
        for n in 0..MOST_SENDS { assert!(matches!(w.take(&format!("{START}{CODE}29\n{{\"id\":\"abcdefgh{n}\",\"no\":[{{\"n\":1,\"name\":\"One\"}}]}}"), 6000), Got::Picks(..)), "{n}"); }
        assert_eq!(w.take(&format!("{START}{CODE}29\n{{\"id\":\"abcdefghx\",\"no\":[{{\"n\":1,\"name\":\"One\"}}]}}"), 6000), Got::Nothing, "enough is enough");
        fs::write(d.join("walks.json"), r#"{"walks":[{"code":"x"},5,{"code":"ABCDEFGHJKMNPQRSTUVW","id":"../..","folder":"C:/"}]}"#).unwrap();
        assert!(Walks::new(&d.join("walks.json")).all.is_empty());
    }

    #[test]
    fn long_ones_stay_in_the_file() {
        let (_, id, mut w, _) = walk("long-picks");
        let note = "y".repeat(1900);
        let Got::Picks(walk, p) = w.take(&text(&format!(r#"{{"id":"abcdefgh","build":[{}]}}"#, (1..=4).map(|n| format!(r#"{{"n":{n},"name":"x","note":"{note}"}}"#)).collect::<Vec<_>>().join(","))), 2000) else { panic!() };
        let s = p.keep(&walk);
        assert_eq!(s, format!("GalleryWalk: my picks are in gallery-walk/{id}/picks.md. Read that file and do what it says."));
        assert!(p.words(&walk).len() > MOST_PROMPT);
    }

    #[test]
    fn the_chat_it_began_in() {
        let d = test_dir("began");
        let f = d.join("c.jsonl");
        fs::write(&f, "{\"type\":\"user\",\"message\":\"Do the GalleryWalk described in gallery-walk/2026-12-25-a3f1/walk.md\"}\n").unwrap();
        assert!(began(&f, "2026-12-25-a3f1") && !began(&f, "2026-12-25-a3f2") && !began(&f, "") && !began(&d.join("no"), "2026-12-25-a3f1"));
    }
}
