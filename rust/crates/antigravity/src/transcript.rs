//! One chat's transcript.jsonl: a row for each step, only ever added to. It is followed from where the last read ended.
use memchr::{memchr, memmem, memrchr};
use overlay_model::{json, one_line, time::{self, Ms}};
use serde_json::Value;
use std::{collections::{hash_map::DefaultHasher, HashMap}, fs::File, hash::{Hash, Hasher}, io::{self, Read, Seek, SeekFrom}, path::Path, time::SystemTime};

const PIECE: usize = 256 * 1024;
/// A line longer than this is passed over.
const LONGEST: usize = 32 * 1024 * 1024;
const TAIL: usize = 64;

/// ASSUMPTION, not seen anywhere: `input_tokens` has `cache_read_tokens` in it, as in Gemini's own API. The only place that knows.
pub const INPUT_HAS_CACHED: bool = true;
/// Fresh and cached tokens of a reply. More cached than input can only mean that the assumption is wrong, so then they are added.
pub fn split_input(input: f64, cached: f64) -> (f64, f64) {
    if INPUT_HAS_CACHED && cached <= input { (input - cached, cached) } else { (input, cached) }
}

/// ASSUMPTION: what tokens weigh against each other, as Google's prices are not known here. Only the shares between chats come from it,
/// so the unit means nothing, and a Pro and a Flash model count the same.
pub const WEIGHT_FRESH: f64 = 1.0;
pub const WEIGHT_CACHED: f64 = 0.1;
pub const WEIGHT_OUTPUT: f64 = 6.0;

#[derive(Debug, Clone, Copy)]
pub struct Reply { pub at: Ms, pub tokens: i64, pub cost: f64, /// The same in a copy of the chat.
    pub print: u64 }

#[derive(Debug, Clone, Copy)]
pub struct Change { pub at: Ms, /// When a tool that writes whole files first wrote it.
    pub written_at: Option<Ms> }

#[derive(Debug, Default)]
pub struct Tally {
    offset: u64,
    size: u64,
    stamp: Option<SystemTime>,
    /// The last bytes that were read: when they are no longer there, the file was written anew.
    tail: Vec<u8>,
    pub replies: HashMap<(i64, Ms), Reply>,
    /// The first words of the first request.
    pub title: String,
    pub asked_at: Ms,
    /// What the last tool call said it does; empty after a new request.
    pub doing: String,
    pub files: HashMap<String, Change>,
}

/// Tools that write a whole file, and those that change a part of one. Names from the app's own scripts and program.
const WRITES: &[&str] = &["write_file", "write_to_file", "create_file"];
const EDITS: &[&str] = &["edit_file", "replace_file_content", "multi_replace_file_content"];

/// A tool's words can be JSON inside JSON: "\"c:\\a.txt\"".
fn arg(args: &Value, keys: &[&str]) -> String {
    let s = keys.iter().map(|k| json::str(args, k).trim()).find(|s| !s.is_empty()).unwrap_or("");
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') { serde_json::from_str(s).unwrap_or_else(|_| s[1..s.len() - 1].to_string()) } else { s.to_string() }
}

/// At most `most` letters, cut between words where it can be.
pub fn short(s: &str, most: usize) -> String {
    let s = one_line(s);
    let Some((end, _)) = s.char_indices().nth(most) else { return s };
    let cut = s[..end].rfind(' ').filter(|c| *c > end / 2).unwrap_or(end);
    format!("{}\u{2026}", s[..cut].trim_end())
}

/// What the person typed: the app puts it in USER_REQUEST and adds blocks of its own.
fn request(content: &str) -> &str {
    let Some(from) = content.find("<USER_REQUEST>") else { return if content.trim_start().starts_with('<') { "" } else { content } };
    let rest = &content[from + "<USER_REQUEST>".len()..];
    &rest[..rest.find("</USER_REQUEST>").unwrap_or(rest.len())]
}

fn label(call: &Value) -> String {
    let name = json::str(call, "name");
    let args = call.get("args").unwrap_or(&Value::Null);
    let said = arg(args, &["toolSummary", "toolAction"]);
    if !said.is_empty() { return short(&said, 96); }
    let path = arg(args, PATHS);
    let file = path.rsplit(['/', '\\']).next().unwrap_or("");
    let verb = if WRITES.contains(&name) { "Write" } else if EDITS.contains(&name) { "Edit" } else if name == "read_file" { "Read" } else { return short(name, 96) };
    if file.is_empty() { short(name, 96) } else { short(&format!("{verb} {file}"), 96) }
}
const PATHS: &[&str] = &["TargetFile", "Path", "AbsolutePath"];

/// file:///c%3A/Users/me -> C:\Users\me, file:///home/me -> /home/me. A plain path stays one; None when it is not a whole path.
pub fn path_of(s: &str) -> Option<String> {
    let mut p = s.to_string();
    if s.get(..7).is_some_and(|h| h.eq_ignore_ascii_case("file://")) {
        let raw = &s.as_bytes()[7..];
        let (mut out, mut i) = (Vec::with_capacity(raw.len()), 0);
        while i < raw.len() {
            let hex = (raw[i] == b'%').then(|| raw.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
            match hex { Some(b) => { out.push(b); i += 3; } None => { out.push(raw[i]); i += 1; } }
        }
        p = String::from_utf8(out).ok()?;
        if !p.starts_with('/') { p.insert_str(0, "//"); } // A folder on another PC.
        else if has_drive(&p[1..]) { p.remove(0); }
    }
    if has_drive(&p) || p.starts_with("\\\\") || p.starts_with("//") {
        let mut p = p.replace('/', "\\");
        if has_drive(&p) { let up = p[..1].to_ascii_uppercase(); p.replace_range(..1, &up); }
        return Some(p);
    }
    p.starts_with('/').then_some(p)
}
fn has_drive(p: &str) -> bool { let b = p.as_bytes(); b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || matches!(b[2], b'/' | b'\\')) }

/// A count; protobuf writes long ones as text.
fn count(row: &Value, key: &str) -> f64 {
    let n = match row.get(key) { Some(Value::String(s)) => s.parse().unwrap_or(0.0), Some(v) => v.as_f64().unwrap_or(0.0), None => 0.0 };
    if n.is_finite() { n.max(0.0) } else { 0.0 }
}

impl Tally {
    /// Reads what is new. On an error, all that was counted stays.
    pub fn follow(&mut self, path: &Path, size: u64, stamp: Option<SystemTime>) -> io::Result<()> {
        if self.stamp.is_some() && self.size == size && self.stamp == stamp { return Ok(()); }
        // On Windows, Rust opens files so that others can still write, rename and delete them.
        let mut f = File::open(path)?;
        let length = f.metadata()?.len();
        if self.offset > 0 && !self.is_same(&mut f, length)? { *self = Tally::default(); }
        let mut bytes = vec![0u8; (length.saturating_sub(self.offset) as usize).clamp(1, PIECE)];
        while self.offset < length {
            f.seek(SeekFrom::Start(self.offset))?;
            let mut got = 0;
            while got < bytes.len() {
                match f.read(&mut bytes[got..]) { Ok(0) => break, Ok(n) => got += n, Err(e) if e.kind() == io::ErrorKind::Interrupted => {} Err(e) => return Err(e) }
            }
            let Some(end) = memrchr(b'\n', &bytes[..got]) else {
                if got < bytes.len() || self.offset + got as u64 >= length { break; } // A line still being written.
                if got < LONGEST { bytes.resize(got * 2, 0); } else { self.offset += got as u64; self.keep_tail(&bytes[..got]); }
                continue;
            };
            let mut from = 0;
            while from <= end {
                let to = from + memchr(b'\n', &bytes[from..=end]).unwrap_or(end - from);
                self.line(&bytes[from..to]);
                from = to + 1;
            }
            self.offset += end as u64 + 1;
            self.keep_tail(&bytes[..=end]);
        }
        (self.size, self.stamp) = (size, stamp);
        Ok(())
    }
    fn keep_tail(&mut self, read: &[u8]) { self.tail = read[read.len().saturating_sub(TAIL)..].to_vec(); }
    fn is_same(&self, f: &mut File, length: u64) -> io::Result<bool> {
        if length < self.offset { return Ok(false); }
        let mut now = vec![0u8; self.tail.len()];
        f.seek(SeekFrom::Start(self.offset - now.len() as u64))?;
        f.read_exact(&mut now)?;
        Ok(now == self.tail)
    }

    /// Most rows are long tool results with nothing to count, so they are told by their bytes and never parsed.
    fn line(&mut self, line: &[u8]) {
        let has = |w: &str| memmem::find(line, w.as_bytes()).is_some();
        if !has("_tokens\"") && !has("\"USER_INPUT\"") && !has("\"tool_calls\"") { return; }
        let Ok(row) = serde_json::from_slice::<Value>(line) else { return };
        let Some(at) = time::parse(json::str(&row, "created_at")) else { return };
        if json::str(&row, "type") == "USER_INPUT" {
            // The app itself also puts words in, in the middle of a request.
            if json::str(&row, "source") != "USER_EXPLICIT" { return; }
            self.asked_at = at;
            self.doing.clear();
            if self.title.is_empty() { self.title = short(request(json::str(&row, "content")), 60); }
            return;
        }
        if json::str(&row, "source") != "MODEL" { return; }
        let calls = json::items(&row, "tool_calls");
        if json::str(&row, "type") == "PLANNER_RESPONSE" { self.doing = calls.last().map(label).unwrap_or_default(); }
        for call in calls {
            let name = json::str(call, "name");
            let is_write = WRITES.contains(&name);
            if !is_write && !EDITS.contains(&name) { continue; }
            let Some(path) = path_of(&arg(call.get("args").unwrap_or(&Value::Null), PATHS)) else { continue };
            let known = self.files.entry(path).or_insert(Change { at, written_at: None });
            known.at = known.at.max(at);
            if is_write && known.written_at.is_none() { known.written_at = Some(at); }
        }
        let (fresh, cached) = split_input(count(&row, "input_tokens"), count(&row, "cache_read_tokens"));
        let output = count(&row, "output_tokens");
        let tokens = (fresh + cached + output) as i64;
        if tokens == 0 { return; }
        let mut print = DefaultHasher::new();
        line.hash(&mut print);
        // A step that is written again counts once, as it was last. One without a number is its own.
        let step = row.get("step_index").and_then(Value::as_i64).unwrap_or(-1 - (print.finish() >> 2) as i64);
        self.replies.insert((step, at), Reply { at, tokens, cost: WEIGHT_FRESH * fresh + WEIGHT_CACHED * cached + WEIGHT_OUTPUT * output, print: print.finish() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};
    fn model(step: i64, input: i64, cached: i64, output: i64) -> String { format!("{{\"step_index\":{step},\"source\":\"MODEL\",\"type\":\"PLANNER_RESPONSE\",\"status\":\"DONE\",\"created_at\":\"2026-12-24T17:52:35Z\",\"model\":\"m\",\"input_tokens\":{input},\"cache_read_tokens\":{cached},\"output_tokens\":{output},\"content\":\"x\"}}\n") }
    fn sum(t: &Tally) -> i64 { t.replies.values().map(|r| r.tokens).sum() }
    fn read(t: &mut Tally, p: &Path) { let m = fs::metadata(p).unwrap(); t.follow(p, m.len(), None).unwrap(); }

    #[test]
    fn follows() {
        let p = std::env::temp_dir().join(format!("agy-follow-{}.jsonl", std::process::id()));
        let mut t = Tally::default();
        let half = model(2, 50, 0, 5);
        fs::write(&p, model(1, 100, 40, 10) + &half[..30]).unwrap();
        read(&mut t, &p);
        assert_eq!(sum(&t), 110, "a half line waits");
        fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(&half.as_bytes()[30..]).unwrap();
        read(&mut t, &p);
        assert_eq!(sum(&t), 165);
        fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(model(2, 60, 0, 5).as_bytes()).unwrap();
        read(&mut t, &p);
        assert_eq!(sum(&t), 175, "a step written again counts once");
        // Written anew: shorter, and then longer with a line end in the same place.
        fs::write(&p, model(1, 7, 0, 0)).unwrap();
        read(&mut t, &p);
        assert_eq!(sum(&t), 7);
        fs::write(&p, model(1, 9, 0, 0) + &model(2, 1, 0, 0)).unwrap();
        read(&mut t, &p);
        assert_eq!(sum(&t), 10);
        // Lines longer than a piece, and odd ones.
        let long = format!("{{\"type\":\"TOOL\",\"content\":\"{}\"}}\n", "é".repeat(PIECE));
        fs::write(&p, long.clone() + "nonsense \"input_tokens\"\n[1,\"tool_calls\"]\n\n" + &long + &model(3, 8, 0, 0)).unwrap();
        let mut t = Tally::default();
        read(&mut t, &p);
        assert_eq!(sum(&t), 8);
        fs::remove_file(&p).unwrap();
        assert!(t.follow(&p, 1, None).is_err());
        assert_eq!(sum(&t), 8, "a file that can't be read keeps its count");
    }
    #[test]
    fn weighs() {
        assert_eq!(split_input(100.0, 40.0), (60.0, 40.0));
        assert_eq!(split_input(10.0, 40.0), (10.0, 40.0));
        let mut t = Tally::default();
        t.line(model(1, 100, 40, 10).trim_end().as_bytes());
        assert_eq!(t.replies.values().next().unwrap().cost, 60.0 + 4.0 + 60.0);
    }
    #[test]
    fn words() {
        assert_eq!(request("<USER_REQUEST>\nHi there\n</USER_REQUEST>\n<ADDITIONAL_METADATA>x</ADDITIONAL_METADATA>").trim(), "Hi there");
        assert_eq!((request("plain"), request("<USER_SETTINGS_CHANGE>x")), ("plain", ""));
        assert_eq!(short("aaaa bbbb cccc", 10), "aaaa bbbb\u{2026}");
        assert_eq!(short("ééééé", 3), "ééé\u{2026}");
        let mut t = Tally::default();
        t.line(br#"{"step_index":4,"source":"MODEL","type":"PLANNER_RESPONSE","created_at":"2026-12-24T17:52:35Z","tool_calls":[{"name":"write_to_file","args":{"TargetFile":"\"c:\\\\a\\\\b.txt\"","toolSummary":"\"Making b\""}},{"name":"edit_file","args":{"Path":"rel.txt"}},{"name":"edit_file","args":{"Path":"/home/me/c.rs"}}]}"#);
        assert_eq!(t.doing, "Edit c.rs");
        let mut files: Vec<_> = t.files.iter().map(|f| (f.0.as_str(), f.1.written_at.is_some())).collect();
        files.sort();
        assert_eq!(files, [("/home/me/c.rs", false), ("C:\\a\\b.txt", true)]);
    }
    #[test]
    fn paths() {
        for (from, to) in [("file:///c%3A/My%20Code/%C3%A9", Some("C:\\My Code\\é")), ("file:///home/me", Some("/home/me")), ("file://pc/share", Some("\\\\pc\\share")), ("d:/x", Some("D:\\x")), ("x/y", None), ("", None), ("file:///a%zz%", Some("/a%zz%")), ("é", None)] {
            assert_eq!(path_of(from).as_deref(), to, "{from}");
        }
    }
}
