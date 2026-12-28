//! Sends a line to the main chat of the Claude project on screen, which has no other way in: it writes in the app's own box and presses Send,
//! as the person would. Only after the person pressed a button for it, and never over or with something they are typing themselves.
use crate::project::{project_of, same, wait, Hands, Part};

/// The app's window, with a way to tell whether there is more than one chat in it.
pub trait Chats: Hands {
    /// How many boxes for a message there are.
    fn boxes(&self) -> usize;
}

/// How far it got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Sent,
    /// No project is on screen, or not the right one.
    Elsewhere,
    /// The box holds something of the person's own.
    Draft,
    /// More than one chat is on screen, so it can't be told which one is meant.
    Many,
    /// Not sent, and the box is as it was.
    No,
    /// The line is still in the box: Send did nothing, or it could not be taken out again.
    Left,
}

/// Can take some seconds, so not on the thread that draws. `line` is one line. With `only`, it goes to the project with that id and to no other.
/// Gives the id of the project on screen too, or "".
pub fn ask(h: &dyn Chats, line: &str, only: Option<&str>) -> (Asked, String) {
    let home = h.path();
    let Some(id) = home.as_deref().and_then(project_of).map(String::from) else { return (Asked::Elsewhere, String::new()) };
    (if only.is_some_and(|o| o != id) { Asked::Elsewhere } else { tell(h, line, home) }, id)
}
/// The id of the project on screen, without doing anything there.
pub fn project(h: &dyn Hands) -> Option<String> { h.path().as_deref().and_then(project_of).map(Into::into) }
fn tell(h: &dyn Chats, line: &str, home: Option<String>) -> Asked {
    let is_home = || h.path() == home;
    match h.boxes() { 0 => return Asked::No, 1 => {} _ => return Asked::Many }
    let Some(now) = h.words(Part::Prompt) else { return Asked::No };
    // The person pasted it there already: it is theirs to send, and must not come twice.
    if same(&now, line) { return Asked::Left; }
    if !now.trim().is_empty() { return Asked::Draft; }
    let is_ours = || h.words(Part::Prompt).is_some_and(|w| same(&w, line));
    // Once only: what is in the box later can be the person's.
    if !is_home() || !h.write(Part::Prompt, line) { return Asked::No; }
    let mut is_pressed = false;
    if wait(h, 2000, is_ours) { wait(h, 3000, || { is_pressed = is_home() && h.boxes() == 1 && is_ours() && h.press(Part::Send); is_pressed || !is_home() }); }
    // Sent, the box is empty again.
    if is_pressed { return if wait(h, 8000, || !is_ours()) { Asked::Sent } else { Asked::Left }; }
    if !is_home() { return Asked::Left; }
    if is_ours() { h.write(Part::Prompt, ""); }
    if wait(h, 1000, || h.words(Part::Prompt).is_some_and(|w| w.trim().is_empty())) { Asked::No } else { Asked::Left }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const LINE: &str = "Progress report, please.";
    /// A pretend app. `breaks` is what is different.
    struct App { path: RefCell<String>, breaks: &'static str, text: RefCell<String>, sent: RefCell<Vec<String>>, time: Cell<u64>, writes: Cell<u32> }
    fn app(breaks: &'static str) -> App {
        App { path: RefCell::new(if breaks == "chat" { "/epitaxy/local_1" } else { "/epitaxy/project/a" }.into()), breaks, text: RefCell::new(if breaks == "draft" { "my own" } else { "\n" }.into()), sent: RefCell::default(), time: Cell::new(0), writes: Cell::new(0) }
    }
    impl Hands for App {
        fn path(&self) -> Option<String> { (self.breaks != "page").then(|| self.path.borrow().clone()) }
        fn has(&self, p: Part) -> bool { match p { Part::Prompt => self.breaks != "box", Part::Send => self.breaks != "send" && !self.text.borrow().trim().is_empty(), _ => false } }
        fn press(&self, p: Part) -> bool {
            if !self.has(p) { return false; }
            if self.breaks == "stuck" { return true; }
            self.sent.borrow_mut().push(self.text.take());
            true
        }
        fn write(&self, p: Part, words: &str) -> bool {
            if !self.has(p) || self.breaks == "writing" { return false; }
            self.writes.set(self.writes.get() + 1);
            *self.text.borrow_mut() = words.into();
            if self.breaks == "typing" { self.text.borrow_mut().push_str(" and me"); }
            if self.breaks == "leaves" { *self.path.borrow_mut() = "/epitaxy/project/b".into(); }
            true
        }
        fn words(&self, p: Part) -> Option<String> { self.has(p).then(|| self.text.borrow().clone()) }
        fn is_titled(&self, _: &str) -> bool { false }
        fn attach(&self, _: &str, _: &str) -> bool { false }
        fn pause(&self, ms: u64) { self.time.set(self.time.get() + ms); }
    }
    impl Chats for App { fn boxes(&self) -> usize { match self.breaks { "box" => 0, "two" => 2, _ => 1 } } }

    #[test]
    fn a_line_is_sent_once() {
        let a = app("");
        assert_eq!((ask(&a, LINE, None), a.sent.take(), a.text.take()), ((Asked::Sent, "a".to_string()), vec![LINE.to_string()], String::new()));
    }

    #[test]
    fn nothing_is_sent_when_it_is_not_sure() {
        for (breaks, end, text) in [("page", Asked::Elsewhere, "\n"), ("chat", Asked::Elsewhere, "\n"), ("draft", Asked::Draft, "my own"), ("two", Asked::Many, "\n"), ("box", Asked::No, "\n"), ("writing", Asked::No, "\n"),
            ("send", Asked::No, ""), ("stuck", Asked::Left, LINE), ("typing", Asked::Left, "Progress report, please. and me"), ("leaves", Asked::Left, LINE)] {
            let a = app(breaks);
            assert_eq!(ask(&a, LINE, None).0, end, "{breaks}");
            assert!(a.sent.borrow().is_empty() && *a.text.borrow() == text, "{breaks}: {:?}", a.text);
            assert!(a.time.get() < 15_000, "{breaks}: it gives up in time");
        }
        assert_eq!({ let a = app("draft"); ask(&a, LINE, None); a.writes.get() }, 0, "a draft is never touched");
    }

    #[test]
    fn what_the_person_pasted_is_not_sent_again() {
        let a = app("");
        *a.text.borrow_mut() = format!("{LINE}\n");
        assert_eq!((ask(&a, LINE, Some("a")).0, a.writes.get()), (Asked::Left, 0));
        assert!(a.sent.borrow().is_empty());
    }

    #[test]
    fn it_goes_to_the_right_project_only() {
        assert_eq!((project(&app("")).as_deref(), project(&app("chat")), project(&app("page"))), (Some("a"), None, None));
        let a = app("");
        assert_eq!((ask(&a, LINE, Some("b")), a.writes.get()), ((Asked::Elsewhere, "a".to_string()), 0));
        assert_eq!(ask(&a, LINE, Some("a")).0, Asked::Sent);
        assert_eq!([project_of("/epitaxy/project/chan_1/thread/2"), project_of("/epitaxy/project/"), project_of("/epitaxy/local_1")], [Some("chan_1"), None, None]);
    }
}
