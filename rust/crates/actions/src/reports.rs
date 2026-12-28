//! Progress reports: the words that ask for one, and the schedules of the chats that are asked again and again.
//! A schedule must not eat the limit unseen: it passes over a chat that did nothing since its last report, and waits while little is left of the 5-hour limit.
use crate::{paths::Paths, settings};
use overlay_model::{json::{flag, items, num, str}, time::{Ms, DAY, MINUTE}, Chat, Snapshot};
use serde_json::{json, Value};
use std::path::PathBuf;

/// The ready-made structures, by the names the menu shows, and how each is put to Claude.
pub const TEMPLATES: [(&str, &str); 6] = [
    ("Sorted", "Begin with one sentence on where we are. Then these headings, each with a few short points: **Done**, **Working on now**, **Next**, **Needs you**. Under the last one, write \"Nothing\" if you don't need me."),
    ("Short", "Three sentences at most: what is done, what you are doing now, and whether you need me. No headings, no list."),
    ("Checklist", "A list of all the tasks, in order, one short line each. Begin each line with \u{2705} for done, \u{1F504} for being worked on, \u{2B1C} for not started, or \u{2757} for waiting for me. Above the list, say how many of them are done."),
    ("Table", "A table with one row for each task and the columns Task, Status and What is left. Under it, one sentence with what you need from me, if anything."),
    ("Explained", "Tell it like a story to a friend who has not followed along: what we want to reach, what works now that didn't before, what you are doing now and why, and what comes after. A few short paragraphs, no list."),
    ("Needs me", "Only what waits for me: each question or choice, with what you would pick and why, and each thing only I can do, with the steps. If nothing does, say so in one line, and how far you are in another."),
];

/// The words that ask for one. An unknown structure is the first one.
pub fn words(template: &str, extra: &str) -> String {
    let how = TEMPLATES.iter().find(|t| t.0 == template).unwrap_or(&TEMPLATES[0]).1;
    let mut s = format!("Give me a progress report on what we are working on in this chat.\n\n- How it should look: {how}\n");
    s += "- Make it easy to understand: everyday words and short sentences, for someone who does not write code. Leave out file names, code and technical terms, or explain them in a few words.\n";
    s += "- Be honest: say what is not tested yet, what failed and what you are not sure of.\n";
    s += "- If nothing changed since your last report, say only that, in one line.\n";
    if !extra.trim().is_empty() { s += &format!("- Also: {}\n", extra.trim()); }
    s + "\nThis only asks for a report. Start nothing new and change no files for it. If you were in the middle of something, go on with it afterwards."
}

/// The same in one line, for a chat where the person sees it being written.
const LINES: [&str; 6] = [
    "where we are in one sentence, then what is done, being worked on, next, and what you need from me.",
    "three sentences at most.",
    "all tasks as a checklist, marked done, being worked on, not started or waiting for me.",
    "a table with each task, its status and what is left, then what you need from me.",
    "told like a story to a friend who has not followed along.",
    "only what waits for me, with what you would pick and why.",
];
pub fn line(template: &str, extra: &str) -> String {
    let how = LINES[TEMPLATES.iter().position(|t| t.0 == template).unwrap_or(0)];
    format!("Progress report, please, in everyday words: {how} {}", overlay_model::one_line(extra)).trim_end().to_string()
}

/// What sets up a schedule in the main chat of a project. Claude keeps it itself as a scheduled task, so nothing is typed there each time and only the reports show.
pub fn set_up(every: &str, template: &str, extra: &str, is_new_only: bool) -> String {
    let how = LINES[TEMPLATES.iter().position(|t| t.0 == template).unwrap_or(0)];
    let line = format!("Please make a scheduled task named \"{TASK}\" that wakes this project's main chat {every} to post a progress report here, in everyday words: {how} {}", overlay_model::one_line(extra));
    let new = if is_new_only { " After the first report, each one tells only what changed since the last, as short as it can be." } else { "" };
    format!("{}{new} If there already is one with that name, change it instead. When nothing changed since the last report, it posts nothing. Post the first report now.", line.trim_end())
}
/// And what ends it.
pub fn turn_off() -> String { format!("Please turn off this project's scheduled task \"{TASK}\", so no more progress reports come by themselves.") }
const TASK: &str = "Progress report";

/// So much of the 5-hour limit may be used before the schedules wait for the next one.
pub const MOST_USED: f64 = 90.0;
/// The report itself is work of the chat, too: so long after it was asked for, that does not count as something new.
const ANSWERS_IN: Ms = 2 * MINUTE;
/// The app tells only after some seconds that a chat began to work.
const BEGINS_IN: Ms = 30_000;
const TRY_AGAIN: Ms = 5 * MINUTE;
/// One of a chat that was not there for so long is forgotten.
const FORGET: Ms = 30 * DAY;

/// A chat that is asked again and again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Schedule {
    pub chat: String, pub title: String, pub every: Ms, pub template: String, pub extra: String,
    /// It is asked only what changed on its to-do list, and not for a whole report.
    pub is_new_only: bool,
    /// When it is asked next, and was last; 0 for never.
    pub next: Ms, pub asked: Ms,
    /// What the chat did up to then is in its last report.
    pub seen: Ms,
    /// It did nothing when it was asked, so all it does until it rests again is the report.
    pub is_answering: bool,
}

/// What a schedule waits for once its time has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waits { /** Nothing: it is asked now. */ No, /** The chat is not running, or can't take words. */ Chat, /** The person has to answer something in it. */ Person, Limit, /** The chat is at the max the person set. */ Max }

/// A project whose main chat was asked to report by itself. Claude keeps the schedule, so this is only what was asked for, to show it and to stop it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InProject { pub project: String, pub title: String, pub every: Ms }

pub struct Schedules { pub all: Vec<Schedule>, pub projects: Vec<InProject>, file: PathBuf }

fn chat_of<'a>(shot: &'a Snapshot, id: &str) -> Option<&'a Chat> { shot.chats.iter().find(|c| c.id == id && c.pc.is_none()) }

impl Schedules {
    pub fn new(paths: &Paths, now: Ms) -> Schedules {
        let file = paths.reports();
        let map = settings::read(&file).map_or(Value::Null, Value::Object);
        let ms = |r: &Value, key: &str| num(r, key) as Ms;
        let all = items(&map, "schedules").iter().map(|r| Schedule {
            chat: str(r, "chat").into(), title: str(r, "title").into(), every: ms(r, "every"), template: str(r, "template").into(), extra: str(r, "extra").into(), is_new_only: flag(r, "newOnly"),
            // Should the clock have been wrong, it is never further off than it would be from now.
            next: ms(r, "next").min(now.saturating_add(ms(r, "every"))), asked: ms(r, "asked").min(now), seen: ms(r, "seen").min(now), is_answering: false,
        }).filter(|s| !s.chat.is_empty() && (MINUTE..=366 * DAY).contains(&s.every) && now - s.next < FORGET).collect();
        let projects = items(&map, "projects").iter().map(|r| InProject { project: str(r, "project").into(), title: str(r, "title").into(), every: ms(r, "every") })
            .filter(|p| !p.project.is_empty() && (MINUTE..=366 * DAY).contains(&p.every)).collect();
        Schedules { all, projects, file }
    }
    pub fn of(&self, chat: &str) -> Option<&Schedule> { self.all.iter().find(|s| s.chat == chat) }
    /// One for each chat. A new one asks at once; one that is changed counts from when it asked last. False when it could not be kept.
    pub fn start(&mut self, new: Schedule, now: Ms) -> bool {
        match self.all.iter_mut().find(|s| s.chat == new.chat) {
            Some(old) => { let next = if old.asked > 0 { (old.asked + new.every).max(now) } else { now }; *old = Schedule { next, asked: old.asked, seen: old.seen, is_answering: old.is_answering, ..new }; }
            None => self.all.push(Schedule { next: now, asked: 0, seen: 0, is_answering: false, ..new }),
        }
        self.save()
    }
    pub fn stop(&mut self, chat: &str) -> bool { self.all.retain(|s| s.chat != chat); self.save() }
    /// One for each project, too.
    pub fn add_project(&mut self, new: InProject) -> bool { self.projects.retain(|p| p.project != new.project); self.projects.push(new); self.save() }
    pub fn drop_project(&mut self, project: &str) -> bool { self.projects.retain(|p| p.project != project); self.save() }

    /// After each read of the chats. What had its time but nothing new to tell goes on to the next time. `is_told`: the chat's last words told already how its to-do list goes.
    pub fn look(&mut self, shot: &Snapshot, is_told: impl Fn(&Chat) -> bool, now: Ms) {
        let mut is_changed = false;
        for s in &mut self.all {
            let Some(c) = chat_of(shot, &s.chat) else { continue };
            if !c.title.is_empty() && c.title != s.title { s.title = c.title.clone(); is_changed = true; }
            if s.is_answering {
                s.seen = s.seen.max(c.last_at);
                if !c.is_busy && !c.is_waiting && now - s.asked > BEGINS_IN { s.is_answering = false; is_changed = true; }
            }
            if s.next <= now && s.asked > 0 && !c.is_busy && !c.is_waiting && (c.last_at <= s.seen || s.is_new_only && is_told(c)) { s.next = now + s.every; is_changed = true; }
        }
        if is_changed { self.save(); }
    }
    /// What this one waits for, if its time has come.
    pub fn waits(s: &Schedule, shot: &Snapshot, is_at_max: bool, now: Ms) -> Waits {
        let Some(c) = chat_of(shot, &s.chat).filter(|c| c.can_take_own) else { return Waits::Chat };
        if c.is_waiting { return Waits::Person; }
        if is_at_max { return Waits::Max; }
        let is_used = |kind: &str, most: f64| shot.limits.iter().any(|l| l.kind == kind && l.percent >= most && l.resets_at.is_none_or(|at| at > now));
        if is_used("five_hour", MOST_USED) || is_used("seven_day", 99.0) { Waits::Limit } else { Waits::No }
    }
    /// The one to ask now, the longest due first.
    pub fn due(&self, shot: &Snapshot, is_at_max: impl Fn(&str) -> bool, now: Ms) -> Option<&Schedule> {
        self.all.iter().filter(|s| s.next <= now && Self::waits(s, shot, is_at_max(&s.chat), now) == Waits::No).min_by_key(|s| s.next)
    }
    /// Whether the chat took the words. `was_busy`: it was in the middle of something then.
    pub fn asked(&mut self, chat: &str, is_sent: bool, was_busy: bool, now: Ms) {
        let Some(s) = self.all.iter_mut().find(|s| s.chat == chat) else { return };
        if is_sent { (s.asked, s.next, s.seen, s.is_answering) = (now, now + s.every, now + ANSWERS_IN.min(s.every / 2), !was_busy); } else { s.next = now + TRY_AGAIN.min(s.every); }
        self.save();
    }
    fn save(&self) -> bool {
        settings::write(&self.file, &json!({ "schedules": self.all.iter().map(|s| json!({ "chat": s.chat, "title": s.title, "every": s.every, "template": s.template, "extra": s.extra, "newOnly": s.is_new_only, "next": s.next, "asked": s.asked, "seen": s.seen })).collect::<Vec<_>>(),
            "projects": self.projects.iter().map(|p| json!({ "project": p.project, "title": p.title, "every": p.every })).collect::<Vec<_>>() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use overlay_model::{time::HOUR, Limit};
    const T: Ms = 1_800_000_000_000;

    fn new(every: Ms) -> Schedule { Schedule { chat: "a".into(), title: "Shop".into(), every, template: "Table".into(), ..Default::default() } }
    fn shot() -> Snapshot { let mut s = Snapshot::default(); s.chats.push(Chat { id: "a".into(), title: "Shop".into(), can_take_own: true, last_at: T, ..Default::default() }); s }
    fn paths(name: &str) -> Paths { let p = Paths::below(&test_dir(name)); std::fs::create_dir_all(&p.data).unwrap(); p }
    fn is_due(s: &Schedules, shot: &Snapshot, now: Ms) -> bool { s.due(shot, |_| false, now).is_some() }

    #[test]
    fn one_short_line_for_each_structure() {
        let all: Vec<String> = TEMPLATES.iter().map(|t| line(t.0, "in\n Dutch")).collect();
        for l in &all { assert!(l.starts_with("Progress report") && l.ends_with(" in Dutch") && !l.contains('\n') && l.len() < 200, "{l}"); }
        assert!((1..all.len()).all(|i| !all[..i].contains(&all[i])) && line("?", " ") == line("Sorted", "") && line("Short", "").ends_with("at most."));
    }

    #[test]
    fn a_schedule_that_claude_keeps() {
        for (name, _) in TEMPLATES {
            let l = set_up("every 2 hours", name, "in\n Dutch", false);
            assert!(l.contains("scheduled task named \"Progress report\"") && l.contains("every 2 hours") && l.contains(" in Dutch If there already") && !l.contains('\n') && l.len() < 550, "{l}");
        }
        assert!(!set_up("every day", "Short", "", true).contains("  ") && set_up("every day", "Short", "", true).contains("only what changed") && turn_off().contains("\"Progress report\"") && !turn_off().contains('\n'));
        let p = paths("reports-projects");
        let mut s = Schedules::new(&p, T);
        let new = |id: &str, every| InProject { project: id.into(), title: "Shop".into(), every };
        s.start(super::tests::new(HOUR), T);
        assert!(s.add_project(new("p1", HOUR)) && s.add_project(new("p2", DAY)) && s.add_project(new("p1", 2 * HOUR)), "never two for one project");
        let mut again = Schedules::new(&p, T + 90 * DAY);
        assert_eq!(again.projects, [new("p2", DAY), new("p1", 2 * HOUR)], "Claude goes on with it, so it is not forgotten");
        assert!(again.drop_project("p2") && Schedules::new(&p, T).projects == [new("p1", 2 * HOUR)]);
    }

    #[test]
    fn what_it_asks() {
        for (name, how) in TEMPLATES {
            let w = words(name, " in \"Dutch\"\n");
            assert!(w.contains(how) && w.contains("everyday words") && w.contains("- Also: in \"Dutch\"\n") && w.contains("change no files"), "{w}");
            assert!(words(name, &"x".repeat(1500)).encode_utf16().count() < crate::courier::MOST_PROMPT);
        }
        assert!(!words("Short", " ").contains("Also:") && words("nonsense", "").contains(TEMPLATES[0].1));
    }

    #[test]
    fn asks_again_only_when_there_is_something_new() {
        let p = paths("reports");
        let (mut s, mut shot) = (Schedules::new(&p, T), shot());
        assert!(s.start(new(30 * MINUTE), T) && is_due(&s, &shot, T), "the first one at once");
        s.asked("a", true, false, T);
        assert!(!is_due(&s, &shot, T + 29 * MINUTE));
        // It answers for five minutes, and rests.
        (shot.chats[0].is_busy, shot.chats[0].last_at) = (true, T + 5 * MINUTE);
        s.look(&shot, |_| false, T + 5 * MINUTE);
        shot.chats[0].is_busy = false;
        s.look(&shot, |_| false, T + 5 * MINUTE + 4000);
        s.look(&shot, |_| false, T + 30 * MINUTE);
        assert!(!is_due(&s, &shot, T + 30 * MINUTE) && s.all[0].next == T + 60 * MINUTE, "nothing new: passed over, and nothing is used");
        shot.chats[0].last_at = T + 40 * MINUTE;
        s.look(&shot, |_| false, T + 60 * MINUTE);
        assert!(is_due(&s, &shot, T + 60 * MINUTE), "it worked since");
        // Asked in the middle of its work: what comes after that is new.
        s.asked("a", true, true, T + 60 * MINUTE);
        shot.chats[0].last_at = T + 70 * MINUTE;
        s.look(&shot, |_| false, T + 90 * MINUTE);
        assert!(is_due(&s, &shot, T + 90 * MINUTE));
        s.asked("a", false, true, T + 90 * MINUTE);
        assert_eq!(s.all[0].next, T + 95 * MINUTE, "not taken: soon again");
        // One for only what's new is passed over when the chat's own last words told it, and the others are not.
        s.all[0].next = T + 95 * MINUTE;
        s.look(&shot, |_| true, T + 95 * MINUTE);
        assert!(is_due(&s, &shot, T + 95 * MINUTE));
        s.all[0].is_new_only = true;
        assert!(Schedules::new(&p, T).all[0].is_new_only || s.start(s.all[0].clone(), T) && Schedules::new(&p, T).all[0].is_new_only);
        s.all[0].next = T + 95 * MINUTE;
        s.look(&shot, |_| true, T + 95 * MINUTE);
        assert!(!is_due(&s, &shot, T + 95 * MINUTE) && s.all[0].next == T + 125 * MINUTE);
        s.asked("gone", true, true, T);
        assert!(s.stop("a") && Schedules::new(&p, T).all.is_empty());
    }

    #[test]
    fn waits_for_a_good_moment() {
        let (mut s, mut shot) = (Schedules::new(&paths("reports-wait"), T), shot());
        s.start(new(HOUR), T);
        let waits = |shot: &Snapshot, max| Schedules::waits(&s.all[0], shot, max, T);
        assert_eq!((waits(&shot, false), waits(&shot, true)), (Waits::No, Waits::Max));
        shot.limits.push(Limit { kind: "five_hour".into(), percent: 89.0, resets_at: Some(T + 1) });
        assert_eq!(waits(&shot, false), Waits::No);
        shot.limits[0].percent = 90.0;
        assert_eq!(waits(&shot, false), Waits::Limit);
        shot.limits[0].resets_at = Some(T);
        assert_eq!(waits(&shot, false), Waits::No, "a new five hours began");
        shot.chats[0].is_waiting = true;
        assert_eq!(waits(&shot, false), Waits::Person);
        shot.chats[0].can_take_own = false;
        assert_eq!(waits(&shot, false), Waits::Chat);
        shot.chats[0].can_take_own = true; shot.chats[0].pc = Some("B".into());
        assert!(waits(&shot, false) == Waits::Chat && !is_due(&s, &shot, T), "one on another PC is another chat");
    }

    #[test]
    fn kept_between_runs() {
        let p = paths("reports-kept");
        let mut s = Schedules::new(&p, T);
        s.start(Schedule { extra: "in \"Dutch\"".into(), ..new(DAY) }, T);
        s.asked("a", true, true, T);
        let again = Schedules::new(&p, T + 3 * DAY);
        assert_eq!(again.all, s.all);
        assert!(is_due(&again, &{ let mut x = shot(); x.chats[0].last_at = T + HOUR; x }, T + 3 * DAY), "once, however many were missed");
        // Changed: counted from the last one, and never two for one chat.
        s.start(new(HOUR), T + 2 * MINUTE);
        assert_eq!((s.all.len(), s.all[0].next, s.of("a").unwrap().every), (1, T + HOUR, HOUR));
        assert!(Schedules::new(&p, T + 60 * DAY).all.is_empty(), "forgotten after a month");
        assert_eq!(Schedules::new(&p, T - 9 * DAY).all[0].next, T - 9 * DAY + HOUR, "a clock that was wrong");
        for junk in ["null", "{\"schedules\":5}", r#"{"schedules":[1,{"chat":"a"},{"chat":"a","every":5},{"chat":"","every":3600000},{"chat":"a","every":1e300,"next":-1e300}]}"#] {
            let _ = std::fs::remove_file(p.data.join("reports.json.old"));
            std::fs::write(p.reports(), junk).unwrap();
            assert!(Schedules::new(&p, T).all.is_empty(), "{junk}");
        }
    }
}
