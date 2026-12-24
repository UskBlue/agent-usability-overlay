//! The lists that PCs send each other: how one is made, cleaned and put together with others.
use crate::js;
use overlay_model::{json::{items, num, str}, time::{self, Ms}, Snapshot};
use serde_json::{json, Value};

/// The most a list may be, in bytes and in signs.
pub const MOST: usize = 1024 * 1024;

/// This PC's own chats and limits, as the other PCs get them: names, tokens, status and limits, never what is in a chat.
pub fn answer(shot: &Snapshot) -> String {
    let chats: Vec<Value> = shot.chats.iter().filter(|c| c.pc.is_none()).map(|c| json!({
        "id": c.id, "title": c.title, "project": c.project, "tokens": c.tokens, "windowTokens": c.window_tokens, "windowCost": c.window_cost.round_ties_even(), "totalTokens": c.total_tokens,
        "lastAt": c.last_at, "status": if c.is_waiting { "waiting" } else if c.is_busy { "busy" } else { "idle" } })).collect();
    let limits: Vec<Value> = shot.limits.iter().map(|l| json!({ "kind": l.kind, "percentUsed": l.percent, "resetsAt": l.resets_at.map(time::text) })).collect();
    js::write(&json!({ "chats": chats, "counts": "all", "limitsAt": shot.limits_at, "limits": limits }))
}

/// A list with only what lists are made of, and only numbers and dates that can be. The rest of the app counts and draws with them, and keeps
/// the limits, so one bad number from another PC could stop it, also after a restart.
pub fn clean(list: &Value) -> Value { clean_at(list, time::now()) }
pub(crate) fn clean_at(list: &Value, now: Ms) -> Value {
    let (now_ms, limits_at) = (now as f64, num(list, "limitsAt"));
    let is_known = limits_at > 0.0 && limits_at < now_ms + 600_000.0; // Later than now would win over every true reading.
    let chats: Vec<Value> = items(list, "chats").iter().take(300).map(|c| json!({
        "id": cut(str(c, "id"), 100), "title": cut(str(c, "title"), 300), "project": c.get("project").and_then(Value::as_str).map(|p| cut(p, 300)), "status": str(c, "status"),
        "tokens": within(num(c, "tokens"), 1e12), "windowTokens": within(num(c, "windowTokens"), 1e12), "windowCost": within(num(c, "windowCost"), 1e14), "totalTokens": within(num(c, "totalTokens"), 1e12),
        "lastAt": within(num(c, "lastAt"), now_ms) })).collect();
    let limits: Vec<Value> = items(list, "limits").iter().take(if is_known { 10 } else { 0 }).map(|l| json!({
        "kind": cut(str(l, "kind"), 40), "percentUsed": within(num(l, "percentUsed"), 1000.0),
        "resetsAt": Some(str(l, "resetsAt")).filter(|s| time::parse(s).is_some_and(|d| (d - now).abs() < 400 * time::DAY)) })).collect();
    json!({ "pc": str(list, "pc"), "at": num(list, "at"), "chats": chats, "counts": cut(str(list, "counts"), 10), "limitsAt": if is_known { limits_at } else { 0.0 }, "limits": limits })
}

/// The start of a text, counted as .NET does.
pub(crate) fn cut(s: &str, most: usize) -> &str {
    let mut n = 0;
    for (at, c) in s.char_indices() { n += c.len_utf16(); if n > most { return &s[..at]; } }
    s
}
fn within(n: f64, most: f64) -> f64 { if n > 0.0 { n.min(most) } else { 0.0 } }

/// Names are the same whatever their capitals.
pub(crate) fn fold(s: &str) -> String { s.chars().map(|c| { let mut up = c.to_uppercase(); match (up.next(), up.next()) { (Some(u), None) => u, _ => c } }).collect() }

/// A PC that is connected in two ways counts once, with its newest list. Those from Tailscale are cleaned here too.
/// Lists from PCs that no longer answer go last: a chat that is in two lists is taken from the first.
pub fn merge(all: &[Value]) -> Vec<Value> { merge_at(all, time::now()) }
pub(crate) fn merge_at(all: &[Value], now: Ms) -> Vec<Value> {
    let mut groups: Vec<(String, &str, &Value)> = Vec::new();
    for list in all {
        let (name, key) = (str(list, "pc"), fold(str(list, "pc")));
        match groups.iter_mut().find(|g| g.0 == key) {
            None => groups.push((key, name, list)),
            Some(g) => if num(list, "at") > num(g.2, "at") { g.2 = list; }
        }
    }
    let mut done: Vec<Value> = groups.into_iter().map(|(_, name, list)| {
        let mut list = clean_at(list, now);
        list["pc"] = name.into(); // The two ways can write it differently, and it must not change back and forth.
        list
    }).collect();
    done.sort_by_key(|l| now as f64 - num(l, "at") >= 60_000.0);
    done
}
