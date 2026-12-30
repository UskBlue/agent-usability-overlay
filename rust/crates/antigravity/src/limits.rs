//! The limits from `agy usage --json`. Google documents the command but not the form of its answer, so all that looks odd is passed over.
use overlay_model::{json, one_line, time::{self, Ms, DAY, HOUR, MINUTE}, Limit};
use serde_json::Value;

/// One limit of one group of models, such as "Gemini Models".
#[derive(Debug, Clone, PartialEq)]
pub struct GroupLimit { pub group: String, pub limit: Limit }

/// How long a window is, from any way to say it: 5h, FIVE_HOUR, "5-hour limit", PT5H, 18000s, weekly, 7d.
fn length(said: &str) -> Option<Ms> {
    const NUMBERS: [&str; 7] = ["one", "two", "three", "four", "five", "six", "seven"];
    let said = said.to_lowercase();
    let mut words: Vec<String> = Vec::new();
    let kind = |c: char| if c.is_ascii_digit() || c == '.' { 1 } else if c.is_alphabetic() { 2 } else { 0 };
    let mut last = 0;
    for c in said.chars() {
        let k = kind(c);
        if k != 0 { if k == last { words.last_mut().unwrap().push(c) } else { words.push(c.into()) } }
        last = k;
    }
    let mut number: Option<f64> = None;
    for word in &words {
        let mut word = word.as_str();
        if let Ok(n) = word.parse() { number = Some(n); continue; }
        if let Some(i) = NUMBERS.iter().position(|n| word.starts_with(n)) { number = Some(i as f64 + 1.0); word = &word[NUMBERS[i].len()..]; if word.is_empty() { continue; } }
        let unit = match word {
            "weekly" => return Some(7 * DAY), "daily" => return Some(DAY), "hourly" if number.is_none() => return Some(HOUR), "monthly" => return Some(30 * DAY),
            "s" | "sec" | "secs" | "second" | "seconds" => 1000, "m" | "min" | "mins" | "minute" | "minutes" => MINUTE,
            "h" | "hr" | "hrs" | "hour" | "hours" | "hourly" => HOUR, "d" | "day" | "days" => DAY, "w" | "week" | "weeks" => 7 * DAY,
            _ => { number = None; continue; }
        };
        match number { Some(n) => return Some((n * unit as f64) as Ms), None if matches!(word, "week" | "day" | "hour") => return Some(unit), None => {} }
    }
    None
}

/// All limits in an answer, group by group. None when it is not an answer about limits at all.
pub fn groups(answer: &Value) -> Option<Vec<GroupLimit>> {
    let mut all = Vec::new();
    for group in answer.get("command")?.get("data")?.get("groups")?.as_array()? {
        for bucket in json::items(group, "buckets") {
            let name = one_line(json::str(bucket, "name"));
            // 1970 stands for a limit that was not used yet.
            let resets_at = time::parse(json::str(bucket, "reset_time")).filter(|r| *r > DAY);
            let Some(left) = bucket.get("remaining_fraction").and_then(Value::as_f64).filter(|f| (0.0..=1.0).contains(f)) else { continue };
            let window = [json::str(bucket, "window"), json::str(bucket, "id"), &name].into_iter().find_map(length);
            let kind = match window { Some(w) if w == 5 * HOUR => "five_hour".to_string(), Some(w) if w == 7 * DAY => "seven_day".to_string(), Some(_) if !name.is_empty() => name, _ => continue };
            all.push(GroupLimit { group: one_line(json::str(group, "name")), limit: Limit { kind, percent: ((1.0 - left) * 10_000.0).round() / 100.0, resets_at } });
        }
    }
    Some(all)
}

/// The fullest group stands for each kind. The others stay behind them, with the group in their name.
pub fn shown(all: &[GroupLimit]) -> Vec<Limit> {
    let mut main: Vec<&GroupLimit> = Vec::new();
    for g in all {
        match main.iter_mut().find(|m| m.limit.kind == g.limit.kind) { Some(m) => if g.limit.percent > m.limit.percent { *m = g }, None => main.push(g) }
    }
    main.sort_by_key(|g| match g.limit.kind.as_str() { "five_hour" => 0, "seven_day" => 1, _ => 2 });
    let rest = all.iter().filter(|g| !main.iter().any(|m| std::ptr::eq(*m, *g))).map(|g| {
        let kind = match g.limit.kind.as_str() { "five_hour" => "5-hour", "seven_day" => "Weekly", k => k };
        Limit { kind: if g.group.is_empty() { format!("{kind}, others") } else { format!("{kind}, {}", g.group) }, ..g.limit.clone() }
    });
    main.iter().map(|g| g.limit.clone()).chain(rest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn windows() {
        for s in ["5h", "5-hour", "5_HOURS", "five_hour", "FIVE_HOUR", "fiveHour", "WINDOW_FIVE_HOURS", "PT5H", "18000s", "300m", "300 minutes", "gemini-5h", "Five Hour Limit Remaining", "rolling_5h", "5hr", "5-hourly", "5.0h"] { assert_eq!(length(s), Some(5 * HOUR), "{s}"); }
        for s in ["weekly", "WEEKLY", "Weekly Limit Remaining", "7d", "seven_day", "P7D", "P1W", "168h", "week", "gemini-weekly"] { assert_eq!(length(s), Some(7 * DAY), "{s}"); }
        assert_eq!([length("daily"), length("2.5-hour"), length(""), length("gemini-3-pro"), length("5"), length("session")], [Some(DAY), Some(5 * HOUR / 2), None, None, None, None]);
    }
    #[test]
    fn reads() {
        let answer = json!({ "conversation_id": "", "num_turns": 0, "command": { "name": "usage", "data": { "description": "x", "groups": [
            { "name": "Gemini Models", "description": "x", "buckets": [
                { "id": "gemini-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 0.93, "reset_time": "2026-12-31T17:32:50Z" },
                { "id": "gemini-x", "name": "Five Hour Limit Remaining", "window": "ROLLING", "remaining_fraction": 0.5, "reset_time": "2026-12-24T17:32:50Z" }] },
            { "name": "Claude and GPT models", "buckets": [
                { "window": "weekly", "remaining_fraction": 0, "reset_time": "2026-12-30T17:32:50Z" }, { "window": "5h", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z" },
                { "window": "5h", "reset_time": "2026-12-30T17:32:50Z" }, { "window": "weekly", "remaining_fraction": "x" }, { "window": "weekly", "remaining_fraction": 7 }, 3] }, null] } } });
        let limits: Vec<_> = shown(&groups(&answer).unwrap()).into_iter().map(|l| (l.kind, l.percent, l.resets_at.is_some())).collect();
        assert_eq!(limits, [("five_hour".into(), 50.0, true), ("seven_day".into(), 100.0, true), ("Weekly, Gemini Models".into(), 7.0, true), ("5-hour, Claude and GPT models".into(), 0.0, false)]);
        for odd in [json!(null), json!([]), json!({}), json!({ "status": "ERROR", "error": "Please sign in" }), json!({ "command": { "data": { "groups": "x" } } })] { assert_eq!(groups(&odd), None); }
        assert_eq!(groups(&json!({ "command": { "data": { "groups": [{ "buckets": {} }] } } })), Some(vec![]));
    }
}
