//! What earlier GalleryWalks took, out of the chats on this PC, to guess what the next one will take.
use crate::{disk::{dirs, files}, tally::{Tally, Words}};
use memchr::memmem::Finder;
use overlay_model::{json::{flag, str}, time::{self, Ms, MINUTE}};
use serde_json::Value;
use std::{collections::HashMap, fs::File, io::{BufRead, BufReader}, path::{Path, PathBuf}, time::SystemTime};

/// What a walk was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask { pub count: u32, /** quick, normal or deep. */ pub level: String, pub helpers: u32, /** With the ready-made page, for which Claude writes far less. */ pub is_ready_made: bool, /** Without drawings, which are most of what Claude writes. */ pub is_light: bool }

/// A walk that is over. `steps` are Claude's replies in it; the chat it was in is read again with each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Walk { pub ask: Ask, pub at: Ms, pub ms: Ms, pub steps: i64, /** Tokens and cost beside reading the chat again. */ pub own: i64, pub own_cost: f64, /** What it costs to read a million tokens again. */ pub again: f64, pub chat: i64 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guess { pub tokens: i64, pub cost: f64, pub minutes: f64 }

/// What was found, and how long the open chat is now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found { pub walks: Vec<Walk>, pub chat: Option<i64> }

#[derive(Default)]
pub struct Walks { seen: HashMap<PathBuf, ((u64, SystemTime), Vec<Walk>)> }

/// A stretch of a chat: from a walk's words to the end of Claude's turn, or the next thing the person asked.
struct Stretch { from: Ms, to: Option<Ms>, ask: Option<Ask>, has_link: bool }

/// Reads the number, level and helpers out of a walk's words.
fn ask_of(words: &str) -> Option<Ask> {
    let number = |after: &str| words.split(after).nth(1).map(|t| t.trim_start().bytes().take_while(u8::is_ascii_digit).take(4).fold(0, |n, b| n * 10 + (b - b'0') as u32));
    let count = number("GalleryWalk: brainstorm at least ").filter(|n| *n > 0)?;
    let level = words.split("- Level: ").nth(1)?.split('.').next()?.trim().to_string();
    Some(Ask { count, level, helpers: number(". Start ").or_else(|| number(" Start ")).unwrap_or(0), is_ready_made: words.contains("ready-made"), is_light: words.contains("- Look: Minimal") })
}

fn stretches(path: &Path) -> Vec<Stretch> {
    let Ok(file) = File::open(path) else { return vec![] };
    let (user, result, walk) = (Finder::new("\"type\":\"user\""), Finder::new("\"type\":\"tool_result\""), Finder::new("GalleryWalk"));
    let (reply, end, link) = (Finder::new("\"type\":\"assistant\""), Finder::new("\"stop_reason\":\"end_turn\""), Finder::new("link.txt"));
    let (mut from, mut line, mut all) = (BufReader::with_capacity(1 << 17, file), vec![], vec![] as Vec<Stretch>);
    loop {
        line.clear();
        if !from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) { break; }
        let is_going = all.last().is_some_and(|s| s.to.is_none());
        if user.find(&line).is_none() {
            // The turn ends, but one with helpers may only wait for them: that is over once the link is kept, too. What comes later is other work.
            if let Some(s) = all.last_mut().filter(|_| is_going && reply.find(&line).is_some()) {
                s.has_link |= link.find(&line).is_some();
                if end.find(&line).is_some() && (s.has_link || s.ask.as_ref().is_some_and(|a| a.helpers == 0)) {
                    s.to = serde_json::from_slice::<Value>(&line).ok().and_then(|r| time::parse(str(&r, "timestamp"))).map(|at| at + 2000);
                }
            }
            continue;
        }
        let has_walk = walk.find(&line).is_some();
        if result.find(&line).is_some() {
            // In a new chat the words are in a file, which Claude reads first.
            if has_walk { if let Some(s) = all.last_mut().filter(|s| s.to.is_none() && s.ask.is_none()) { s.ask = ask_of(&String::from_utf8_lossy(&line)); } }
            continue;
        }
        if !has_walk && !is_going { continue; }
        let Ok(row) = serde_json::from_slice::<Value>(&line) else { continue };
        if flag(&row, "isMeta") || flag(&row, "isCompactSummary") { continue; }
        let content = row.get("message").and_then(|m| m.get("content")).unwrap_or(&Value::Null);
        let text = match content { Value::String(s) => s.clone(), Value::Array(a) => a.iter().map(|p| str(p, "text")).collect(), _ => continue };
        if text.starts_with("<task-notification>") || text.trim().is_empty() { continue; }
        let Some(at) = time::parse(str(&row, "timestamp")) else { continue };
        if let Some(s) = all.last_mut().filter(|s| s.to.is_none()) { s.to = Some(at); }
        // The mod's words come with a line that says from where.
        let words = match text.split_once('\n') { Some((first, rest)) if first.starts_with("The ") && first.contains(" sent a message") => rest.trim_start(), _ => &text };
        if words.starts_with("GalleryWalk: brainstorm at least ") { all.push(Stretch { from: at, to: None, ask: ask_of(words), has_link: false }); }
        else if words.starts_with("Do the GalleryWalk described in ") { all.push(Stretch { from: at, to: None, ask: None, has_link: false }); }
    }
    all
}

impl Walks {
    fn read(path: &Path, now: Ms, words: &Words, buf: &mut Vec<u8>) -> Vec<Walk> {
        let found: Vec<Stretch> = stretches(path).into_iter().filter(|s| s.ask.is_some()).collect();
        if found.is_empty() { return vec![]; }
        let mut chat = Tally::default();
        if chat.follow(path, words, buf).is_err() { return vec![]; }
        let helpers: Vec<Tally> = files(&path.with_extension("").join("subagents"), "", ".jsonl").iter().filter_map(|f| { let mut t = Tally::default(); t.follow(&f.path, words, buf).ok().map(|_| t) }).collect();
        found.into_iter().filter_map(|s| {
            let is_in = |at: Ms| at >= s.from && s.to.is_none_or(|to| at < to);
            let mut mine: Vec<_> = chat.replies.iter().filter(|r| is_in(r.at) && r.sent > 0).collect();
            mine.sort_by_key(|r| r.at);
            let (first, last) = (mine.first()?, mine.last()?);
            // One that is still going, or was stopped at once, tells nothing.
            if s.to.is_none() && now - last.at < 10 * MINUTE || mine.len() < 2 { return None; }
            let again = chat.price(first).cost(0.0, 0.0, 0.0, 1e6, 0.0);
            let (steps, start) = (mine.len() as i64, first.sent);
            let theirs = || helpers.iter().flat_map(|t| &t.replies).filter(|r| is_in(r.at));
            let tokens: i64 = mine.iter().map(|r| r.tokens).sum::<i64>() + theirs().map(|r| r.tokens).sum::<i64>();
            let cost: f64 = mine.iter().map(|r| r.cost).sum::<f64>() + theirs().map(|r| r.cost).sum::<f64>();
            Some(Walk { ask: s.ask?, at: s.from, ms: last.at - s.from, steps, own: (tokens - steps * start).max(0), own_cost: (cost - steps as f64 * start as f64 * again / 1e6).max(0.0), again, chat: start })
        }).collect()
    }

    /// All walks in the chats of this PC. A file is read again only when it changed. Slow: not beside the buttons.
    pub fn find(&mut self, home: &Path, open: Option<&Path>, now: Ms) -> Found {
        let (words, mut buf, mut all) = (Words::default(), vec![], vec![]);
        let mut seen = HashMap::new();
        for f in dirs(&home.join(".claude").join("projects")).iter().flat_map(|p| files(p, "", ".jsonl")) {
            let looked = (f.len, f.stamp);
            let kept = self.seen.remove(&f.path).filter(|k| k.0 == looked);
            let walks = kept.map_or_else(|| Self::read(&f.path, now, &words, &mut buf), |k| k.1);
            all.extend(walks.iter().cloned());
            seen.insert(f.path.clone(), (looked, walks));
        }
        self.seen = seen;
        all.sort_by_key(|w| w.at);
        let chat = open.and_then(|p| { let mut t = Tally::default(); t.follow(p, &words, &mut buf).ok()?; t.replies.iter().filter(|r| r.sent > 0).max_by_key(|r| r.at).map(|r| r.tokens) });
        Found { walks: all, chat }
    }
}

fn middle(mut of: Vec<f64>) -> f64 { of.sort_by(f64::total_cmp); let n = of.len(); if n % 2 == 1 { of[n / 2] } else { (of[n / 2 - 1] + of[n / 2]) / 2.0 } }

impl Found {
    /// From the last walks that were like this one. None while there are none: better no guess than one out of thin air.
    /// `is_here`: it goes to the open chat, which is then read again with each reply.
    pub fn guess(&self, ask: &Ask, is_here: bool) -> Option<Guess> {
        let like = |rule: &dyn Fn(&Ask) -> bool| -> Vec<&Walk> { self.walks.iter().rev().filter(|w| w.ask.is_ready_made == ask.is_ready_made && rule(&w.ask)).take(5).collect() };
        // The same level, helpers and look, or else the same level and helpers, or at least both with helpers or both without.
        let mut found = like(&|a| a.level == ask.level && a.helpers == ask.helpers && a.is_light == ask.is_light);
        if found.is_empty() { found = like(&|a| a.level == ask.level && a.helpers == ask.helpers); }
        if found.is_empty() { found = like(&|a| (a.helpers > 0) == (ask.helpers > 0)); }
        if found.is_empty() { return None; }
        let (mut tokens, mut cost, mut minutes) = (vec![], vec![], vec![]);
        for w in found {
            // About half of the work is the same however many ideas there are: looking around, and making the page.
            let more = 0.5 + 0.5 * ask.count as f64 / w.ask.count as f64;
            let chat = (if is_here { self.chat } else { None }).unwrap_or(w.chat) * w.steps;
            tokens.push(chat as f64 + w.own as f64 * more);
            cost.push(chat as f64 * w.again / 1e6 + w.own_cost * more);
            minutes.push(w.ms as f64 / MINUTE as f64 * more);
        }
        Some(Guess { tokens: middle(tokens) as i64, cost: middle(cost), minutes: middle(minutes) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn user(at: &str, text: &str) -> String { serde_json::json!({ "type": "user", "timestamp": at, "message": { "role": "user", "content": text } }).to_string() }
    fn reply(at: &str, id: &str, again: i64, out: i64) -> String { serde_json::json!({ "type": "assistant", "timestamp": at, "message": { "id": id, "model": "claude-opus-5-6", "content": [], "usage": { "input_tokens": 0, "cache_creation_input_tokens": 0, "cache_read_input_tokens": again, "output_tokens": out } } }).to_string() }
    const WORDS: &str = "GalleryWalk: brainstorm at least 20 unique ideas for this.\n\n- Level: deep. Look at it. Start 4 helper agents that each\n- The page is ready-made";

    #[test]
    fn earlier_walks() {
        let home = std::env::temp_dir().join(format!("overlay-claude-walks-{}", std::process::id()));
        let dir = home.join(".claude/projects/shop");
        fs::create_dir_all(dir.join("a/subagents")).unwrap();
        let t = |m: u32| format!("2026-12-01T10:{m:02}:00.000Z");
        let rows = [user(&t(0), "Hello"), reply(&t(1), "m1", 900, 10), user(&t(2), &format!("The usage-button-feed plugin sent a message:\n{WORDS}")), reply(&t(3), "m2", 1000, 100), reply(&t(3), "m2", 1000, 200),
            user(&t(4), "<task-notification>done"), reply(&t(6), "m3", 1500, 300), user(&t(7), "GalleryWalk is nice"), reply(&t(8), "m4", 5000, 7), user(&t(9), WORDS), reply(&t(10), "m5", 1, 1)];
        fs::write(dir.join("a.jsonl"), rows.join("\n") + "\n").unwrap();
        fs::write(dir.join("a/subagents/h.jsonl"), [reply(&t(1), "h0", 5, 5), reply(&t(5), "h1", 100, 50)].join("\n") + "\n").unwrap();
        fs::write(dir.join("b.jsonl"), user(&t(0), "He said GalleryWalk: brainstorm at least 9 unique") + "\n").unwrap();
        let new = [user(&t(0), "Do the GalleryWalk described in gallery-walk/x/walk.md"), reply(&t(1), "n1", 50, 5), serde_json::json!({ "type": "user", "timestamp": t(1), "message": { "content": [{ "type": "tool_result", "content": WORDS.replace("20", "40") }] } }).to_string(), reply(&t(4), "n2", 50, 5)];
        fs::write(dir.join("c.jsonl"), new.join("\n") + "\n").unwrap();
        let now = time::parse(&t(50)).unwrap();
        let mut w = Walks::default();
        let f = w.find(&home, Some(&dir.join("a.jsonl")), now);
        assert_eq!(f.walks.len(), 2, "{:?}", f.walks);
        let ask = Ask { count: 20, level: "deep".into(), helpers: 4, is_ready_made: true, is_light: false };
        let a = f.walks.iter().find(|w| w.ask == ask).unwrap();
        // 1200 and 1800 of its own replies, less the chat of 1000 read twice, and 150 of a helper.
        assert_eq!((a.steps, a.chat, a.own, a.ms), (2, 1000, 1150, 4 * MINUTE));
        assert!((a.own_cost - (500.0 * 0.2 + 500.0 * 20.0 + 100.0 * 0.2 + 50.0 * 20.0)).abs() < 0.01, "{}", a.own_cost);
        assert_eq!(f.walks.iter().find(|w| w.ask.count == 40).unwrap().own, 10);
        assert_eq!(f.chat, Some(2), "the last reply");
        assert_eq!(w.find(&home, None, now).walks, f.walks, "from memory");
        // Other work that comes by itself after the walk's own turn is not a part of it, but what follows a wait for helpers is.
        let end = |at: String, id: &str, words: &str| reply(&at, id, 10, 10).replace("\"content\":[]", &format!("\"content\":\"{words}\",\"stop_reason\":\"end_turn\""));
        let waits = [user(&t(0), WORDS), reply(&t(1), "w1", 10, 10), end(t(2), "w2", "waiting"), user(&t(3), "<task-notification>x"), end(t(4), "w3", "kept in link.txt"), user(&t(9), "<task-notification>y"), reply(&t(10), "w4", 10, 10)];
        fs::write(dir.join("d.jsonl"), waits.join("\n") + "\n").unwrap();
        fs::write(dir.join("e.jsonl"), waits.join("\n").replace("Start 4", "No") + "\n").unwrap();
        assert_eq!(w.find(&home, None, now).walks.iter().filter(|w| w.chat == 10).map(|w| (w.ask.helpers, w.steps)).collect::<Vec<_>>(), [(4, 3), (0, 2)]);
        for f in ["d.jsonl", "e.jsonl"] { fs::remove_file(dir.join(f)).unwrap(); }
        let going = time::parse(&t(6)).unwrap();
        assert_eq!(Walks::default().find(&home, None, going).walks.len(), 1, "the one in c may still be going");
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn guesses() {
        let walk = |level: &str, helpers, count, own, is_ready_made| Walk { ask: Ask { count, level: level.into(), helpers, is_ready_made, is_light: false }, at: 0, ms: 4 * MINUTE, steps: 10, own, own_cost: own as f64, again: 200_000.0, chat: 1000 };
        let f = Found { walks: vec![walk("normal", 0, 50, 9_000_000, false), walk("normal", 0, 50, 1000, true), walk("normal", 0, 50, 3000, true), walk("normal", 0, 50, 2000, true)], chat: Some(500) };
        let ask = |level: &str, helpers, count| Ask { count, level: level.into(), helpers, is_ready_made: true, is_light: false };
        assert_eq!(f.guess(&ask("normal", 0, 50), true), Some(Guess { tokens: 7000, cost: 3000.0, minutes: 4.0 }), "never from the old kind of page");
        assert_eq!(f.guess(&ask("quick", 0, 100), false), Some(Guess { tokens: 13_000, cost: 5000.0, minutes: 6.0 }));
        assert_eq!(f.guess(&ask("deep", 4, 50), true), None, "helpers were never used");
        let mut light = walk("normal", 0, 50, 100, true);
        light.ask.is_light = true;
        let both = Found { walks: [f.walks.clone(), vec![light]].concat(), chat: None };
        let of = |is_light| both.guess(&Ask { is_light, ..ask("normal", 0, 50) }, false).unwrap().tokens;
        assert_eq!((of(true), of(false)), (10_100, 12_000), "by its own look");
        assert_eq!(f.guess(&Ask { is_light: true, ..ask("normal", 0, 50) }, true).unwrap().tokens, 7000, "or by any look, while there is none like it");
        assert_eq!(Found::default().guess(&ask("normal", 0, 50), true), None);
    }

    #[test]
    fn words_of_a_walk() {
        assert_eq!(ask_of(WORDS), Some(Ask { count: 20, level: "deep".into(), helpers: 4, is_ready_made: true, is_light: false }));
        assert_eq!(ask_of("GalleryWalk: brainstorm at least 5 unique\n- Level: quick. Keep it short, without helpers.\n"), Some(Ask { count: 5, level: "quick".into(), helpers: 0, is_ready_made: false, is_light: false }));
        assert!(ask_of(&format!("{WORDS}\n- Look: Minimal, without drawings.")).unwrap().is_light);
        assert_eq!(ask_of("GalleryWalk: brainstorm ten more ideas"), None);
    }
}
