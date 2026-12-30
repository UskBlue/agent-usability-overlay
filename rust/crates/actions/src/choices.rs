//! What the person picked in the menus, kept between runs.
use crate::{settings, Keys};
use overlay_model::json::{items, str};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const COUNTS: [&str; 5] = ["10", "25", "50", "75", "100"];
pub const LEVELS: [&str; 3] = ["Quick", "Normal", "Deep"];
/// What the ideas are about, and how that is put to Claude.
pub const STYLES: [(&str, &str); 10] = [
    ("Visual", "how it looks: colors, shapes, icons, type"),
    ("Function", "new things it can do"),
    ("Optimization", "making it faster, lighter and cheaper to run"),
    ("Layout", "where things sit, and what is seen first"),
    ("Ease of use", "fewer clicks, clearer words, easier to learn"),
    ("Automation", "things it could do by itself"),
    ("Motion", "animation, transitions and feedback when something happens"),
    ("Reliability", "fewer errors, and safer when something goes wrong"),
    ("Connections", "working together with other apps, files and devices"),
    ("Cleanup", "what to simplify, merge or take away"),
];
/// How the gallery looks at first.
pub const LOOKS: [&str; 3] = ["Wall", "Minimal", "Slide show"];
/// How many helper agents a level has, and on which model.
pub const HELPERS: [&str; 5] = ["0", "2", "4", "6", "8"];
pub const MODELS: [&str; 3] = ["Same", "Sonnet", "Haiku"];
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Help { pub count: String, pub model: String }
pub const SIZES: [&str; 3] = ["Short", "Medium", "Long"];
pub const ACTIONS: [&str; 3] = ["Just catch up", "Next step", "Keep going"];
/// Whether a new project goes on GitHub ("" when nothing is said about it), and where its prompt goes: a project of its own, made in the app.
pub const GITHUBS: [&str; 3] = ["Ask me", "Yes", "No"];
pub const STARTS: [&str; 3] = ["New project", "Open chat", "Copy"];
/// What can be left out of the title bar, in the order it has there. The three dots always show, or nothing could be brought back.
pub const PARTS: [&str; 9] = ["Sync", "GalleryWalk", "Continue with New", "New project", "Progress report", "Save point", "My overlay buttons", "Logistics", "Usage"];
/// How often a report is asked for on a schedule: so many of these.
pub const UNITS: [&str; 3] = ["Minutes", "Hours", "Days"];
pub const WAITS: [&str; 4] = ["50%", "75%", "90%", "Never"];
pub const MOST_IDEAS: u32 = 200;

/// A button the person made: its prompt goes to the open chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnButton { pub name: String, pub icon: String, pub text: String }
impl OwnButton {
    pub const MOST: usize = 12;
    pub const ON_BAR: usize = 2;
    pub const LONGEST_NAME: usize = 18;
}

#[derive(Debug, Clone)]
pub struct Choices {
    pub count: String,
    pub level: String,
    pub walk_extra: String,
    /// The length of HANDOFF.md and of AGENTS.md.
    pub detail: String,
    pub agents: String,
    pub action: String,
    pub new_extra: String,
    /// What the new project is and is called. Emptied once it was handed over.
    pub idea: String,
    pub project_name: String,
    /// The person's own prompt for new projects; empty for the usual one.
    pub project_prompt: String,
    pub github: String,
    pub start: String,
    /// The progress report: its structure, what is added to the words, and how often it is asked for on a schedule.
    pub report: String,
    pub report_extra: String,
    /// The person's own prompt for a report, for the structure `reports::OWN`.
    pub report_own: String,
    /// A schedule leaves a turn out when the chat did nothing new, and waits while so much of the 5-hour limit is used: one of WAITS.
    pub is_skipping: bool,
    pub wait_at: String,
    pub often: String,
    pub unit: String,
    /// On a schedule, only what changed is told: by the to-do list the overlay keeps.
    pub is_new_only: bool,
    pub own: Vec<OwnButton>,
    pub keys: Keys,
    /// The styles picked. None means random.
    pub picked: Vec<String>,
    pub is_remembering: bool,
    pub look: String,
    /// Only names first; no big words; the project's own colors.
    pub is_short: bool, pub is_plain: bool, pub has_colors: bool,
    /// In the order of LEVELS.
    pub help: [Help; 3],
    pub hidden: Vec<String>,
    /// The names of PARTS in the order the person dragged them to, with a "|" between the left, middle and right row. Empty: the first order.
    pub order: Vec<String>,
    /// The buttons in the title bar have no names on them.
    pub is_icons: bool,
    /// What the person chose; None when they never touched the switch, and then it isn't saved either. Versions 2 to 11 saved "off" for both, so an "off" in the file stays off.
    auto_sync: Option<bool>,
    file: PathBuf,
}

fn one_of(map: &Value, key: &str, all: &[&str], other: &str) -> String { let v = str(map, key); if all.contains(&v) { v } else { other }.into() }

impl Choices {
    /// An empty name gives the first choices, and keeps nothing.
    pub fn new(file: &Path) -> Choices {
        let map = settings::read(file).map_or(Value::Null, Value::Object);
        let picks = |key: &str, name: &str| items(&map, key).iter().any(|v| v.as_str() == Some(name));
        let is = |key: &str| map.get(key).and_then(Value::as_bool).unwrap_or(false);
        let mut c = Choices {
            count: "50".into(), level: one_of(&map, "level", &LEVELS, "Normal"), walk_extra: str(&map, "walkExtra").into(), detail: one_of(&map, "detail", &SIZES, "Medium"),
            agents: one_of(&map, "agents", &SIZES, "Short"), action: one_of(&map, "action", &ACTIONS, "Next step"), new_extra: str(&map, "newExtra").into(),
            idea: str(&map, "projectIdea").into(), project_name: str(&map, "projectName").into(), project_prompt: str(&map, "projectPrompt").into(),
            github: if map.get("projectGitHub").and_then(Value::as_str) == Some("") { String::new() } else { one_of(&map, "projectGitHub", &GITHUBS, "Ask me") }, start: one_of(&map, "projectStart", &STARTS, "New project"),
            report: if str(&map, "report") == crate::reports::OWN { crate::reports::OWN.into() } else { one_of(&map, "report", &crate::reports::TEMPLATES.map(|t| t.0), "Sorted") },
            report_own: str(&map, "reportOwn").into(), is_skipping: map.get("reportSkips").and_then(Value::as_bool).unwrap_or(true), wait_at: one_of(&map, "reportWaitsAt", &WAITS, "90%"), report_extra: str(&map, "reportExtra").into(), often: "30".into(), unit: one_of(&map, "reportUnit", &UNITS, "Minutes"), is_new_only: map.get("reportNewOnly").and_then(Value::as_bool).unwrap_or(true),
            own: items(&map, "own").iter().take(OwnButton::MOST).filter(|r| !str(r, "name").is_empty() && !str(r, "text").is_empty())
                .map(|r| OwnButton { name: str(r, "name").into(), icon: str(r, "icon").into(), text: str(r, "text").into() }).collect(),
            keys: Keys::of(&map), picked: STYLES.iter().filter(|s| picks("styles", s.0)).map(|s| s.0.into()).collect(),
            look: one_of(&map, "galleryLook", &LOOKS, "Wall"), is_short: is("galleryShort"), is_plain: is("galleryPlain"), has_colors: is("galleryColors"),
            help: ["0", "0", "4"].map(|n| Help { count: n.into(), model: "Same".into() }),
            is_remembering: map.get("remember").and_then(Value::as_bool).unwrap_or(true), hidden: PARTS.iter().filter(|p| picks("hidden", p)).map(|p| p.to_string()).collect(), is_icons: is("iconsOnly"),
            order: items(&map, "order").iter().filter_map(Value::as_str).filter(|n| *n == "|" || PARTS.contains(n)).map(String::from).collect(),
            auto_sync: map.get("autoSync").and_then(Value::as_bool), file: file.into(),
        };
        c.set_count(str(&map, "count"));
        if str(&map, "reportOften").parse::<u32>().is_ok_and(|n| (1..1000).contains(&n)) { c.often = str(&map, "reportOften").into(); }
        for (i, level) in LEVELS.iter().enumerate() { if let Some(kept) = map.get("helpers").and_then(|h| h.get(level)) { c.help[i] = Help { count: one_of(kept, "count", &HELPERS, &c.help[i].count), model: one_of(kept, "model", &MODELS, "Same") }; } }
        if c.picked.is_empty() && map.get("styles").is_none_or(Value::is_null) { c.picked = vec!["Visual".into(), "Function".into()]; }
        c
    }

    /// False when it could not be written.
    pub fn save(&self) -> bool {
        let mut map = json!({
            "count": self.count, "level": self.level, "styles": self.picked, "walkExtra": self.walk_extra, "remember": self.is_remembering, "hidden": self.hidden, "order": self.order, "iconsOnly": self.is_icons,
            "detail": self.detail, "agents": self.agents, "action": self.action, "newExtra": self.new_extra,
            "projectIdea": self.idea, "projectName": self.project_name, "projectPrompt": self.project_prompt, "projectGitHub": self.github, "projectStart": self.start,
            "report": self.report, "reportExtra": self.report_extra, "reportOwn": self.report_own, "reportSkips": self.is_skipping, "reportWaitsAt": self.wait_at, "reportOften": self.often, "reportUnit": self.unit, "reportNewOnly": self.is_new_only,
            "galleryLook": self.look, "galleryShort": self.is_short, "galleryPlain": self.is_plain, "galleryColors": self.has_colors,
            "helpers": LEVELS.iter().zip(&self.help).map(|(l, h)| (l.to_string(), json!({ "count": h.count, "model": h.model }))).collect::<serde_json::Map<_, _>>(),
            "own": self.own.iter().map(|o| json!({ "name": o.name, "icon": o.icon, "text": o.text })).collect::<Vec<_>>(), "keys": self.keys.json() });
        if let Some(on) = self.auto_sync { map["autoSync"] = on.into(); }
        settings::write(&self.file, &map)
    }

    /// Takes a typed number of ideas, at most 200. Anything else changes nothing.
    pub fn set_count(&mut self, text: &str) -> bool {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) { return false; }
        let Some(n) = text.parse::<i32>().ok().filter(|n| *n > 0) else { return false };
        self.count = (n as u32).min(MOST_IDEAS).to_string();
        true
    }
    /// Who helps on the level that is chosen.
    pub fn help(&self) -> &Help { &self.help[LEVELS.iter().position(|l| *l == self.level).unwrap_or(1)] }
    pub fn help_mut(&mut self) -> &mut Help { &mut self.help[LEVELS.iter().position(|l| *l == self.level).unwrap_or(1)] }
    pub fn shows(&self, part: &str) -> bool { !self.hidden.iter().any(|h| h == part) }
    /// A new version of the buttons is put in place by itself when they start, which is when Claude starts. On until the person turns it off.
    pub fn is_auto_sync(&self) -> bool { self.auto_sync.unwrap_or(true) }
    pub fn set_auto_sync(&mut self, on: bool) { self.auto_sync = Some(on); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ask, keys, test_dir};
    use std::fs;

    #[test]
    fn choices_are_kept() {
        let dir = test_dir("choices");
        let c = Choices::new(&dir.join("none.json"));
        assert!(c.count == "50" && c.is_remembering && c.is_auto_sync() && c.hidden.is_empty() && c.picked == ["Visual", "Function"]);
        let p = dir.join("c.json");
        let mut d = Choices::new(&p);
        d.count = "75".into(); d.walk_extra = "x\"y".into(); d.is_remembering = false; d.hidden.push("Logistics".into());
        assert!(d.save());
        assert!(!fs::read_to_string(&p).unwrap().contains("autoSync"), "a switch never touched is not saved");
        let mut e = Choices::new(&p);
        assert!(e.count == "75" && e.walk_extra == "x\"y" && !e.is_remembering && e.hidden == ["Logistics"] && !e.shows("Logistics") && e.shows("Sync"));
        assert!(!e.is_icons, "names on the buttons until the person takes them off");
        e.is_icons = true; e.save();
        assert!(Choices::new(&p).is_icons);
        e.set_auto_sync(false); e.save();
        assert!(!Choices::new(&p).is_auto_sync());
        fs::write(&p, r#"{"hidden":["nonsense",5,"Usage"]}"#).unwrap();
        assert_eq!(Choices::new(&p).hidden, ["Usage"], "unknown ones skipped");
        assert!(Choices::new(&p).order.is_empty(), "the first order");
        fs::write(&p, r#"{"order":["Usage",5,"nonsense","|","Sync","|"]}"#).unwrap();
        let o = Choices::new(&p); o.save();
        assert_eq!((o.order, Choices::new(&p).order.join(",")), (["Usage", "|", "Sync", "|"].map(String::from).to_vec(), "Usage,|,Sync,|".to_string()));
        let mut one = Choices::new(&p); one.picked = vec!["Optimization".into()]; one.save();
        assert!(Choices::new(&p).picked == ["Optimization"] && ask::walk(&Choices::new(&p)).contains("every idea is about this:\n  - Optimization: "));
        fs::write(&p, r#"{"style":"Fun"}"#).unwrap();
        assert_eq!(Choices::new(&p).picked.len(), 2, "older style choice still opens");
        let mut own = Choices::new(&p);
        assert!(own.set_count("33") && own.count == "33" && own.set_count("999") && own.count == "200");
        for bad in ["0", "-5", "+5", "ab", "", " 5", "99999999999"] { assert!(!own.set_count(bad) && own.count == "200", "{bad}"); }
        own.set_count("33"); own.save();
        assert!(Choices::new(&p).count == "33" && ask::walk(&Choices::new(&p)).contains("at least 33 unique"));
        let mut kept = Choices::new(&p); kept.agents = "Long".into(); kept.detail = "Short".into(); kept.save();
        assert!(Choices::new(&p).agents == "Long" && Choices::new(&p).detail == "Short");
        assert_eq!((kept.idea.as_str(), kept.github.as_str(), kept.start.as_str()), ("", "Ask me", "New project"));
        (kept.idea, kept.github, kept.start) = ("a \"shop\"".into(), "Yes".into(), "Copy".into()); kept.save();
        let kept = Choices::new(&p);
        assert_eq!((kept.idea.as_str(), kept.github.as_str(), kept.start.as_str()), ("a \"shop\"", "Yes", "Copy"));
        let mut kept = kept; (kept.github, kept.project_prompt, kept.project_name) = (String::new(), "Mine\n\"too\"".into(), "Shop".into()); kept.save();
        let kept = Choices::new(&p);
        assert_eq!((kept.github.as_str(), kept.project_prompt.as_str(), kept.project_name.as_str()), ("", "Mine\n\"too\"", "Shop"), "nothing picked stays nothing");
        fs::write(&p, r#"{"projectStart":"New chat","projectGitHub":7}"#).unwrap();
        assert_eq!((Choices::new(&p).start.as_str(), Choices::new(&p).github.as_str()), ("New project", "Ask me"), "of version 27");
        kept.save();
        assert!(kept.is_new_only);
        assert_eq!([&kept.report, &kept.report_extra, &kept.often, &kept.unit], ["Sorted", "", "30", "Minutes"]);
        let mut r = kept.clone(); (r.report, r.report_extra, r.often, r.unit, r.is_new_only) = ("My own".into(), "x".into(), "2".into(), "Days".into(), false); (r.report_own, r.is_skipping, r.wait_at) = ("Mine".into(), false, "Never".into()); r.save();
        let r = Choices::new(&p);
        assert_eq!([&r.report, &r.report_extra, &r.often, &r.unit], ["My own", "x", "2", "Days"]);
        assert!(r.report_own == "Mine" && !r.is_skipping && r.wait_at == "Never" && kept.is_skipping && kept.wait_at == "90%");
        assert!(!r.is_new_only);
        let mut g = Choices::new(&p);
        assert_eq!((g.look.as_str(), g.is_short || g.is_plain || g.has_colors, g.help[2].count.as_str()), ("Wall", false, "4"), "new choices begin as it was");
        (g.look, g.is_plain, g.level) = ("Minimal".into(), true, "Deep".into()); g.help_mut().model = "Haiku".into(); g.save();
        let g = Choices::new(&p);
        assert_eq!((g.look.as_str(), g.is_plain, g.is_short, g.help().model.as_str(), g.help[0].model.as_str()), ("Minimal", true, false, "Haiku", "Same"));
        fs::write(&p, r#"{"detail":"Full","galleryLook":5,"galleryPlain":"x","helpers":{"Deep":{"count":"99","model":"Evil"},"Quick":7}}"#).unwrap();
        assert!(Choices::new(&p).look == "Wall" && Choices::new(&p).help[2] == Help { count: "4".into(), model: "Same".into() });
        assert!(Choices::new(&p).detail == "Medium" && Choices::new(&p).agents == "Short", "older choices still open");
    }

    #[test]
    fn own_buttons_and_random() {
        let p = test_dir("own").join("c.json");
        let mut c = Choices::new(&p);
        c.picked.clear(); c.keys.set(5, "Ctrl+Alt+G");
        c.own.push(OwnButton { name: "Explain".into(), icon: "\u{E82F}".into(), text: "Explain \"it\"\nplease".into() });
        c.save();
        let d = Choices::new(&p);
        assert!(d.picked.is_empty() && ask::walk(&d).contains("- Style: random.") && !ask::walk(&d).contains("every idea is about"));
        assert_eq!(d.own, c.own);
        assert_eq!((d.keys.chosen(5), d.keys.chosen(0)), ("Ctrl+Alt+G", ""));
    }

    fn fill(cf: &Path) -> String {
        for end in ["", ".old", ".new"] { let _ = fs::remove_file(cf.with_file_name(format!("choices.json{end}"))); }
        let mut c = Choices::new(cf);
        c.own.push(OwnButton { name: "Explain".into(), icon: "x".into(), text: "t".into() }); c.save();
        c.level = "Deep".into(); c.save();
        fs::read_to_string(cf).unwrap()
    }

    #[test]
    fn a_broken_file_loses_nothing() {
        let cf = test_dir("broken").join("choices.json");
        let whole = fill(&cf);
        fs::write(&cf, &whole[..60]).unwrap();
        assert_eq!(Choices::new(&cf).own.len(), 1, "cut off");
        fill(&cf); fs::write(&cf, "").unwrap();
        let e = Choices::new(&cf);
        assert_eq!(e.own.len(), 1, "empty");
        e.save();
        assert_eq!(Choices::new(&cf).own.len(), 1, "and after the next change");
        for junk in ["null", "[]", "5", r#"{"own":5,"styles":"x","keys":[1],"count":7}"#, r#"{"own":[1,null,{"name":3}],"keys":{"Sync":5}}"#] {
            let _ = fs::remove_file(cf.with_file_name("choices.json.old"));
            fs::write(&cf, junk).unwrap();
            let j = Choices::new(&cf);
            assert!(j.count == "50" && (0..11).all(|i| j.keys.combo(i).is_some()), "{junk}");
        }
        assert!(!Choices::new(Path::new("")).save(), "a picture keeps nothing");
        assert_eq!(keys::ACTIONS.len(), 11);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_loses_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let cf = test_dir("locked").join("choices.json");
        let lock = { let cf = cf.clone(); move || fs::File::options().read(true).write(true).share_mode(0).open(&cf).unwrap() };
        fill(&cf);
        { let _held = lock(); let l = Choices::new(&cf); assert_eq!(l.own.len(), 1, "locked at the start"); l.save(); }
        assert_eq!(Choices::new(&cf).own.len(), 1, "and the file is whole after");
        fill(&cf);
        let held = lock();
        let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(250)); drop(held); });
        assert_eq!(Choices::new(&cf).level, "Deep", "locked for a moment: the newest are read");
        t.join().unwrap();
    }
}
