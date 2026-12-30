use crate::{time::{self, Ms}, App};
use std::{collections::{HashMap, HashSet}, path::PathBuf};

/// `kind`: five_hour, seven_day, spend_limit, or a name of the app's own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limit { pub kind: String, pub percent: f64, pub resets_at: Option<Ms> }

#[derive(Debug, Clone, Default)]
pub struct Chat {
    pub app: App,
    pub id: String,
    pub title: String,
    /// #RRGGBB
    pub color: String,
    /// Tokens in the last 24 hours, in the current 5-hour window, and since the chat began.
    pub tokens: i64,
    pub window_tokens: i64,
    pub total_tokens: i64,
    /// What the tokens in the current 5-hour window weigh for the limit: see Price.
    pub window_cost: f64,
    /// The same since the week began, only for an app without a 5-hour limit.
    pub week_cost: f64, pub week_tokens: i64,
    /// Estimated percent of the 5-hour limit; None while that is not known.
    pub percent: Option<i32>,
    pub is_open: bool,
    pub is_waiting: bool,
    pub is_busy: bool,
    pub last_at: Ms,
    /// The app's own id for the chat, which its links take.
    pub app_id: Option<String>,
    /// The other PC the chat is on; None for this one.
    pub pc: Option<String>,
    /// The chat's project folder and saved file; None on another PC.
    pub folder: Option<String>,
    pub saved_at: Option<PathBuf>,
    /// The name of the project it is in: "" for none, None when an older version on another PC does not tell.
    pub project: Option<String>,
    /// What tells two projects with one name apart.
    pub project_id: Option<String>,
    /// While a usage mod that takes prompts runs in it, and whether that mod is new enough for the person's own buttons.
    pub can_take_prompts: bool,
    pub can_take_own: bool,
    /// While what runs in it can stop it at its max.
    pub can_stop: bool,
    /// Chats of its agents that the app counts as chats of their own: they stop with it.
    pub helpers: Vec<String>,
    pub doing: Vec<String>,
    /// What Claude told of the chat's to-do list, and when.
    pub said: Vec<(Ms, crate::todo::Said)>,
}

/// A file chats made or changed in the last 24 hours. `chats` are ids.
#[derive(Debug, Clone, Default)]
pub struct FileUse { pub path: String, pub at: Ms, pub is_made: bool, pub chats: Vec<String> }

/// The chats of one project on one PC, as a row of the usage list.
#[derive(Debug, Clone, Default)]
pub struct Project { pub key: String, pub name: String, pub pc: Option<String>, pub percent: Option<i32>, pub chats: Vec<Chat> }
impl Project {
    pub fn tokens(&self) -> i64 { self.chats.iter().map(|c| c.tokens).sum() }
    pub fn window_tokens(&self) -> i64 { self.chats.iter().map(|c| c.window_tokens).sum() }
    pub fn total_tokens(&self) -> i64 { self.chats.iter().map(|c| c.total_tokens).sum() }
    pub fn window_cost(&self) -> f64 { self.chats.iter().map(|c| c.window_cost).sum() }
    pub fn waiting(&self) -> usize { self.chats.iter().filter(|c| c.is_waiting).count() }
    pub fn busy(&self) -> usize { self.chats.iter().filter(|c| c.is_busy && !c.is_waiting).count() }
    pub fn is_open(&self) -> bool { self.chats.iter().any(|c| c.is_open) }
}

/// When the 5-hour limit runs out at the present pace.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum FullAt { #[default] Unknown, Lasts, At(Ms) }

/// Why an app has no limits to show, when the overlay asks another program for them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LimitsNeed { #[default] None, /** The first answer is on its way. */ Wait, /** The program is not on this PC. */ Program, /** It gave no answer: nobody is signed in, or it is too old. */ Answer }

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub app: App,
    pub limits: Vec<Limit>,
    pub limits_at: Ms,
    /// Nothing is known yet: the first read is still going.
    pub is_reading: bool,
    pub chats: Vec<Chat>,
    pub files: Vec<FileUse>,
    /// PCs with an older version, which leaves out most tokens.
    pub old_pcs: HashSet<String>,
    /// When each other PC last wrote its list.
    pub pcs: HashMap<String, Ms>,
    pub full_at: FullAt,
    /// What all chats together weigh since the week began, only for an app without a 5-hour limit.
    pub week_cost: f64,
    /// Every chat the app has a record of, used lately or not. last_at is when it was last looked at.
    pub known: Vec<Chat>,
    /// The app tells of its chats only through a plugin of the overlay, and that is not there yet.
    pub needs_plugin: bool,
    pub limits_need: LimitsNeed,
    /// Chats that are not known here used a part of the main limit, so what share of it a chat has used can't be told until it resets.
    pub is_partial: bool,
    shown: Option<Chat>,
}

impl Snapshot {
    pub fn five(&self) -> Option<&Limit> { self.limits.iter().find(|l| l.kind == "five_hour") }
    /// The limit a max counts from: the 5-hour one, or for Antigravity the weekly one where the account has no other.
    pub fn main_limit(&self) -> Option<&Limit> { self.five().or_else(|| self.limits.iter().find(|l| l.kind == "seven_day" && self.app == App::Antigravity)) }
    /// How much of that limit these chats have used, in percent. An estimate, as the one shown for each chat, but not rounded.
    pub fn share<'a>(&self, chats: impl Iterator<Item = &'a Chat>, now: Ms) -> Option<f64> {
        let limit = self.main_limit().filter(|_| !self.is_partial)?;
        if limit.resets_at.is_some_and(|r| r <= now) { return Some(0.0); }
        let is_five = limit.kind == "five_hour";
        let (mine, all): (f64, f64) = if is_five { (chats.map(|c| c.window_cost).sum(), self.chats.iter().map(|c| c.window_cost).sum()) } else { (chats.map(|c| c.week_cost).sum(), self.week_cost) };
        Some(if all <= 0.0 { 0.0 } else { limit.percent * mine / all })
    }
    /// The tokens these chats have used since that limit last reset.
    pub fn spent<'a>(&self, chats: impl Iterator<Item = &'a Chat>, now: Ms) -> i64 {
        let Some(limit) = self.main_limit() else { return 0 };
        if limit.resets_at.is_some_and(|r| r <= now) { return 0; }
        let is_five = limit.kind == "five_hour";
        chats.map(|c| if is_five { c.window_tokens } else { c.week_tokens }).sum()
    }
    /// The chat the buttons are about: the one on screen, or else the last one that was.
    pub fn open(&self) -> Option<&Chat> { self.chats.iter().find(|c| c.is_open).or(self.shown.as_ref()).or_else(|| self.chats.iter().find(|c| c.pc.is_none())) }

    /// Marks the chat on screen by the names the window shows, the window's own name first. Returns its id, or the last one if none is on
    /// screen. `names` is None when the window could not be read. Of chats with one name, it is the one last looked at.
    pub fn show(&mut self, names: Option<&[String]>, last_id: &str) -> String {
        let mut last = last_id.to_string();
        if let Some(names) = names {
            let on = names.iter().find_map(|n| self.known.iter().filter(|c| c.title == *n).fold(None::<&Chat>, |best, c| if best.is_some_and(|b| b.last_at >= c.last_at) { best } else { Some(c) })).map(|c| c.id.clone());
            for c in &mut self.chats { c.is_open = c.pc.is_none() && on.as_deref() == Some(&c.id); }
            if let Some(id) = on { last = id; }
            self.shown = self.chats.iter().find(|c| c.pc.is_none() && c.id == last).cloned();
            if self.shown.is_none() {
                let percent = self.five().map(|_| 0);
                self.shown = self.known.iter().find(|c| c.id == last).map(|q| Chat { app: q.app, id: q.id.clone(), title: q.title.clone(), color: "#8A8A8A".into(), percent, ..Default::default() });
            }
        }
        self.sort();
        last
    }

    /// Stable: this PC first, then waiting, on screen, and the most used.
    pub fn sort(&mut self) {
        self.chats.sort_by(|a, b| a.pc.as_deref().unwrap_or("").cmp(b.pc.as_deref().unwrap_or("")).then(b.is_waiting.cmp(&a.is_waiting)).then(b.is_open.cmp(&a.is_open))
            .then(b.window_cost.total_cmp(&a.window_cost)).then(b.window_tokens.cmp(&a.window_tokens)).then(b.tokens.cmp(&a.tokens)));
    }

    /// The chats by project, this PC's first. In each PC, one with a chat that waits or is on screen goes first, then the most used.
    pub fn projects(&self) -> Vec<Project> {
        let total: f64 = self.chats.iter().map(|c| c.window_cost).sum();
        // From the cost, not the chats' own percents: those are rounded, and many small ones would add up to nothing.
        let five = self.five().filter(|_| self.chats.iter().any(|c| c.percent.is_some())).map(|l| l.percent);
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut all: Vec<Project> = Vec::new();
        for c in &self.chats {
            let key = format!("{}|{}", c.pc.as_deref().unwrap_or(""), match &c.project { None => "?", Some(p) => c.project_id.as_deref().unwrap_or(p) });
            let i = *at.entry(key.to_lowercase()).or_insert_with(|| {
                all.push(Project { key, pc: c.pc.clone(), name: match c.project.as_deref() { None => "Chats".into(), Some("") => "No project".into(), Some(p) => p.into() }, ..Default::default() });
                all.len() - 1
            });
            all[i].chats.push(c.clone());
        }
        for p in &mut all { p.percent = five.map(|f| if total == 0.0 { 0 } else { (f * p.window_cost() / total).round_ties_even() as i32 }); }
        all.sort_by(|a, b| a.pc.as_deref().unwrap_or("").cmp(b.pc.as_deref().unwrap_or("")).then((b.waiting() > 0).cmp(&(a.waiting() > 0))).then(b.is_open().cmp(&a.is_open()))
            .then(b.window_cost().total_cmp(&a.window_cost())).then(b.window_tokens().cmp(&a.window_tokens())).then(b.tokens().cmp(&a.tokens())));
        all
    }
    pub fn waiting(&self) -> usize { self.chats.iter().filter(|c| c.is_waiting && c.pc.is_none()).count() }
    pub fn is_busy(&self) -> bool { self.chats.iter().any(|c| c.is_busy && c.pc.is_none()) }
    /// True for the first minute after the 5-hour limit starts over.
    pub fn is_fresh(&self) -> bool { self.five().and_then(|l| l.resets_at).is_some_and(|r| (0..time::MINUTE).contains(&(time::now() - r))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chat(id: &str, pc: Option<&str>, project: Option<&str>, n: i64) -> Chat { Chat { id: id.into(), title: id.into(), pc: pc.map(Into::into), project: project.map(Into::into), window_tokens: n, window_cost: n as f64, percent: Some(0), ..Default::default() } }
    #[test]
    fn projects() {
        let mut s = Snapshot { limits: vec![Limit { kind: "five_hour".into(), percent: 40.0, resets_at: None }], ..Default::default() };
        for i in 0..100 { s.chats.push(chat(&i.to_string(), None, Some("P"), 5)); }
        assert_eq!(s.projects()[0].percent, Some(40), "a hundred chats of 0.4% each make 40%");
        s.chats = vec![chat("3", Some("C"), None, 9), chat("2", Some("B"), Some("Site"), 9), chat("1", None, Some("Site"), 1)];
        assert_eq!(s.projects().iter().map(|p| format!("{}:{}", p.pc.as_deref().unwrap_or(""), p.name)).collect::<Vec<_>>().join(","), ":Site,B:Site,C:Chats");
        assert!(Snapshot::default().projects().is_empty());
    }
    #[test]
    fn on_screen() {
        let mut s = Snapshot { chats: vec![chat("a", None, None, 5), chat("b", None, None, 1)], ..Default::default() };
        s.known = vec![Chat { last_at: 1, ..chat("b", None, None, 0) }, Chat { id: "old".into(), title: "b".into(), ..Default::default() }, Chat { id: "q".into(), title: "quiet".into(), ..Default::default() }];
        assert_eq!(s.show(Some(&["else".into(), "b".into()]), ""), "b");
        assert_eq!(s.open().unwrap().id, "b");
        assert_eq!(s.show(None, "b"), "b");
        assert_eq!(s.show(Some(&["quiet".into()]), "b"), "q");
        assert_eq!((s.open().unwrap().id.as_str(), s.chats[0].id.as_str()), ("q", "a"));
        assert_eq!([crate::tokens(999), crate::tokens(12_500), crate::tokens(1_250_000)].join(" "), "999 12k 1.3M");
    }
}
