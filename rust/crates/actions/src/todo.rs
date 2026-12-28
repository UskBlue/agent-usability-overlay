//! The to-do list of a chat. Claude writes it once and the overlay keeps it. After that Claude only names what is done, by number, most often
//! at the end of a reply it writes anyway: that takes about ten tokens. A question of its own makes Claude read the whole chat again, so it is the exception.
use crate::{paths::Paths, settings};
use overlay_model::{json::{flag, items, num, str}, time::{Ms, DAY}, todo::Said, Snapshot};
use serde_json::{json, Value};
use std::path::PathBuf;

/// The words that ask for the list, and for the short lines from then on.
pub fn first() -> String {
    "Make a to-do list of everything we still want to do in this chat. My overlay reads it and keeps it. Go by what you already know and open no files for it. Answer with only the list, in exactly this form, with everyday words, at most 10 words a task and at most 25 tasks:\n\n\
    To-do:\n1. [ ] a task that is not done\n2. [x] a task that is done\n\n\
    Don't write the list again later. From now on, when a task gets done, end that reply with one line that has its number: `To-do done: 1`. When a new task comes up, add the line `To-do new: 3. its name`, with the next free number. Without such news, say nothing about the list.\n\n\
    This only asks for the list, so start nothing new for it. If you were in the middle of something, go on with it afterwards.".into()
}

/// The words that ask only what changed. The open ones are named, in case the chat was made shorter since.
pub fn check(list: &List) -> String {
    let open: Vec<String> = list.items.iter().filter(|i| !i.is_done).map(|i| format!("{}. {}", i.number, i.name)).collect();
    let open = if open.is_empty() { "nothing".into() } else { open.join("; ") };
    format!("To-do check for my overlay. Open: {open}. The next free number is {}. Go by what you already know and open no files. Answer with only the lines that fit, and nothing else: `To-do done: 1, 2` for what is done by now, `To-do new: {}. its name` for a new task, or `To-do: same`. If you were in the middle of something, go on with it afterwards.", list.next_number(), list.next_number())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item { pub number: u32, pub name: String, pub is_done: bool }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct List {
    pub chat: String, pub items: Vec<Item>,
    /// When a whole list was asked for that did not come yet; 0 when none is awaited.
    pub asked: Ms,
    /// Up to when Claude's lines are in it.
    pub heard: Ms,
}
impl List {
    pub fn left(&self) -> usize { self.items.iter().filter(|i| !i.is_done).count() }
    fn next_number(&self) -> u32 { self.items.iter().map(|i| i.number).max().unwrap_or(0) + 1 }
    fn add(&mut self, number: u32, name: &str, is_done: bool) {
        if self.items.len() >= MOST || self.items.iter().any(|i| i.name.eq_ignore_ascii_case(name)) { return; }
        // One number has one task: Claude names them by it.
        let number = if self.items.iter().any(|i| i.number == number) { self.next_number() } else { number };
        self.items.push(Item { number, name: name.into(), is_done });
    }
    fn hear(&mut self, at: Ms, said: &Said) {
        match said {
            // Only one that was asked for: a chat may also write such lines about something else.
            Said::List(all) => if self.asked > 0 && at >= self.asked { self.items.clear(); self.asked = 0; for (n, name, is_done) in all { self.add(*n, name, *is_done); } },
            Said::Done(all) => for i in &mut self.items { i.is_done |= all.contains(&i.number); },
            Said::New(all) => for (n, name) in all { self.add(*n, name, false); },
            Said::Same => {}
        }
    }
}

const MOST: usize = 100;
/// A list nobody asked about or added to for so long is forgotten.
const FORGET: Ms = 90 * DAY;

pub struct Lists { pub all: Vec<List>, file: PathBuf }

impl Lists {
    pub fn new(paths: &Paths, now: Ms) -> Lists {
        let file = paths.todos();
        let map = settings::read(&file).map_or(Value::Null, Value::Object);
        // Later than now, from when the clock was wrong, would shut out all that comes.
        let ms = |r: &Value, key: &str| (num(r, key) as Ms).clamp(0, now);
        let all = items(&map, "lists").iter().map(|r| {
            let mut list = List { chat: str(r, "chat").into(), asked: ms(r, "asked"), heard: ms(r, "heard"), ..Default::default() };
            for i in items(r, "items") { let (n, name) = (num(i, "n"), str(i, "name")); if (1.0..1e6).contains(&n) && !name.is_empty() { list.add(n as u32, name, flag(i, "done")); } }
            list
        }).filter(|l| !l.chat.is_empty() && now - l.heard.max(l.asked) < FORGET).collect();
        Lists { all, file }
    }
    pub fn of(&self, chat: &str) -> Option<&List> { self.all.iter().find(|l| l.chat == chat) }
    /// The words for this chat now: what changed, or the whole list when there is none.
    pub fn words(&self, chat: &str) -> String { self.of(chat).filter(|l| !l.items.is_empty()).map_or_else(first, check) }
    /// The chat was asked for a whole list. One that is there stays until the new one comes.
    pub fn asked(&mut self, chat: &str, now: Ms) {
        match self.all.iter_mut().find(|l| l.chat == chat) { Some(l) => l.asked = now, None => self.all.push(List { chat: chat.into(), asked: now, heard: now, ..Default::default() }) }
        self.save();
    }
    /// The person ticks one off, or takes the tick away. Claude is not asked.
    pub fn turn(&mut self, chat: &str, number: u32) {
        if let Some(i) = self.all.iter_mut().find(|l| l.chat == chat).and_then(|l| l.items.iter_mut().find(|i| i.number == number)) { i.is_done = !i.is_done; self.save(); }
    }
    pub fn drop(&mut self, chat: &str) { self.all.retain(|l| l.chat != chat); self.save(); }
    /// After each read of the chats. True when a list changed.
    pub fn look(&mut self, shot: &Snapshot) -> bool {
        let mut is_changed = false;
        for l in &mut self.all {
            let Some(c) = shot.chats.iter().find(|c| c.id == l.chat && c.pc.is_none()) else { continue };
            let since = l.heard;
            for (at, said) in c.said.iter().filter(|s| s.0 > since) { l.hear(*at, said); l.heard = l.heard.max(*at); is_changed = true; }
        }
        if is_changed { self.save(); }
        is_changed
    }
    /// The chat's last words told how its list goes, so asking would bring nothing new.
    pub fn is_up_to_date(&self, chat: &str, last_at: Ms) -> bool { self.of(chat).is_some_and(|l| l.asked == 0 && !l.items.is_empty() && l.heard >= last_at) }
    fn save(&self) -> bool {
        settings::write(&self.file, &json!({ "lists": self.all.iter().map(|l| json!({ "chat": l.chat, "asked": l.asked, "heard": l.heard,
            "items": l.items.iter().map(|i| json!({ "n": i.number, "name": i.name, "done": i.is_done })).collect::<Vec<_>>() })).collect::<Vec<_>>() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use overlay_model::{todo, Chat};
    const T: Ms = 1_800_000_000_000;
    fn paths(name: &str) -> Paths { let p = Paths::below(&test_dir(name)); std::fs::create_dir_all(&p.data).unwrap(); p }
    fn shot(all: &[(Ms, &str)]) -> Snapshot {
        let mut s = Snapshot::default();
        s.chats.push(Chat { id: "a".into(), said: all.iter().flat_map(|(at, t)| todo::said(t).into_iter().map(|s| (*at, s))).collect(), ..Default::default() });
        s
    }
    fn told(l: &Lists) -> String { l.of("a").map_or("none".into(), |l| l.items.iter().map(|i| format!("{}{}{}", i.number, if i.is_done { "+" } else { "-" }, i.name)).collect::<Vec<_>>().join(" ")) }

    #[test]
    fn a_list_is_kept_and_ticked_off() {
        let p = paths("todo");
        let mut l = Lists::new(&p, T);
        const LIST: &str = "To-do:\n1. [ ] Door\n2. [x] Paint\n3. [ ] Lock";
        assert!(!l.look(&shot(&[(T, LIST)])) && l.all.is_empty(), "nobody asked for it");
        l.asked("a", T);
        assert!(!l.look(&shot(&[(T - 5, LIST)])), "an old one is not the answer");
        assert!(l.words("a") == first() && !l.is_up_to_date("a", T));
        let mut all = vec![(T - 5, "To-do done: 3"), (T + 5, LIST)];
        assert!(l.look(&shot(&all)) && !l.look(&shot(&all)), "each line counts once");
        assert_eq!((told(&l).as_str(), l.all[0].left(), l.all[0].asked), ("1-Door 2+Paint 3-Lock", 2, 0));
        assert!(l.is_up_to_date("a", T + 5) && !l.is_up_to_date("a", T + 6) && !l.is_up_to_date("b", 0));
        let w = l.words("a");
        assert!(w.contains("Open: 1. Door; 3. Lock.") && w.contains("To-do new: 4.") && !w.contains("Paint") && todo::said(&w).is_empty(), "{w}");
        // At the end of its own replies; a number that is taken, a name that is there, and a list nobody asked for.
        all.extend([(T + 10, "Done!\nTo-do done: 1\nTo-do new: 3. Bell"), (T + 11, "To-do new: 9. bell"), (T + 12, "To-do:\n1. [ ] Other")]);
        l.look(&shot(&all));
        assert_eq!(told(&l), "1+Door 2+Paint 3-Lock 4-Bell");
        // By hand, and that stays.
        l.turn("a", 1); l.turn("a", 4); l.turn("a", 77); l.turn("b", 1);
        assert!(!l.look(&shot(&all)));
        let mut l = Lists::new(&p, T + DAY);
        assert_eq!(told(&l), "1-Door 2+Paint 3-Lock 4+Bell", "kept between runs");
        // A new one takes its place only once it is there.
        l.asked("a", T + DAY);
        assert_eq!(told(&l), "1-Door 2+Paint 3-Lock 4+Bell");
        l.look(&shot(&[(T + DAY + 1, "To-do:\n1. [x] Roof")]));
        assert_eq!(told(&l), "1+Roof");
        assert!(l.words("a").contains("Open: nothing."));
        assert!(Lists::new(&p, T + 99 * DAY).all.is_empty(), "forgotten in the end");
        l.drop("a");
        assert!(Lists::new(&p, T).all.is_empty());
    }

    #[test]
    fn odd_files_and_long_lists() {
        let p = paths("todo-odd");
        for junk in ["null", "{\"lists\":5}", r#"{"lists":[1,{"chat":""},{"items":[]}]}"#] {
            let _ = std::fs::remove_file(p.data.join("todos.json.old"));
            std::fs::write(p.todos(), junk).unwrap();
            assert!(Lists::new(&p, T).all.is_empty(), "{junk}");
        }
        let mut l = Lists::new(&p, T);
        l.asked("a", T);
        let long = (1..=300).map(|n| format!("{n}. [ ] {n} {}", "x".repeat(200))).collect::<Vec<_>>().join("\n");
        l.look(&shot(&[(T + 1, &format!("To-do:\n{long}"))]));
        assert_eq!(l.all[0].items.len(), MOST);
        assert!(first().encode_utf16().count() < 1500 && todo::said(&first()).len() < 3);
    }
}
