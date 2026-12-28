//! The words the buttons send, and what they read to write them. Nothing here leaves this PC.
use crate::{local::Local, paths::{self, read_text}, Choices};
use overlay_model::{json::str, time, FileUse};
use serde_json::{value::RawValue, Value};
use std::{collections::HashMap, fs::{self, File}, io::{self, BufRead, BufReader}, path::Path};

pub const IDEAS: &str = "gallery-walk";
pub const NOTES: &str = "continue-notes";
pub const HANDOFF: &str = "HANDOFF.md";
/// The C# version read no longer line of ideas.jsonl.
const LONGEST_IDEA: usize = 2_097_152;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Idea {
    pub walk: String, pub name: String, pub what: String, pub page: String, pub number: i32,
    /// The walk's folder, for those the overlay collected; and what the person thought of it: gallery::PICKED, BUILT, NO or "".
    pub from: String, pub mark: String,
}

pub fn has(folder: &str, name: &str) -> bool { Path::new(folder).join(name).is_file() }

/// What the new chat is told about AGENTS.md and CLAUDE.md; empty when the project has both.
pub fn setup(folder: &str, size: &str) -> String {
    let has_agents = has(folder, "AGENTS.md");
    let is_inside = !has(folder, "CLAUDE.md") && has(folder, ".claude/CLAUDE.md");
    let has_claude = is_inside || has(folder, "CLAUDE.md");
    if has_agents && has_claude { return String::new(); }
    let mut s = format!("\n## Do this first: AGENTS.md and CLAUDE.md\n\nOther agents read AGENTS.md in the top folder of a project, and Claude reads CLAUDE.md. The description is kept in AGENTS.md alone, so that all of them read the same one. The top folder here is {folder}.\n\n");
    if has_agents { s += "- AGENTS.md is already there. Leave it as it is.\n"; }
    else {
        s += "- Make AGENTS.md, ";
        s += match size {
            "Long" => "in full but under 200 lines. Describe the project: what it is, what it is for, how its parts fit together, and how to run and check it. Explain its file and folder structure: every folder, and what each file that matters holds. Leave out folders that tools fill by themselves.",
            "Medium" => "in under 100 lines. Describe the project: what it is, what it is for, and how to run and check it. Explain its file and folder structure: each main folder in a line, and the few files to know first.",
            _ => "in under 40 lines. Describe the project in a few lines, say how to run and check it, and name only the main folders.",
        };
        s += " Add what is confusing or easy to break, and the rules I gave in the old chat that still hold. Look at the real files first, and write only what you find.\n";
    }
    if has_claude {
        s += if is_inside { "- .claude/CLAUDE.md is already there. Add the line `@../AGENTS.md`" } else { "- CLAUDE.md is already there. Add the line `@AGENTS.md`" };
        s += " at its top if it is missing, and leave the rest as it is.\n";
    } else { s += "- Make CLAUDE.md with this one line in it: `@AGENTS.md`\n"; }
    s + "- Keep passwords, keys and other private details out of both.\n"
}

/// Writes HANDOFF.md. One that is there already is kept in the notes folder.
pub fn save(folder: &str, note: &str) -> io::Result<()> {
    let folder = Path::new(folder);
    let file = folder.join(HANDOFF);
    if let Ok(m) = fs::metadata(&file) {
        let at = Local::of(time::of(m.modified()?));
        let kept = folder.join(NOTES).join(format!("{} {} {HANDOFF}", at.day(), at.stamp()[11..19].replace('.', "")));
        fs::create_dir_all(folder.join(NOTES))?;
        fs::copy(&file, kept)?;
    }
    paths::write(&file, note.as_bytes())
}

/// How thorough, and who helps.
pub(crate) fn level(c: &Choices) -> String {
    let help = c.help();
    let is_alone = help.count == "0";
    let mut s = match c.level.as_str() {
        "Quick" => "- Level: quick. Go by what you know from this chat already, and open no files to look around. Keep each idea short, with 3 shapes at most if it has a drawing.",
        "Deep" => "- Level: deep. Look at the project first, and go in many different directions.",
        _ => "- Level: normal. Look at the project first, and drop ideas that are too alike.",
    }.to_string();
    if is_alone { s += " Come up with them yourself, without helpers.\n"; } else {
        s += &format!(" Start {} helper agents{} that each brainstorm in a different direction and give back only names with one line each. Then you keep the best, merge the ones that are too alike, and rank them.\n",
            help.count, if help.model == "Same" { String::new() } else { format!(" on the smaller model {}", help.model) });
    }
    s
}
/// What the ideas are about.
pub(crate) fn styles(c: &Choices) -> String {
    let mut s = match c.picked.len() {
        0 => "- Style: random. I don't know what I feel like, so surprise me: choose the directions yourself, as different from each other as you can.\n",
        1 => "- Style: every idea is about this:\n",
        _ => "- Style: every idea is about one of these, spread evenly:\n",
    }.to_string();
    for (style, words) in crate::choices::STYLES { if c.picked.iter().any(|p| p == style) { s += &format!("  - {style}: {words}\n"); } }
    s
}

/// A walk whose page Claude makes itself: for when the ready-made one could not be put in place. See `gallery::walk` for the usual one.
pub fn walk(c: &Choices) -> String {
    let mut s = format!("GalleryWalk: brainstorm at least {} unique ideas for what we are working on in this chat. Make one private artifact of them and give me its link; only when artifacts are not available, an HTML file in the {IDEAS} folder.\n\n", c.count);
    s += &level(c);
    s += &styles(c);
    s += "- The gallery is one web page. Each idea is a numbered card with ";
    s += if crate::gallery::has_drawings(c) { "its own small drawing, " } else { "no drawing, in a plain and simple page: " };
    s += "a short name, what it does in a plain sentence or two, how big the job is, and what to know first. Add tabs by topic with the best idea first, a pick button on every card and a \"Copy my picks\" button.\n";
    if c.is_short { s += &format!("- Short first: write only the name{}. The full story comes later, only for ideas I pick.\n", if crate::gallery::has_drawings(c) { ", one short line and the drawing" } else { " and one short line" }); }
    if c.is_plain { s += "- No big words: write every card for someone who does not write code.\n"; }
    if c.has_colors { s += "- Project colors: use the project's own main colors.\n"; }
    if c.is_remembering {
        s += &format!("- Remember ideas: {IDEAS}/ideas.jsonl in this chat's folder lists the ideas from earlier walks. If it is there, read it first, do not repeat or reword any of them, and carry on its numbering. Afterwards add one line for each new idea, and leave the old lines alone: {{\"walk\":\"<date> <short title>\",\"n\":1,\"name\":\"<name>\",\"what\":\"<one sentence>\",\"page\":\"<link or path of the gallery>\"}}\n");
    }
    if !c.walk_extra.trim().is_empty() { s += &format!("- Also: {}\n", c.walk_extra.trim()); }
    s + "\nThen give me the link and your five favorites. Do not build any of them until I have picked."
}

/// The ideas of earlier walks. Lines that are broken are passed over.
pub fn past(folder: &str) -> Vec<Idea> {
    if folder.is_empty() { return Vec::new(); }
    let Ok(text) = read_text(&Path::new(folder).join(IDEAS).join("ideas.jsonl")) else { return Vec::new() };
    let mut all: Vec<Idea> = text.lines().filter(|l| l.len() <= LONGEST_IDEA).filter_map(|line| {
        let row: Value = serde_json::from_str(line).or_else(|_| serde_json::from_str(&mended(line))).ok()?;
        let of = |key: &str| str(&row, key).to_string();
        let n = row.get("n").and_then(Value::as_f64).unwrap_or(0.0);
        Some(Idea { walk: of("walk"), name: of("name"), what: of("what"), page: of("page"), number: if n.abs() < i32::MAX as f64 { n as i32 } else { 0 }, from: of("from"), mark: String::new() }).filter(|i| !i.name.is_empty())
    }).collect();
    crate::gallery::complete(folder, &mut all);
    all
}

/// JSON may hold half an emoji, as \ud83d, which is no text here: a mark stands for it.
fn mended(json: &str) -> String {
    let half = |at: usize| json.get(at..at + 6).filter(|s| s.starts_with("\\u")).and_then(|s| u32::from_str_radix(&s[2..], 16).ok());
    let (mut s, mut at) = (String::with_capacity(json.len()), 0);
    while let Some(next) = json[at..].find('\\') {
        s += &json[at..at + next];
        at += next;
        let (end, is_half) = match half(at) {
            Some(0xD800..=0xDBFF) => if matches!(half(at + 6), Some(0xDC00..=0xDFFF)) { (at + 12, false) } else { (at + 6, true) },
            Some(0xDC00..=0xDFFF) => (at + 6, true),
            _ => (at + 1 + json[at + 1..].chars().next().map_or(0, char::len_utf8), false),
        };
        s += if is_half { "\\ufffd" } else { &json[at..end] };
        at = end;
    }
    s + &json[at..]
}

/// A part of a line of JSON, looked into only as far as needed: most of a long chat is pictures and what tools gave.
type Parts<'a> = HashMap<String, &'a RawValue>;
fn parts(raw: &str) -> Option<Parts<'_>> { serde_json::from_str(raw).ok() }
fn text_of(raw: Option<&&RawValue>) -> String {
    let Some(raw) = raw.map(|r| r.get()) else { return String::new() };
    serde_json::from_str(raw).or_else(|_| serde_json::from_str(&mended(raw))).unwrap_or_default()
}
fn is_true(row: &Parts, key: &str) -> bool { row.get(key).is_some_and(|v| v.get() == "true") }
fn blocks(content: Option<&&RawValue>) -> Vec<HashMap<String, Box<RawValue>>> {
    let all: Vec<&RawValue> = content.and_then(|c| serde_json::from_str(c.get()).ok()).unwrap_or_default();
    all.iter().filter_map(|b| serde_json::from_str(b.get()).ok()).collect()
}
fn texts(content: Option<&&RawValue>) -> String {
    if content.is_some_and(|c| c.get().starts_with('"')) { return text_of(content); }
    blocks(content).iter().filter(|b| text_of(b.get("type").map(|b| &**b).as_ref()) == "text").map(|b| text_of(b.get("text").map(|b| &**b).as_ref())).collect::<Vec<_>>().join("\n")
}

/// Cut to so many letters, as .NET counts them, and never inside an emoji.
pub(crate) fn clip(s: &str, most: usize) -> String {
    let s = s.trim();
    match cut(s, most) { short if short.len() == s.len() => s.into(), short => format!("{} [cut]", short.trim_end()) }
}
pub(crate) fn cut(s: &str, most: usize) -> &str {
    let mut n = 0;
    for (at, c) in s.char_indices() { n += c.len_utf16(); if n > most { return &s[..at]; } }
    s
}

/// What the app puts around text in a thread, taken off again.
fn unescaped(s: &str) -> String {
    let (mut all, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(at) = rest.find('&') {
        all += &rest[..at];
        rest = &rest[at..];
        let sign = rest.find(';').filter(|end| *end < 12).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => '\u{a0}',
                _ => { let n = name.strip_prefix('#')?; let n = match n.strip_prefix(['x', 'X']) { Some(hex) => u32::from_str_radix(hex, 16).ok()?, None => n.parse().ok()? }; char::from_u32(n).filter(|c| *c != '\0')? }
            };
            Some((c, end + 1))
        });
        match sign { Some((c, end)) => { all.push(c); rest = &rest[end..]; } None => { all.push('&'); rest = &rest[1..]; } }
    }
    all + rest
}

/// The inside of the first such tag at or after `from`, and where it ends.
fn tag<'a>(text: &'a str, from: usize, start: &str, needs: &str, end: &str) -> Option<(usize, usize, &'a str)> {
    let mut from = from;
    while let Some(at) = text[from..].find(start).map(|i| i + from) {
        if let Some(open) = text[at..].find('>').map(|i| i + at) {
            if text[at + start.len()..open].contains(needs) {
                if let Some(close) = text[open + 1..].find(end).map(|i| i + open + 1) { return Some((at, close + end.len(), &text[open + 1..close])); }
            }
        }
        from = at + start.len();
    }
    None
}

/// <wake a=" or <cited a="
fn is_thread(text: &str) -> bool {
    ["<wake ", "<cited "].iter().any(|t| text.match_indices(t).any(|(at, _)| {
        let rest = &text[at + t.len()..];
        let n = rest.bytes().take_while(|b| b.is_ascii_lowercase() || *b == b'-').count();
        n > 0 && rest[n..].starts_with("=\"")
    }))
}

/// What the app writes in the person's place, by how it begins. For those with a <, a space or > comes next.
const BY_APP: [&str; 25] = ["relay", "channel", "tick", "command-name", "command-message", "command-args", "command-contents", "local-command-stdout", "local-command-stderr", "local-command-caveat", "bash-input", "bash-stdout", "bash-stderr", "task-notification", "agent-message", "cross-session-message", "teammate-message", "project_claude_message", "coordinator-relay", "user-prompt-submit-hook", "persisted-output", "tool_use_error", "tools-used-before-summary", "side-sessions-event", "ci-monitor-event"];
const BY_APP_PLAIN: [&str; 5] = ["[SYSTEM NOTIFICATION", "[Request interrupted", "This session is being continued", "Another Claude session", "Caveat: The messages below "];

/// The person's own words in a saved prompt, without what the app wraps around them.
pub fn words(text: &str) -> String {
    if is_thread(text) {
        let (mut own, mut from) = (Vec::new(), 0);
        loop {
            let next = [("<message ", "from=\"human\"", "</message>"), ("<cited ", "author=\"user\"", "</cited>")].iter().filter_map(|t| tag(text, from, t.0, t.1, t.2)).min_by_key(|t| t.0);
            let Some((_, end, inner)) = next else { break };
            own.push(unescaped(inner).trim().to_string());
            from = end;
        }
        return own.join("\n");
    }
    let mut left = String::new();
    let mut from = 0;
    while let Some((at, end, _)) = tag(text, from, "<system-reminder", "", "</system-reminder>") { left += &text[from..at]; from = end; }
    left += &text[from..];
    let text = left.trim();
    let is_app = BY_APP_PLAIN.iter().any(|p| text.starts_with(p)) || text.strip_prefix('<').and_then(|t| t.split_once([' ', '>'])).is_some_and(|(name, _)| {
        BY_APP.contains(&name) || name.strip_prefix("ide_").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
    });
    if is_app { String::new() } else { text.into() }
}

struct Turn { asked: String, answer: String, is_posted: bool }

/// A note about a saved chat, made of its own lines: no model writes it, so it costs nothing. `files` are the chat's own.
pub fn note(transcript: &Path, title: &str, c: &Choices, files: &[FileUse], setup: &str) -> io::Result<String> {
    let (mut turns, mut summary): (Vec<Turn>, String) = (Vec::new(), String::new());
    let mut from = BufReader::with_capacity(1 << 16, File::open(transcript)?);
    let mut raw = Vec::new();
    loop {
        raw.clear();
        if from.read_until(b'\n', &mut raw)? == 0 { break; }
        let line = String::from_utf8_lossy(&raw);
        let is_ask = line.contains("\"type\":\"user\"") && !line.contains("\"type\":\"tool_result\"");
        let is_answer = !is_ask && line.contains("\"type\":\"assistant\"") && (line.contains("\"type\":\"text\"") || line.contains("post_message"));
        if !is_ask && !is_answer { continue; }
        let Some(row) = parts(line.trim_start_matches('\u{feff}')) else { continue };
        if is_true(&row, "isSidechain") { continue; }
        let message = row.get("message").and_then(|m| parts(m.get())).unwrap_or_default();
        let content = message.get("content");
        match text_of(row.get("type")).as_str() {
            "user" => {
                let text = texts(content);
                if is_true(&row, "isCompactSummary") { summary = text; continue; }
                if is_true(&row, "isMeta") && !text.contains("<wake ") { continue; }
                let words = words(&text);
                if !words.is_empty() && turns.last().is_none_or(|t| t.asked != words) { turns.push(Turn { asked: words, answer: String::new(), is_posted: false }); }
            }
            "assistant" => if let Some(turn) = turns.last_mut() {
                // In a project thread the person reads what was posted, not the text beside it.
                for b in blocks(content) {
                    if !text_of(b.get("name").map(|b| &**b).as_ref()).ends_with("post_message") { continue; }
                    turn.answer = b.get("input").and_then(|i| parts(i.get()).map(|i| text_of(i.get("text")))).unwrap_or_default();
                    turn.is_posted = true;
                }
                let said = texts(content);
                if !turn.is_posted && !said.trim().is_empty() { turn.answer = said.trim().into(); }
            },
            _ => {}
        }
    }
    let (most, answer) = match c.detail.as_str() { "Short" => (3, 500), "Long" => (60, 2500), _ => (10, 1200) };
    let now = Local::now();
    let mut s = format!("# Handoff from: {title}\n\nWritten {} {} by the Continue with New overlay button. These are lines from the old chat, not a summary, so long ones are cut.\n", now.day(), now.clock());
    if !c.new_extra.trim().is_empty() { s += &format!("\n## What I want now\n\n{}\n", c.new_extra.trim()); }
    s += setup;
    if let Some(first) = turns.first() {
        s += &format!("\n## How it started\n\n**I asked:** {}\n", clip(&first.asked, 800));
        if turns.len() <= most && !first.answer.is_empty() { s += &format!("\n**Claude answered:** {}\n", clip(&first.answer, answer)); }
    }
    if c.detail == "Long" && !summary.is_empty() { s += &format!("\n## Claude's own summary of the earlier part\n\n{}\n", clip(&summary, 12000)); }
    s += "\n## The latest part, oldest first\n";
    for turn in turns.iter().skip(turns.len().saturating_sub(most).max(1)) {
        s += &format!("\n**I asked:** {}\n", clip(&turn.asked, 1500));
        if !turn.answer.is_empty() { s += &format!("\n**Claude answered:** {}\n", clip(&turn.answer, answer)); }
    }
    let list: Vec<String> = files.iter().take(if c.detail == "Short" { 10 } else { 40 }).map(|f| format!("- {}{}", f.path, if f.is_made { " (new)" } else { "" })).collect();
    if !list.is_empty() { s += &format!("\n## Files it made or changed in the last 24 hours\n\n{}\n", list.join("\n")); }
    if c.detail == "Long" { s += &format!("\n## If something is missing\n\nThe whole old chat is saved at {}. It is long, so search it instead of reading it all.\n", transcript.display()); }
    Ok(s)
}

/// What the new chat is asked.
pub fn go_on(title: &str, is_setup: bool, c: &Choices) -> String {
    let act = match c.action.as_str() {
        "Just catch up" => "Then tell me in a few lines where we are and what is left, and wait for me.",
        "Keep going" => "Then check where things stand and carry on with what is left until it is done.",
        _ => "Then check where things stand, do the next step only, and show me the result.",
    };
    format!("Continue from my earlier chat \"{}\". First read {HANDOFF}{}{act}", clip(title, 80).replace('"', "'"), if is_setup { " and set up AGENTS.md and CLAUDE.md as it says. " } else { ". " })
}

/// The rules of a new project: the person's own prompt or the usual one, and always what they picked in the menu, whatever the prompt says.
pub fn project(c: &Choices) -> String {
    let own = c.project_prompt.trim();
    let mut s = if own.is_empty() { overlay_model::PROJECT_PROMPT } else { own }.to_string();
    let idea = c.idea.trim();
    let github = match c.github.as_str() { "Yes" => "Put it on GitHub: ", "No" => "No GitHub: it stays on this PC.", "Ask me" => "Ask me if it goes on GitHub. If so: ", _ => "" };
    if idea.is_empty() && github.is_empty() { return s; }
    s += "\n\nWhat I picked for this project:";
    if !idea.is_empty() { s += &format!("\n- What I want to make: {idea}"); }
    if !github.is_empty() { s += "\n- "; s += github; }
    if matches!(c.github.as_str(), "Yes" | "Ask me") { s += "make a repository, private unless I say otherwise. Each feature gets its own branch from main, with tests. When all tests pass, merge it into main yourself. Ask me before each release."; }
    s
}

/// The same as a first message: it has the rules saved for every later chat, and begins.
pub fn project_start(c: &Choices) -> String {
    project(c) + "\n\nFirst save all of the above as this project's instructions, so each new thread follows it. If you can't change those, write it in AGENTS.md, with the line `@AGENTS.md` in CLAUDE.md. Then show me the tasks and begin with the first."
}

/// The first message when the rules are in the project as a file: short, as it stays on top of the chat.
pub fn project_line(c: &Choices) -> String {
    let idea = c.idea.trim();
    let what = if idea.is_empty() { "Let's start this project.".into() } else { format!("Let's start: {idea}\n\n") };
    format!("{what}{}Follow \"Project rules.md\" in this project's context, and save it as the project's instructions.", if idea.is_empty() { " " } else { "" })
}

/// What the project is called: the name that was typed, else the first words of what it is.
pub fn project_name(c: &Choices) -> String {
    let typed = overlay_model::one_line(&c.project_name);
    if !typed.is_empty() { return cut(&typed, 100).trim_end().into(); }
    let mut name = String::new();
    for word in c.idea.split_whitespace() {
        if name.chars().count() + word.chars().count() > 40 { break; }
        if !name.is_empty() { name.push(' '); }
        name += word;
        if word.ends_with(['.', ',', ';', ':', '!', '?']) { break; }
    }
    let name = name.trim_end_matches(['.', ',', ';', ':', '!', '?']);
    let mut letters = name.chars();
    match letters.next() { Some(first) => first.to_uppercase().chain(letters).collect(), None => "New project".into() }
}

/// The link that opens a new Code chat with these words ready to send. Windows takes only short links, so the words must be few.
pub fn new_chat(folder: &str, words: &str) -> String {
    let folder = if folder.is_empty() { String::new() } else { format!("&folder={}", escaped(folder)) };
    format!("claude://code/new?q={}{folder}", escaped(words))
}
fn escaped(s: &str) -> String {
    let mut all = String::with_capacity(s.len() * 2);
    for b in s.bytes() { if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { all.push(b as char); } else { all += &format!("%{b:02X}"); } }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{choices::*, test_dir};
    use serde_json::json;
    fn c() -> Choices { Choices::new(Path::new("")) }
    fn ask(s: &str) -> String { json!({"type": "user", "message": {"role": "user", "content": s}}).to_string() }
    fn said(s: &str) -> String { json!({"type": "assistant", "message": {"content": [{"type": "text", "text": s}]}}).to_string() }

    #[test]
    fn walk_words() {
        let mut c = c();
        c.count = "75".into(); c.level = "Deep".into(); c.walk_extra = "only \"tiny\" ones".into(); c.is_remembering = false;
        let w = walk(&c);
        assert!(w.starts_with("GalleryWalk: ") && w.contains("at least 75") && w.contains("4 helper") && w.contains("tiny") && !w.contains("ideas.jsonl"));
        assert!(w.contains("- Visual: ") && w.contains("- Function: ") && !w.contains("- Motion: "));
        c.picked = STYLES.iter().map(|s| s.0.into()).collect(); c.is_remembering = true; c.walk_extra = "x".repeat(1500);
        assert!(walk(&c).contains("ideas.jsonl") && walk(&c).len() < crate::courier::MOST_PROMPT);
    }

    #[test]
    fn own_words() {
        assert_eq!(words("<wake a=\"1\"><message trigger=\"true\" from=\"human\" id=\"1\">it&#34;s <b> ok</message></wake>"), "it\"s <b> ok");
        assert_eq!(words("<wake a=\"1\"><message from=\"agent\">no</message><cited id=\"2\" author=\"user\"> &amp;lt; two </cited><message from=\"human\">three</message>"), "&lt; two\nthree");
        for own in ["<date-picker> does not open, fix it", "Caveat: it is slow", "make a <wake up> page", "<3 this", "<div class=\"a\">why is this red?</div>", "<relayed> x", "<ide_> x", "a & b &#0; &bogus;"] { assert_eq!(words(own), own); }
        for app in ["<command-name>/clear</command-name>", "<task-notification> x</task-notification>", "<ide_opened_file>a</ide_opened_file>", "<relay from=\"x\">y</relay>", "[Request interrupted by user]", "<system-reminder>a</system-reminder>"] { assert_eq!(words(app), "", "{app}"); }
        assert_eq!(words("fix it<system-reminder>no</system-reminder>"), "fix it");
        assert_eq!(words("a <system-reminder id=\"1\">no\nno</system-reminder>b<system-reminder>open"), "a b<system-reminder>open");
        assert_eq!((mended(r#"a\ud83d b\ud83d\ude00\\ud83d\ude00"#).as_str(), unescaped("&#x41;&gt;")), (r#"a\ufffd b\ud83d\ude00\\ud83d\ufffd"#, "A>".into()), "half an emoji goes, a whole one stays");
    }

    #[test]
    fn setup_words() {
        let dir = test_dir("setup"); let p = dir.to_str().unwrap();
        let none = setup(p, "Medium");
        assert!(none.contains("Make AGENTS.md") && none.contains("structure") && none.contains("Make CLAUDE.md") && none.contains("`@AGENTS.md`") && none.contains(p));
        for (size, most) in SIZES.iter().zip(["under 40", "under 100", "under 200"]) { let s = setup(p, size); assert!(s.contains(most) && s.contains("`@AGENTS.md`") && s.contains("easy to break")); }
        fs::write(dir.join("CLAUDE.md"), "mine").unwrap();
        assert!(setup(p, "Medium").contains("Make AGENTS.md") && setup(p, "Medium").contains("- CLAUDE.md is already there"));
        fs::remove_file(dir.join("CLAUDE.md")).unwrap(); fs::write(dir.join("AGENTS.md"), "mine").unwrap();
        assert!(setup(p, "Medium").contains("AGENTS.md is already there") && setup(p, "Medium").contains("Make CLAUDE.md"));
        fs::create_dir(dir.join(".claude")).unwrap(); fs::write(dir.join(".claude/CLAUDE.md"), "x").unwrap();
        assert_eq!(setup(p, "Medium"), "", "both, one of them inside");
        fs::remove_file(dir.join("AGENTS.md")).unwrap();
        assert!(setup(p, "Medium").contains("`@../AGENTS.md`"));
        assert!(go_on("T", true, &c()).contains("set up AGENTS.md") && !go_on("T", false, &c()).contains("AGENTS"));
    }

    #[test]
    fn handoff_file() {
        let dir = test_dir("handoff"); let p = dir.to_str().unwrap(); let hand = dir.join(HANDOFF);
        fs::write(&hand, "older, and longer").unwrap();
        save(p, "newer").unwrap();
        assert_eq!(fs::read_to_string(&hand).unwrap(), "newer");
        let kept: Vec<_> = fs::read_dir(dir.join(NOTES)).unwrap().flatten().collect();
        assert_eq!((kept.len(), fs::read_to_string(kept[0].path()).unwrap().as_str(), kept[0].file_name().len()), (1, "older, and longer", "2026-12-24 175235 HANDOFF.md".len()));
        let mut lock = fs::metadata(&hand).unwrap().permissions(); lock.set_readonly(true); fs::set_permissions(&hand, lock).unwrap();
        assert!(save(p, "n").is_err() && fs::read_to_string(&hand).unwrap() == "newer", "a read-only one is left");
        let gone = dir.join("gone");
        assert!(save(gone.to_str().unwrap(), "n").is_err() && !gone.exists(), "a folder that is gone is not made");
    }

    #[test]
    fn notes() {
        let dir = test_dir("notes"); let t = dir.join("t.jsonl"); let mut c = c();
        fs::write(&t, format!("{}\n{}", ask(&("b".repeat(799) + "\u{1F600} more")), said("built it, port 8080"))).unwrap();
        for size in SIZES { c.detail = size.into(); let n = note(&t, "T", &c, &[], "").unwrap(); assert!(n.contains("port 8080") && n.contains("bbb [cut]"), "{size}: a chat with one request keeps its answer"); }
        c.detail = "Medium".into();
        let lines = ["".into(), "{".into(), "null".into(), "[]".into(), r#"{"type":"user","message":null}"#.into(), r#"{"type":"user","message":{"content":[null,5,{"type":"text"}]}}"#.into(), r#"{"type":"user","n":1e999,"message":{"content":"x"}}"#.into(),
            ask("first"), said("one"), r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"SECRET=abc"}]},"toolUseResult":{"stdout":"SECRET=abc"}}"#.into(),
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"SECRET=abc"}}]}}"#.into(),
            ask("<project_claude_message session=\"s\" thread_id=\"t\">from another Claude</project_claude_message>"), ask("<ide_opened_file>a.cs</ide_opened_file>"), ask("<local-command-stdout>out</local-command-stdout>"), ask("<relay from=\"x\">relayed</relay>"),
            ask("<div class=\"a\">why is this red?</div>"), said("two"), r#"{"type":"user","message":{"content":"half \ud83d kept"}}"#.into(), r#"{"type":"user","isSidechain":true,"message":{"content":"a helper's"}}"#.into(),
            ask("thread"), r#"{"type":"assistant","message":{"content":[{"type":"text","text":"beside"},{"type":"tool_use","name":"mcp__x__post_message","input":{"text":"posted"}}]}}"#.into(), said("after"),
            r#"{"type":"user","isCompactSummary":true,"message":{"content":"the summary"}}"#.into(), ask("cut of"), r#"{"type":"user","message":{"content":"half"#.into()];
        fs::write(&t, lines.join("\r\n")).unwrap();
        let n = note(&t, "T", &c, &[FileUse { path: "C:\\a.txt".into(), is_made: true, ..Default::default() }], "SETUP").unwrap();
        assert!(n.contains("first") && n.contains("cut of") && !n.contains("SECRET") && n.contains("why is this red?") && n.contains("half \u{fffd} kept"));
        assert!(!n.contains("another Claude") && !n.contains("a.cs") && !n.contains("relayed") && !n.contains("**I asked:** out") && !n.contains("a helper's"));
        assert!(n.contains("**Claude answered:** posted") && !n.contains("beside") && !n.contains("after") && !n.contains("the summary") && n.contains("- C:\\a.txt (new)"));
        assert!(n.find("SETUP").unwrap() < n.find("How it started").unwrap());
        c.detail = "Long".into();
        assert!(note(&t, "T", &c, &[], "").unwrap().contains("the summary"));
        assert!(note(&dir.join("gone.jsonl"), "T", &c, &[], "").is_err());
        let picture = format!(r#"{{"type":"user","message":{{"content":[{{"type":"image","source":{{"data":"{}"}}}},{{"type":"text","text":"look"}}]}}}}"#, "A".repeat(200_000));
        let long: Vec<String> = (0..300).flat_map(|i| [ask(&format!("ask {i}")), said(&"z".repeat(200_000))]).chain([picture]).collect();
        fs::write(&t, long.join("\n")).unwrap();
        for (size, asks) in [("Short", 4), ("Medium", 11), ("Long", 61)] {
            c.detail = size.into();
            let clock = std::time::Instant::now();
            let n = note(&t, "T", &c, &[], "").unwrap();
            println!("60 MB chat, {size}: {} characters, {:?}", n.len(), clock.elapsed());
            assert!(n.len() < 200_000 && n.matches("**I asked:").count() == asks && n.contains("look"));
        }
    }

    #[test]
    fn project_words() {
        let mut c = c();
        for own in ["", "Do it my way."] {
            c.project_prompt = own.into();
            let start = if own.is_empty() { overlay_model::PROJECT_PROMPT } else { own };
            for github in GITHUBS.iter().chain(&[""]) {
                (c.github, c.idea) = (github.to_string(), " \n".into());
                let w = project(&c);
                assert!(w.starts_with(start) && !w.contains("What I want to make"), "{w}");
                assert_eq!(w == start, github.is_empty(), "nothing picked adds nothing");
                assert_eq!(w.contains("its own branch from main, with tests") && w.contains("make a repository"), ["Yes", "Ask me"].contains(github));
                assert_eq!((w.contains("Ask me if it goes on GitHub"), w.contains("No GitHub")), (*github == "Ask me", *github == "No"));
                c.idea = "a small web shop".into();
                assert!(project(&c).starts_with(start) && project(&c).contains("\n- What I want to make: a small web shop"), "added whatever the prompt says");
            }
        }
        (c.project_prompt, c.idea, c.github) = ("p".repeat(1500), "i".repeat(1500), "Ask me".into());
        assert!(project(&c).encode_utf16().count() < crate::courier::MOST_PROMPT);
        assert!(project_line(&c).starts_with("Let's start: iii"));
        let start = project_start(&c);
        assert!(start.starts_with(&project(&c)) && start.contains("as this project's instructions") && start.contains("`@AGENTS.md`") && start.encode_utf16().count() < crate::courier::MOST_PROMPT);
        c.idea.clear();
        assert_eq!(project_line(&c), "Let's start this project. Follow \"Project rules.md\" in this project's context, and save it as the project's instructions.");
        for words in ["its own thread", "TASKS.md", "Test each new feature"] { assert!(overlay_model::PROJECT_PROMPT.contains(words)); }
        assert!(overlay_model::PROJECT_PROMPT.encode_utf16().count() < 1500, "it fits in the box");
    }

    #[test]
    fn project_names() {
        let mut c = c();
        for (idea, name) in [("", "New project"), (" \n", "New project"), ("a candle shop, with a page for each one", "A candle shop"), ("a page that shows me every plant I have and when to water it", "A page that shows me every plant I have"), ("...", "New project"), ("\u{e9}cole", "\u{c9}cole")] { c.idea = idea.into(); assert_eq!(project_name(&c), name); }
        c.idea = "x".repeat(300);
        assert_eq!(project_name(&c), "New project");
        c.project_name = " My \n shop ".into();
        assert_eq!(project_name(&c), "My shop");
        c.project_name = "y".repeat(300);
        assert_eq!(project_name(&c).len(), 100);
    }

    #[test]
    fn ideas() {
        let dir = test_dir("ideas"); let p = dir.to_str().unwrap();
        fs::create_dir(dir.join(IDEAS)).unwrap();
        let long = format!("{{\"name\":\"{}\"}}", "q".repeat(3_000_000));
        fs::write(dir.join(IDEAS).join("ideas.jsonl"), ["", "{", "null", "5", "[1]", r#"{"name":5}"#, r#"{"name":"a","n":"7"}"#, r#"{"name":"b","n":1e40}"#, r#"{"name":"c","n":1e999}"#, r#"{"name":"d","n":3,"page":null}"#, r#"{"name":"e""#, &long, r#"{"walk":"w","name":"last","n":4}"#].join("\n")).unwrap();
        assert_eq!(past(p).iter().map(|i| format!("{}{}", i.name, i.number)).collect::<Vec<_>>(), ["a0", "b0", "d3", "last4"]);
        for odd in ["C:\\a|b", "", dir.join("gone").to_str().unwrap()] { assert!(past(odd).is_empty()); }
    }

    #[test]
    fn links() {
        let mut c = c();
        let title = "a".repeat(79) + "\u{1F600} end";
        assert!(go_on(&title, true, &c).contains(&format!("\"{} [cut]\"", "a".repeat(79))));
        for action in ACTIONS { c.action = action.into(); assert!(new_chat("C:\\Users\\someone\\Documents\\A project folder", &go_on(&"\u{e5}".repeat(200), true, &c)).len() < 2000); }
        assert_eq!(new_chat("C:\\a b", "x \"å\"&"), "claude://code/new?q=x%20%22%C3%A5%22%26&folder=C%3A%5Ca%20b");
        assert_eq!(new_chat("", "x"), "claude://code/new?q=x");
    }
}
