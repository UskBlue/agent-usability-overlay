//! What one chat file adds up to, read from its lines as they are added.
use crate::loose::{fields, is_true, mend, number, string, text};
use memchr::{memchr, memchr_iter, memmem::Finder, memrchr};
use overlay_model::{json, one_line, time::{self, Ms}, todo::{self, Said}, Price};
use std::{collections::{hash_map::Entry, HashMap, HashSet}, fs::File, hash::{BuildHasherDefault, Hash, Hasher}, io::{self, Read, Seek, SeekFrom}, path::Path, time::SystemTime};

/// The keys are hashes already.
#[derive(Default)]
pub struct AsIs(u64);
impl Hasher for AsIs {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, _: &[u8]) { unreachable!("only for u64") }
    fn write_u64(&mut self, n: u64) { self.0 = n; }
}
pub type Ids = HashSet<u64, BuildHasherDefault<AsIs>>;
#[allow(deprecated)] // SipHasher with its fixed keys: the same id has the same hash in every chat.
fn hash(of: impl Hash) -> u64 { let mut h = std::hash::SipHasher::new(); of.hash(&mut h); h.finish() }

/// One reply of Claude: when, all its tokens, those it was sent, and what they weigh for the limit. `model` is a place in Tally::models.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reply { pub id: u64, pub at: Ms, pub tokens: i64, pub sent: i64, pub cost: f64, model: u32 }

/// A file made or changed: when last, and whether it was new.
#[derive(Debug, Clone, PartialEq)]
pub struct Touched { pub path: String, pub at: Ms, pub is_made: bool }

#[derive(Debug, Default)]
pub struct Tally {
    /// False until the file could be opened once.
    pub is_opened: bool,
    /// Up to where it is counted: always the start of a line.
    offset: u64,
    /// How much of a far too long line, which starts at offset, was passed over.
    skipped: u64,
    /// The file's size and time when it was last opened.
    pub looked: Option<(u64, SystemTime)>,
    /// In the order they first came. One that comes again keeps its place.
    pub replies: Vec<Reply>,
    places: HashMap<u64, u32, BuildHasherDefault<AsIs>>,
    models: Vec<(String, Price)>,
    pub title: String,
    /// The name Claude gave it, for a chat the app keeps no record of.
    pub own_title: String,
    /// When the person, or an app for them, last asked something; 0 for never.
    pub asked_at: Ms,
    pub folder: Option<String>,
    /// The Claude project it is a thread of: name and id.
    pub project: Option<(String, String)>,
    pub files: Vec<Touched>,
    file_places: HashMap<String, usize>,
    /// The lines about its to-do list.
    pub said: Vec<(Ms, Said)>,
}

/// Two spellings of one path: Windows does not tell capitals from small letters.
pub fn same_path(path: &str) -> String { if cfg!(windows) { fold(path) } else { path.into() } }
/// Letter by letter to capitals, as .NET compares.
pub fn fold(s: &str) -> String {
    if s.is_ascii() { return s.to_ascii_uppercase(); }
    s.chars().map(|c| { let mut up = c.to_uppercase(); match (up.next(), up.next()) { (Some(u), None) => u, _ => c } }).collect()
}

const PIECE: usize = 256 * 1024;
/// From this length on, a line is passed over.
const CHUNK: usize = 32 * 1024 * 1024;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind { Reply, Ask, File, Name, Told }

const NAMED: &[u8] = b"{\"type\":\"custom-title\"";
const OWN_NAMED: &[u8] = b"{\"type\":\"ai-title\"";
const PROJECT: &[u8] = b"Where you are\\n\\nProject: \\\"";
const PROJECT_ID: &[u8] = b"\\\" (id: `chan_";

/// Tells from a line's bytes whether it counts, and as what. Most lines are long and hold nothing to count. Made once for each thread.
pub struct Words { assistant: Finder<'static>, usage: Finder<'static>, user: Finder<'static>, tool_result: Finder<'static>, use_result: Finder<'static>, patch: Finder<'static>, told: Finder<'static>, project: Finder<'static>, project_id: Finder<'static> }
impl Default for Words {
    fn default() -> Self {
        let f = |s: &'static str| Finder::new(s);
        Words { assistant: f("\"type\":\"assistant\""), usage: f("\"usage\""), user: f("\"type\":\"user\""), tool_result: f("\"type\":\"tool_result\""), use_result: f("\"toolUseResult\":{"),
            patch: f("\"structuredPatch\""), told: f("\"systemPrompt\":["), project: Finder::new(PROJECT), project_id: Finder::new(PROJECT_ID) }
    }
}
impl Words {
    pub fn kind(&self, line: &[u8]) -> Option<Kind> {
        let has = |f: &Finder| f.find(line).is_some();
        if has(&self.assistant) && has(&self.usage) { return Some(Kind::Reply); }
        if has(&self.user) && !has(&self.tool_result) { return Some(Kind::Ask); }
        if has(&self.use_result) && has(&self.patch) { return Some(Kind::File); }
        if line.starts_with(NAMED) || line.starts_with(OWN_NAMED) { return Some(Kind::Name); }
        has(&self.told).then_some(Kind::Told)
    }

    /// What Claude was told at a thread's start names its project. In words quoted in a chat, the key's own quotes would have a backslash.
    fn project(&self, line: &str) -> Option<(String, String)> {
        for start in self.project.find_iter(line.as_bytes()) {
            let rest = &line[start + PROJECT.len()..];
            for end in self.project_id.find_iter(rest.as_bytes()) {
                let name = &rest[..end];
                if name.is_empty() { continue; }
                if name.encode_utf16().take(401).count() > 400 { break; }
                let id = &rest[end + PROJECT_ID.len()..];
                let long = id.bytes().take_while(u8::is_ascii_alphanumeric).count();
                if long == 0 || !id[long..].starts_with("`)") { continue; }
                return Some((one_line(&text(&format!("\"{name}\"")).filter(|_| is_one_string(name))?), format!("chan_{}", &id[..long])));
            }
        }
        None
    }
}
/// Whether no quote in it ends the string early.
fn is_one_string(inner: &str) -> bool {
    let mut is_escaped = false;
    for b in inner.bytes() { if is_escaped { is_escaped = false } else if b == b'\\' { is_escaped = true } else if b == b'"' { return false } }
    !is_escaped
}

#[derive(Default)]
struct Row<'a> { kind: Option<&'a str>, custom: Option<&'a str>, own: Option<&'a str>, message: Option<&'a str>, at: Option<&'a str>, cwd: Option<&'a str>, result: Option<&'a str>, summary: Option<&'a str>, meta: Option<&'a str>, uuid: Option<&'a str> }
#[derive(Default)]
struct Message<'a> { id: Option<&'a str>, model: Option<&'a str>, content: Option<&'a str>, usage: Option<&'a str> }

fn row(line: &str) -> Option<Row<'_>> {
    let mut r = Row::default();
    fields(line, |key, v| match key {
        b"type" => r.kind = Some(v), b"customTitle" => r.custom = Some(v), b"aiTitle" => r.own = Some(v), b"message" => r.message = Some(v), b"timestamp" => r.at = Some(v), b"cwd" => r.cwd = Some(v),
        b"toolUseResult" => r.result = Some(v), b"isCompactSummary" => r.summary = Some(v), b"isMeta" => r.meta = Some(v), b"uuid" => r.uuid = Some(v), _ => {}
    }).then_some(r)
}

/// Word that a helper is done, which comes in the middle of a request.
fn is_news(content: Option<&str>) -> bool {
    const NEWS: &str = "<task-notification>";
    let Some(inner) = content.and_then(|c| c.strip_prefix('"')) else { return false };
    let start = &inner.as_bytes()[..inner.len().min(NEWS.len() * 6)];
    if start.starts_with(NEWS.as_bytes()) { return true; }
    memchr(b'\\', start).is_some() && string(content).starts_with(NEWS)
}

impl Tally {
    fn put(&mut self, r: Reply) {
        match self.places.entry(r.id) {
            Entry::Occupied(at) => self.replies[*at.get() as usize] = r,
            Entry::Vacant(at) => { at.insert(self.replies.len() as u32); self.replies.push(r); }
        }
    }

    /// All tokens, also what Claude reads again on each reply. Claude's own usage page counts like this, and the 5-hour limit was seen to
    /// move with it. A new kind of line to look at must be added to Words::kind too, or it never gets here.
    pub fn count(&mut self, words: &Words, bytes: &[u8]) -> bool {
        let Some(kind) = words.kind(bytes) else { return false };
        let line = String::from_utf8_lossy(bytes);
        if kind == Kind::Told {
            let found = words.project(&line);
            let is_found = found.is_some();
            if is_found { self.project = found; }
            return is_found;
        }
        if let Some(r) = row(&line) { self.count_row(kind, r); return true; }
        // Broken, or it has bare control characters, which the C# version let pass.
        let mended = mend(&line);
        if mended != line { if let Some(r) = row(&mended) { self.count_row(kind, r); return true; } }
        false
    }

    fn count_row(&mut self, kind: Kind, r: Row) {
        let is = string(r.kind);
        if is == "custom-title" { self.title = one_line(&string(r.custom)); return; }
        if is == "ai-title" { self.own_title = one_line(&string(r.own)); return; }
        let at = time::parse(&string(r.at));
        if self.folder.is_none() { let cwd = string(r.cwd); if !cwd.is_empty() { self.folder = Some(cwd.into()); } }
        if kind == Kind::File {
            let (mut path, mut how) = (None, None);
            if let Some(result) = r.result { fields(result, |key, v| match key { b"filePath" => path = Some(v), b"type" => how = Some(v), _ => {} }); }
            let path = string(path);
            let Some(at) = at.filter(|_| !path.is_empty()) else { return };
            let is_made = string(how) == "create";
            match self.file_places.entry(same_path(&path)) {
                Entry::Occupied(place) => { let f = &mut self.files[*place.get()]; f.at = at; f.is_made |= is_made; }
                Entry::Vacant(place) => { place.insert(self.files.len()); self.files.push(Touched { path: path.into(), at, is_made }); }
            }
            return;
        }
        let Some(at) = at else { return };
        let mut m = Message::default();
        if let Some(message) = r.message { fields(message, |key, v| match key { b"id" => m.id = Some(v), b"model" => m.model = Some(v), b"content" => m.content = Some(v), b"usage" => m.usage = Some(v), _ => {} }); }
        let is_summary = is_true(r.summary);
        if is_summary { self.count_summary(at); }
        // A summary when the chat got too long comes in the middle of a request too.
        if is == "user" && !is_summary && !is_true(r.meta) && !is_news(m.content) { self.asked_at = at; }
        let Some(usage) = m.usage.filter(|u| is == "assistant" && *u != "null") else { return };
        if let Some(content) = m.content { self.hear(at, content); }
        let mut id = string(m.id);
        if id.is_empty() { id = string(r.uuid); }
        let (mut fresh, mut saved, mut again, mut wrote, mut fast, mut parts) = (None, None, None, None, None, None);
        fields(usage, |key, v| match key { b"input_tokens" => fresh = Some(v), b"cache_creation_input_tokens" => saved = Some(v), b"cache_read_input_tokens" => again = Some(v), b"output_tokens" => wrote = Some(v), b"speed" => fast = Some(v), b"cache_creation" => parts = Some(v), _ => {} });
        let mut long = None;
        if let Some(parts) = parts { fields(parts, |key, v| if key == b"ephemeral_1h_input_tokens" { long = Some(v) }); }
        let (fresh, saved, again, wrote) = (number(fresh), number(saved), number(again), number(wrote));
        let long = saved.min(number(long));
        let model = self.model(&string(m.model));
        let cost = self.models[model as usize].1.cost(fresh, saved - long, long, again, wrote) * if string(fast) == "fast" { 2.0 } else { 1.0 };
        self.put(Reply { id: hash(&*id), at, tokens: (fresh + saved + again + wrote) as i64, sent: (fresh + saved + again) as i64, cost, model });
    }

    /// Only what Claude writes to the person counts, not what it puts in files. Few replies have such a line, so the others are not looked into.
    fn hear(&mut self, at: Ms, content: &str) {
        if memchr::memmem::find(content.as_bytes(), todo::MARK.as_bytes()).is_none() { return; }
        let Ok(blocks) = serde_json::from_str::<Vec<serde_json::Value>>(content) else { return };
        for b in blocks.iter().filter(|b| json::str(b, "type") == "text") { self.said.extend(todo::said(json::str(b, "text")).into_iter().map(|s| (at, s))); }
    }

    pub fn price(&self, r: &Reply) -> Price { self.models[r.model as usize].1 }
    fn model(&mut self, name: &str) -> u32 {
        let at = self.models.iter().position(|m| m.0 == name).unwrap_or_else(|| { self.models.push((name.into(), Price::of(name))); self.models.len() - 1 });
        at as u32
    }

    /// When a chat gets too long, Claude reads all of it once more to write a summary. The chat's file has the summary but not what it took.
    /// It read as much as the last reply before it. The other two numbers come from Claude's own totals of a chat with 8 summaries.
    fn count_summary(&mut self, at: Ms) {
        const ASKED: f64 = 7000.0;
        const WRITTEN: f64 = 8000.0;
        // The line can come minutes after the summary was made, with newer replies in between. Of two at one time, the first counts.
        let last = self.replies.iter().filter(|r| r.at <= at && r.sent > 0).fold(None::<Reply>, |best, r| if best.is_some_and(|b| b.at >= r.at) { best } else { Some(*r) });
        let Some(last) = last else { return };
        let cost = self.models[last.model as usize].1.cost(ASKED, 0.0, 0.0, last.sent as f64, WRITTEN);
        self.put(Reply { id: hash(("summary", at)), at, tokens: last.sent + (ASKED + WRITTEN) as i64, sent: 0, cost, model: last.model });
    }

    /// Counts what was added to the file since the last time. True when that changed anything.
    pub fn follow(&mut self, path: &Path, words: &Words, buf: &mut Vec<u8>) -> io::Result<bool> {
        let mut f = File::open(path)?;
        let mut is_new = !self.is_opened;
        self.is_opened = true;
        // What was read ended with a line. If it no longer does, or the file is shorter, it was written anew.
        let mut is_same = self.skipped == 0 || f.metadata()?.len() >= self.offset + self.skipped;
        if is_same && self.offset > 0 {
            f.seek(SeekFrom::Start(self.offset - 1))?;
            let mut end = [0];
            is_same = f.read(&mut end)? == 1 && end[0] == b'\n';
        }
        if !is_same { *self = Tally { is_opened: true, ..Default::default() }; is_new = true; }
        if !is_same || self.skipped > 0 { f.seek(SeekFrom::Start(self.offset + self.skipped))?; }

        // In pieces, each cut at a line's end, so a long chat is counted from its first message.
        if buf.len() < PIECE { buf.resize(PIECE, 0); }
        let mut have = 0;
        loop {
            while have < buf.len() {
                match f.read(&mut buf[have..]) { Ok(0) => break, Ok(n) => have += n, Err(e) if e.kind() == io::ErrorKind::Interrupted => {} Err(e) => return Err(e) }
            }
            let is_end = have < buf.len();
            if self.skipped > 0 {
                let Some(end) = memchr(b'\n', &buf[..have]) else { self.skipped += have as u64; have = 0; if is_end { break } else { continue } };
                self.offset += self.skipped + end as u64 + 1;
                self.skipped = 0;
                buf.copy_within(end + 1..have, 0);
                have -= end + 1;
            }
            if let Some(end) = memrchr(b'\n', &buf[..have]) {
                let mut from = 0;
                for to in memchr_iter(b'\n', &buf[..=end]) { if to > from { is_new |= self.count(words, &buf[from..to]); } from = to + 1; }
                self.offset += end as u64 + 1;
                buf.copy_within(end + 1..have, 0);
                have -= end + 1;
            }
            if is_end { break; } // What is left is a line still being written.
            if have == buf.len() {
                if have < CHUNK { buf.resize(have * 2, 0); } else { self.skipped = have as u64; have = 0; } // A line longer than the piece.
            }
        }
        if buf.len() > 2 * PIECE { buf.truncate(PIECE); buf.shrink_to_fit(); }
        Ok(is_new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn told(t: &Tally) -> String {
        format!("{} {} {:?} {:?} {}\n{:?}\n{:?}", t.title, t.own_title, t.folder, t.project, t.asked_at, t.replies.iter().map(|r| (r.id, r.at, r.tokens, r.cost.to_bits())).collect::<Vec<_>>(), t.files)
    }

    /// From RamTest.cs: a chat with very long lines is counted as if every line was looked at in full.
    #[test]
    fn long_lines() {
        let at = "\"cwd\":\"C:\\\\Shop\",\"timestamp\":\"2026-12-01T10:00:00Z\"";
        let (big, jp) = ("x".repeat(700_000), "\u{65e5}\u{672c} ");
        let mut lines = Vec::new();
        for i in 0..300 {
            lines.push(format!("{{\"type\":\"user\",{at},\"message\":{{\"content\":\"{jp}ask {i}{}\"}}}}", if i == 100 { &big } else { "" }));
            lines.push(format!("{{\"type\":\"assistant\",{at},\"message\":{{\"id\":\"m{}\",\"content\":\"{}\",\"usage\":{{\"input_tokens\":{i},\"output_tokens\":2}}}}}}", i / 2, if i == 150 { &big } else { jp }));
            lines.push(format!("{{\"type\":\"user\",{at},\"message\":{{\"content\":[{{\"type\":\"tool_result\",\"content\":\"{}\"}}]}}}}", if i % 50 == 0 { &big } else { "short" }));
            lines.push(format!("{{\"type\":\"user\",{at},\"message\":{{\"content\":[{{\"type\":\"tool_result\"}}]}},\"toolUseResult\":{{\"type\":\"{}\",\"filePath\":\"C:\\\\Shop\\\\{}.txt\",\"structuredPatch\":[]}}}}", if i % 2 == 0 { "create" } else { "update" }, i % 7));
            lines.push("{\"type\":\"progress\",\"text\":\"\\\"type\\\":\\\"user\\\"\"}".into());
        }
        lines.insert(40, format!("{{\"type\":\"custom-title\",\"customTitle\":\"My  {jp}chat\"}}"));
        lines.insert(41, format!("{{\"type\":\"ai-title\",\"aiTitle\":\"Own {jp}title\"}}"));
        lines.insert(41, "{\"type\":\"system\",\"systemPrompt\":[\"Where you are\\n\\nProject: \\\"Shop\\\" (id: `chan_abc1`)\"]}".into());
        lines.insert(41, String::new());
        lines.insert(42, "{\"type\":\"user\" broken".into());
        let path = std::env::temp_dir().join(format!("overlay-claude-long-{}.jsonl", std::process::id()));
        std::fs::write(&path, lines.join("\n") + "\n{\"type\":\"assistant\", half").unwrap();
        let (words, mut buf, mut each, mut read) = (Words::default(), Vec::new(), Tally::default(), Tally::default());
        for l in &lines { each.count(&words, l.as_bytes()); }
        assert!(read.follow(&path, &words, &mut buf).unwrap());
        assert_eq!(told(&read), told(&each));
        assert_eq!((read.replies.len(), read.replies[149].tokens, read.files.len(), read.files.iter().all(|f| f.is_made)), (150, 301, 7, true));
        assert_eq!((read.title.as_str(), read.own_title.as_str(), read.project.clone()), ("My \u{65e5}\u{672c} chat", "Own \u{65e5}\u{672c} title", Some(("Shop".into(), "chan_abc1".into()))));
        assert!(!read.follow(&path, &words, &mut buf).unwrap(), "nothing new");
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(("\n".to_string() + &lines[1].replace("\"m0\"", "\"later\"") + "\n").as_bytes()).unwrap();
        assert!(read.follow(&path, &words, &mut buf).unwrap() && read.replies.len() == 151, "what is added later counts too");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn to_do_lines() {
        let line = |at: u32, kind: &str, blocks: serde_json::Value| serde_json::json!({ "type": kind, "timestamp": format!("2026-12-01T10:00:0{at}Z"), "message": { "id": format!("m{at}"), "content": blocks, "usage": { "output_tokens": 2 } } }).to_string();
        let text = |t: &str| serde_json::json!([{ "type": "text", "text": t }]);
        let (words, mut t) = (Words::default(), Tally::default());
        for l in [line(1, "assistant", text("To-do:\n1. [ ] A \"door\"\n2. [x] B")), line(2, "user", text("To-do done: 1")), line(3, "assistant", serde_json::json!([{ "type": "tool_use", "input": { "content": "To-do done: 1" } }])),
            line(4, "assistant", serde_json::json!("To-do done: 1")), line(5, "assistant", text("It is painted.\n\nTo-do done: 1"))] { t.count(&words, l.as_bytes()); }
        let at = |s: i64| time::parse("2026-12-01T10:00:00Z").unwrap() + s * 1000;
        assert_eq!(t.said, [(at(1), Said::List(vec![(1, "A \"door\"".into(), false), (2, "B".into(), true)])), (at(5), Said::Done(vec![1]))]);
    }

    /// A line's kind from its bytes is what it is from its text, by the C# version's own rule.
    #[test]
    fn kinds() {
        const PARTS: [&str; 12] = ["\"type\":\"assistant\"", "\"usage\"", "\"type\":\"user\"", "\"type\":\"tool_result\"", "\"toolUseResult\":{", "\"structuredPatch\"", "{\"type\":\"custom-title\"", "{\"type\":\"ai-title\"", "\"systemPrompt\":[", "\"type\":\"", "\u{e5}\"", "{"];
        let (words, mut seed) = (Words::default(), 5u32);
        let mut next = |n: u32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345); (seed >> 16) % n };
        for _ in 0..20_000 {
            let line: String = (0..next(6)).map(|_| PARTS[next(12) as usize]).collect();
            let has = |i: usize| line.contains(PARTS[i]);
            let (reply, ask) = (has(0) && has(1), has(2) && !has(3));
            let want = if reply { Some(Kind::Reply) } else if ask { Some(Kind::Ask) } else if has(4) && has(5) { Some(Kind::File) } else if line.starts_with(PARTS[6]) || line.starts_with(PARTS[7]) { Some(Kind::Name) } else if has(8) { Some(Kind::Told) } else { None };
            assert_eq!(words.kind(line.as_bytes()), want, "{line}");
        }
    }

    #[test]
    fn project_names() {
        let words = Words::default();
        let told = |name: &str, id: &str| words.project(&format!("{{\"systemPrompt\":[\"Where you are\\n\\nProject: \\\"{name}\\\" (id: `{id}`)\"]}}")).map(|p| p.0);
        assert_eq!(told("a  b", "chan_1").as_deref(), Some("a b"));
        assert_eq!(told(&"n".repeat(400), "chan_1").map(|n| n.len()), Some(400));
        for (name, id) in [("", "chan_1"), (&*"n".repeat(401), "chan_1"), ("a", "chan_"), ("a", "chan_-"), ("a", "else_1"), ("a\"b", "chan_1")] { assert_eq!(told(name, id), None, "{name} {id}"); }
        assert_eq!(told("a\\\" (id: `chan_-`) b", "chan_2").as_deref(), Some("a\" (id: `chan_-`) b"), "goes on to the first full match");
    }
}
