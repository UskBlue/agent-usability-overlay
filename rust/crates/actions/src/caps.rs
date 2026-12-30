//! Keeps the maxes the person set, and tells the apps which chats have to stop. Claude's mod and Antigravity's hook read that file.
use crate::{local::Local, paths::{self, read_text, Paths}, settings};
use overlay_model::{json::{items, num, str}, stops, App, Cap, Chat, Snapshot, Stop, time::Ms};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

pub struct Caps { pub all: Vec<Cap>, pub stops: Vec<Stop>, file: PathBuf, told: PathBuf, is_told: bool }

/// Where the app's side looks. Antigravity's hook is this program itself, so it knows this folder.
pub fn stops_file(paths: &Paths, app: App) -> PathBuf { match app { App::Claude => paths.home.join(".claude").join("usage-button").join("stops.json"), App::Antigravity => paths.data.join("antigravity-stops.json") } }

pub fn read_stops(file: &Path) -> Vec<Stop> {
    let map: Value = read_text(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    items(&map, "stops").iter().map(|s| Stop { chat: str(s, "chat").into(), until: num(s, "until") as Ms, is_project: str(s, "what") == "project", max: num(s, "max") as u8, tokens: num(s, "tokens") as i64, limit: str(s, "limit").into(), helpers: items(s, "helpers").iter().filter_map(|h| Some(h.as_str()?.to_string())).collect() }).filter(|s| !s.chat.is_empty()).collect()
}

/// What the person reads in a chat that is stopped.
pub fn words(s: &Stop, at: &str) -> String {
    format!("This {} has used its max of {}, so it is stopped until {at}. To go on now, raise the max or turn it off in the overlay's Usage menu.", if s.is_project { "project" } else { "chat" }, s.amount())
}

/// What Antigravity's hook says before each call of a model: nothing, or that the chat ends here. At the end of a turn: that it may end. It has the form of a `PreInvocationHookResult`.
pub fn hook(asked: &str, all: &[Stop], now: Ms) -> String {
    let v = serde_json::from_str::<Value>(asked).unwrap_or_default();
    let chat = if matches!(str(&v, "hookEventName"), "" | "PreInvocation") { str(&v, "conversationId") } else { "" };
    // This event has to have a decision in its answer. Only "continue" would keep the chat going.
    if str(&v, "hookEventName") == "Stop" { return json!({ "decision": "stop" }).to_string(); }
    match all.iter().find(|s| s.until > now && !chat.is_empty() && (s.chat == chat || s.helpers.iter().any(|h| h == chat))) {
        None => "{}".into(),
        Some(s) => json!({ "injectSteps": [{ "errorMessage": { "userMessage": words(s, &clock(s.until)) } }], "terminationBehavior": "terminate" }).to_string(),
    }
}
/// 14:06, with the day in front when that is not today.
pub fn clock(at: Ms) -> String {
    let (then, today) = (Local::of(at), Local::now());
    let hour = then.stamp()[11..16].replace('.', ":");
    if then.day() == today.day() { hour } else { format!("{} {hour}", then.day()) }
}

impl Caps {
    pub fn new(paths: &Paths, app: App) -> Caps {
        let file = if app == App::Claude { paths.caps() } else { paths.data.join("antigravity-caps.json") };
        let map = settings::read(&file).map_or(Value::Null, Value::Object);
        let all = items(&map, "caps").iter().map(|c| Cap { is_project: str(c, "what") == "project", id: str(c, "id").into(), name: str(c, "name").into(), max: num(c, "max") as u8, tokens: num(c, "tokens") as i64 }).filter(|c| !c.id.is_empty() && c.max <= 100 && c.tokens >= 0 && c.is_set()).collect();
        let told = stops_file(paths, app);
        Caps { all, stops: read_stops(&told), file, told, is_told: false }
    }
    /// One without an amount takes it off. False when it could not be kept.
    pub fn set(&mut self, cap: Cap) -> bool {
        self.all.retain(|c| (c.is_project, &c.id) != (cap.is_project, &cap.id));
        if cap.is_set() { self.all.push(Cap { max: cap.max.min(100), ..cap }); }
        settings::write(&self.file, &json!({ "caps": self.all.iter().map(|c| json!({ "what": if c.is_project { "project" } else { "chat" }, "id": c.id, "name": c.name, "max": c.max, "tokens": c.tokens })).collect::<Vec<_>>() }))
    }
    /// After each read and each change. Writes only what is new; what could not be written is tried again the next time.
    pub fn look(&mut self, shot: &Snapshot, now: Ms) {
        if shot.is_reading { return; }
        let new = stops(shot, &self.all, &self.stops, now);
        if new == self.stops && self.is_told { return; }
        self.is_told = if new.is_empty() && !self.told.exists() { true } else { self.tell(&new).is_ok() };
        self.stops = new;
    }
    fn tell(&self, all: &[Stop]) -> std::io::Result<()> {
        if let Some(dir) = self.told.parent() { fs::create_dir_all(dir)?; }
        let rows: Vec<Value> = all.iter().map(|s| json!({ "chat": s.chat, "until": s.until, "what": if s.is_project { "project" } else { "chat" }, "max": s.max, "tokens": s.tokens, "limit": s.limit, "amount": s.amount(), "helpers": s.helpers })).collect();
        paths::write(&self.told, json!({ "stops": rows }).to_string().as_bytes())
    }
    pub fn stop_of(&self, c: &Chat, now: Ms) -> Option<&Stop> { self.stops.iter().find(|s| s.chat == c.id && s.until > now) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use overlay_model::Limit;
    #[test]
    fn what_the_hook_says() {
        let all = [Stop { chat: "a".into(), until: 5000, is_project: true, max: 25, tokens: 0, limit: "weekly".into(), helpers: vec!["h".into()] }];
        let of = |chat: &str, now| hook(&json!({ "conversationId": chat, "invocationNum": 3 }).to_string(), &all, now);
        for chat in ["a", "h"] {
            let v: Value = serde_json::from_str(&of(chat, 1000)).unwrap();
            assert_eq!(v["terminationBehavior"], "terminate");
            assert!(v["injectSteps"][0]["errorMessage"]["userMessage"].as_str().unwrap().contains("25% of the weekly limit"));
        }
        assert_eq!([of("b", 1000), of("a", 5000), hook("", &all, 1000), hook("{}", &all, 1000)], ["{}", "{}", "{}", "{}"], "anything else goes on");
        assert_eq!(hook(&json!({ "conversationId": "a", "hookEventName": "Stop" }).to_string(), &all, 1000), r#"{"decision":"stop"}"#, "only a call of a model can be stopped");
    }
    #[test]
    fn kept_and_told() {
        let dir = test_dir("caps");
        let paths = Paths::below(&dir);
        fs::create_dir_all(&paths.data).unwrap();
        let cap = |max| Cap { is_project: false, id: "a".into(), name: "Shop".into(), max, tokens: 0 };
        let mut shot = Snapshot::default();
        shot.limits.push(Limit { kind: "five_hour".into(), percent: 40.0, resets_at: Some(5000) });
        shot.chats.push(Chat { id: "a".into(), window_cost: 1.0, ..Default::default() });
        for app in [App::Claude, App::Antigravity] {
            let mut c = Caps::new(&paths, app);
            c.look(&shot, 1000);
            assert!(!stops_file(&paths, app).exists(), "nothing is written while no max is set");
            assert!(c.set(cap(25)));
            c.look(&shot, 1000);
            assert_eq!(read_stops(&stops_file(&paths, app)), c.stops);
            let mut again = Caps::new(&paths, app);
            assert_eq!((&again.all, &again.stops, again.stops.len()), (&c.all, &c.stops, 1), "all of it is there after a restart");
            again.set(cap(0));
            again.look(&shot, 1000);
            again.set(Cap { tokens: 700_000, ..cap(0) });
            assert_eq!(Caps::new(&paths, app).all[0].tokens, 700_000);
            again.set(cap(0));
            assert!(read_stops(&stops_file(&paths, app)).is_empty() && Caps::new(&paths, app).all.is_empty());
        }
        let _ = fs::remove_dir_all(dir);
    }
}
