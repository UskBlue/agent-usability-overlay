//! Progress reports: the words that ask for one, and the schedules of the chats that are asked again and again.
//! The overlay keeps the time itself, also for the main chat of a project. A schedule must not eat the limit unseen, so it passes over a chat that did nothing new and waits while little is left of the 5-hour limit, unless the person turned that off.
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

/// The structure that is all the person's own: nothing is added to their words.
pub const OWN: &str = "My own";

/// What the person set up: how a report looks, and when a schedule leaves one out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    pub template: String, pub extra: String,
    /// The whole prompt, for the structure OWN. While it is empty the first structure is used.
    pub own: String,
    /// On a schedule only what changed is told. Not with the person's own words, which say themselves what they want.
    pub is_new_only: bool,
    /// A turn is left out when the chat did nothing since its last report. Not known of the main chat of a project.
    pub is_skipping: bool,
    /// It waits while so many percent of the 5-hour limit is used; 0 for never.
    pub most_used: u32,
}
impl Default for Wish { fn default() -> Wish { Wish { template: TEMPLATES[0].0.into(), extra: String::new(), own: String::new(), is_new_only: false, is_skipping: true, most_used: 90 } } }
impl Wish {
    pub fn is_own(&self) -> bool { self.template == OWN && !self.own.trim().is_empty() }
    /// The words that ask for a report. An unknown structure is the first one.
    pub fn words(&self) -> String {
        if self.is_own() { return self.own.trim().into(); }
        let how = TEMPLATES.iter().find(|t| t.0 == self.template).unwrap_or(&TEMPLATES[0]).1;
        let mut s = format!("Give me a progress report on what we are working on in this chat.\n\n- How it should look: {how}\n");
        s += "- Make it easy to understand: everyday words and short sentences, for someone who does not write code. Leave out file names, code and technical terms, or explain them in a few words.\n";
        s += "- Be honest: say what is not tested yet, what failed and what you are not sure of.\n";
        s += "- If nothing changed since your last report, say only that, in one line.\n";
        if !self.extra.trim().is_empty() { s += &format!("- Also: {}\n", self.extra.trim()); }
        s + "\nThis only asks for a report. Start nothing new and change no files for it. If you were in the middle of something, go on with it afterwards."
    }
    /// The same in one line, for the main chat of a project, where the person sees it. `is_next`: it had a report before on this schedule.
    pub fn line(&self, is_next: bool) -> String {
        if self.is_own() { return overlay_model::one_line(&self.own); }
        let how = if is_next && self.is_new_only { "only what changed since your last report, as short as it can be." } else { LINES[TEMPLATES.iter().position(|t| t.0 == self.template).unwrap_or(0)] };
        format!("Progress report, please, in everyday words: {how} {}", overlay_model::one_line(&self.extra)).trim_end().to_string()
    }
}

/// The structures in a few words, for that line.
const LINES: [&str; 6] = [
    "where we are in one sentence, then what is done, being worked on, next, and what you need from me.",
    "three sentences at most.",
    "all tasks as a checklist, marked done, being worked on, not started or waiting for me.",
    "a table with each task, its status and what is left, then what you need from me.",
    "told like a story to a friend who has not followed along.",
    "only what waits for me, with what you would pick and why.",
];
/// Ends the scheduled task that version 29 had Claude make in a project.
pub fn turn_off() -> String { format!("Please turn off this project's scheduled task \"{TASK}\", so no more progress reports come by themselves.") }
const TASK: &str = "Progress report";

/// The report itself is work of the chat, too: so long after it was asked for, that does not count as something new.
const ANSWERS_IN: Ms = 2 * MINUTE;
/// The app tells only after some seconds that a chat began to work.
const BEGINS_IN: Ms = 30_000;
const TRY_AGAIN: Ms = 5 * MINUTE;
/// So long until it looks again whether a project's chat can take a line.
const LOOK_AGAIN: Ms = 15_000;
/// One of a chat that was not there for so long is forgotten.
const FORGET: Ms = 30 * DAY;

/// A chat that is asked again and again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Schedule {
    /// The chat's id, or the project's when it is the main chat of one.
    pub chat: String, pub title: String, pub every: Ms, pub wish: Wish, pub is_in_project: bool,
    /// When it is asked next, and was last; 0 for never.
    pub next: Ms, pub asked: Ms,
    /// What the chat did up to then is in its last report.
    pub seen: Ms,
    /// It did nothing when it was asked, so all it does until it rests again is the report.
    pub is_answering: bool,
    /// Why the project's chat could not take it, and when that is looked at again. Not kept.
    pub held: Option<(Waits, Ms)>,
}

/// What a schedule waits for once its time has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waits { /** Nothing: it is asked now. */ No, /** The chat is not running, or can't take words. */ Chat, /** The person has to answer something in it. */ Person, Limit, /** The chat is at the max the person set. */ Max, /** The project's main chat is not on screen. */ Project, /** Something is typed in its box. */ Draft, /** More than one chat is on screen. */ Many }

/// A project where version 29 had Claude make a scheduled task. It goes on until it is turned off, so it stays on the list. No new ones are made.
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
            chat: str(r, "chat").into(), title: str(r, "title").into(), every: ms(r, "every"), is_in_project: flag(r, "inProject"), held: None,
            wish: Wish { template: str(r, "template").into(), extra: str(r, "extra").into(), own: str(r, "own").into(), is_new_only: flag(r, "newOnly"), is_skipping: !flag(r, "always"), most_used: r.get("mostUsed").and_then(Value::as_u64).map_or(90, |n| n.min(100) as u32) },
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
            if s.wish.is_skipping && s.next <= now && s.asked > 0 && !c.is_busy && !c.is_waiting && (c.last_at <= s.seen || s.wish.is_new_only && !s.wish.is_own() && is_told(c)) { s.next = now + s.every; is_changed = true; }
        }
        if is_changed { self.save(); }
    }
    /// What this one waits for, if its time has come.
    pub fn waits(s: &Schedule, shot: &Snapshot, is_at_max: bool, now: Ms) -> Waits {
        if !s.is_in_project {
            let Some(c) = chat_of(shot, &s.chat).filter(|c| c.can_take_own) else { return Waits::Chat };
            if c.is_waiting { return Waits::Person; }
            if is_at_max { return Waits::Max; }
        }
        let is_used = |kind: &str, most: f64| shot.limits.iter().any(|l| l.kind == kind && l.percent >= most && l.resets_at.is_none_or(|at| at > now));
        let most = s.wish.most_used;
        if most > 0 && (is_used("five_hour", most.into()) || is_used("seven_day", 99.0)) { return Waits::Limit; }
        s.held.map_or(Waits::No, |h| h.0)
    }
    /// The one to ask now, the longest due first.
    pub fn due(&self, shot: &Snapshot, is_at_max: impl Fn(&str) -> bool, now: Ms) -> Option<&Schedule> {
        // One that was held is looked at again after a while, and the others go on meanwhile.
        let is_free = |s: &Schedule| match Self::waits(s, shot, is_at_max(&s.chat), now) { Waits::No => true, Waits::Project | Waits::Draft | Waits::Many => s.held.is_none_or(|h| h.1 <= now), _ => false };
        self.all.iter().filter(|s| s.next <= now && is_free(s)).min_by_key(|s| s.next)
    }
    /// The project's chat could not take the line for now. Its time stays.
    pub fn hold(&mut self, project: &str, why: Waits, now: Ms) { if let Some(s) = self.all.iter_mut().find(|s| s.chat == project) { s.held = Some((why, now + LOOK_AGAIN)); } }
    /// Whether the chat took the words. `was_busy`: it was in the middle of something then.
    pub fn asked(&mut self, chat: &str, is_sent: bool, was_busy: bool, now: Ms) {
        let Some(s) = self.all.iter_mut().find(|s| s.chat == chat) else { return };
        s.held = None;
        if is_sent { (s.asked, s.next, s.seen, s.is_answering) = (now, now + s.every, now + ANSWERS_IN.min(s.every / 2), !was_busy && !s.is_in_project); } else { s.next = now + TRY_AGAIN.min(s.every); }
        self.save();
    }
    fn save(&self) -> bool {
        settings::write(&self.file, &json!({ "schedules": self.all.iter().map(|s| json!({ "chat": s.chat, "title": s.title, "every": s.every, "inProject": s.is_in_project, "template": s.wish.template, "extra": s.wish.extra, "own": s.wish.own, "newOnly": s.wish.is_new_only, "always": !s.wish.is_skipping, "mostUsed": s.wish.most_used, "next": s.next, "asked": s.asked, "seen": s.seen })).collect::<Vec<_>>(),
            "projects": self.projects.iter().map(|p| json!({ "project": p.project, "title": p.title, "every": p.every })).collect::<Vec<_>>() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use overlay_model::{time::HOUR, Limit};
    const T: Ms = 1_800_000_000_000;

    fn new(every: Ms) -> Schedule { Schedule { chat: "a".into(), title: "Shop".into(), every, wish: Wish { template: "Table".into(), ..Default::default() }, ..Default::default() } }
    fn shot() -> Snapshot { let mut s = Snapshot::default(); s.chats.push(Chat { id: "a".into(), title: "Shop".into(), can_take_own: true, last_at: T, ..Default::default() }); s }
    fn paths(name: &str) -> Paths { let p = Paths::below(&test_dir(name)); std::fs::create_dir_all(&p.data).unwrap(); p }
    fn is_due(s: &Schedules, shot: &Snapshot, now: Ms) -> bool { s.due(shot, |_| false, now).is_some() }

    fn wish(template: &str, extra: &str) -> Wish { Wish { template: template.into(), extra: extra.into(), ..Default::default() } }

    #[test]
    fn one_short_line_for_each_structure() {
        let all: Vec<String> = TEMPLATES.iter().map(|t| wish(t.0, "in\n Dutch").line(false)).collect();
        for l in &all { assert!(l.starts_with("Progress report") && l.ends_with(" in Dutch") && !l.contains('\n') && l.len() < 200, "{l}"); }
        assert!((1..all.len()).all(|i| !all[..i].contains(&all[i])) && wish("?", " ").line(false) == wish("Sorted", "").line(false) && wish("Short", "").line(false).ends_with("at most."));
        let new = Wish { is_new_only: true, ..wish("Table", "in Dutch") };
        assert!(new.line(false) == wish("Table", "in Dutch").line(true) && new.line(true).contains("only what changed") && new.line(true).ends_with(" in Dutch"));
        assert!(!turn_off().contains('\n') && turn_off().contains("\"Progress report\""));
    }

    #[test]
    fn the_persons_own_words() {
        let mut w = Wish { own: " Tell me a joke\nabout it ".into(), is_new_only: true, ..wish(OWN, "in Dutch") };
        assert_eq!([w.words(), w.line(true)], ["Tell me a joke\nabout it", "Tell me a joke about it"], "and nothing is added");
        w.own = " ".into();
        assert!(!w.is_own() && w.words() == wish("Sorted", "in Dutch").words());
        assert!(Wish { own: "x".into(), ..wish("Table", "") }.words().contains("columns Task"), "only when it is picked");
    }

    #[test]
    fn what_it_asks() {
        for (name, how) in TEMPLATES {
            let w = wish(name, " in \"Dutch\"\n").words();
            assert!(w.contains(how) && w.contains("everyday words") && w.contains("- Also: in \"Dutch\"\n") && w.contains("change no files"), "{w}");
            assert!(wish(name, &"x".repeat(1500)).words().encode_utf16().count() < crate::courier::MOST_PROMPT);
        }
        assert!(!wish("Short", " ").words().contains("Also:") && wish("nonsense", "").words().contains(TEMPLATES[0].1));
    }

    #[test]
    fn never_left_out_when_the_person_wants_that() {
        let mut shot = shot();
        for is_skipping in [true, false] {
            let mut s = Schedules::new(&paths("reports-always"), T);
            s.stop("a");
            s.start(Schedule { wish: Wish { is_skipping, ..Default::default() }, ..new(HOUR) }, T);
            s.asked("a", true, true, T);
            s.look(&shot, |_| true, T + HOUR);
            assert_eq!(is_due(&s, &shot, T + HOUR), !is_skipping);
        }
        shot.limits.push(Limit { kind: "five_hour".into(), percent: 60.0, resets_at: Some(T + 9 * HOUR) });
        shot.limits.push(Limit { kind: "seven_day".into(), percent: 99.5, resets_at: Some(T + 9 * HOUR) });
        for (most_used, week, waits) in [(0, 99.5, Waits::No), (90, 99.5, Waits::Limit), (90, 10.0, Waits::No), (50, 10.0, Waits::Limit)] {
            shot.limits[1].percent = week;
            assert_eq!(Schedules::waits(&Schedule { wish: Wish { most_used, ..Default::default() }, ..new(HOUR) }, &shot, false, T), waits, "{most_used} {week}");
        }
    }

    #[test]
    fn a_project_waits_for_its_chat() {
        let p = paths("reports-project");
        let (mut s, shot) = (Schedules::new(&p, T), shot());
        let far = Schedule { chat: "p1".into(), is_in_project: true, wish: Wish { own: "Mine".into(), is_skipping: false, most_used: 0, ..wish(OWN, "") }, ..new(HOUR) };
        s.start(far, T);
        s.start(new(HOUR), T + 1);
        assert_eq!(s.due(&shot, |_| false, T + 1).unwrap().chat, "p1", "due longest, and it is not one of the chats that are read");
        s.hold("p1", Waits::Draft, T + 1);
        assert_eq!((s.due(&shot, |_| false, T + 2).unwrap().chat.as_str(), Schedules::waits(&s.all[0], &shot, false, T + 2)), ("a", Waits::Draft), "it holds nobody up");
        assert_eq!(s.due(&shot, |_| false, T + 1 + LOOK_AGAIN).unwrap().chat, "p1");
        s.look(&shot, |_| true, T + HOUR);
        s.asked("p1", true, false, T + HOUR);
        assert!(s.all[0].held.is_none() && !s.all[0].is_answering && s.all[0].next == T + 2 * HOUR);
        assert_eq!(Schedules::new(&p, T + 2 * HOUR).all, s.all, "all that was set is kept");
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
        s.all[0].wish.is_new_only = true;
        assert!(Schedules::new(&p, T).all[0].wish.is_new_only || s.start(s.all[0].clone(), T) && Schedules::new(&p, T).all[0].wish.is_new_only);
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
        s.start(Schedule { wish: wish("Table", "in \"Dutch\""), ..new(DAY) }, T);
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
