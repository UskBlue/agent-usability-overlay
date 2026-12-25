//! Makes a new project in the Claude app, through the same accessibility feature that the title bar is read with: it fills in the app's own
//! form and presses its buttons, as the person would. The app has no link that does this. Only after the person pressed New project.
//! Before each step it looks whether the app is where it should be, and stops when it is not. It never presses Create a second time.

/// The app's page with all projects, where the form is.
pub const PROJECTS_PAGE: &str = "claude://claude.ai/epitaxy/projects/browse";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject { pub name: String, /** What it is; can be empty. */ pub goal: String, /** The first message. */ pub prompt: String }

/// How far it got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// It is there, and has its prompt.
    Started,
    /// It is there, but the prompt could not be sent.
    NoPrompt,
    /// Create was pressed, and no project was seen after it.
    Unsure,
    /// Nothing was made.
    No,
}

/// Something of the app that can be used, found by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part { NewButton, Name, Goal, Create, Prompt, Send }
impl Part {
    /// Its names in the app. Those of the longer boxes can have more words behind them.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Part::NewButton => &["New project"], Part::Name => &["Name", "Project name"], Part::Goal => &["What do you want to work on?"], Part::Create => &["Create project"],
            Part::Prompt => &["Write your prompt to Claude", "Write a message", "Message"], Part::Send => &["Send", "Send message"],
        }
    }
    pub fn is_box(self) -> bool { matches!(self, Part::Name | Part::Goal | Part::Prompt) }
    pub fn is_called(self, name: &str) -> bool { self.names().iter().any(|n| if matches!(self, Part::Goal | Part::Prompt) { name.starts_with(n) } else { name == *n }) }
}

/// The app's window. False or None when something is not there, cannot be used now, or the app is busy.
pub trait Hands {
    /// The path of the page that shows, such as "/epitaxy/project/x".
    fn path(&self) -> Option<String>;
    fn has(&self, part: Part) -> bool;
    fn press(&self, part: Part) -> bool;
    fn write(&self, part: Part, words: &str) -> bool;
    fn words(&self, part: Part) -> Option<String>;
    fn pause(&self, ms: u64);
}

/// Short, so that the next step begins as soon as the app is ready for it.
const STEP: u64 = 20;
/// Tries again until it works, or the time is over.
pub(crate) fn wait(h: &(impl Hands + ?Sized), most: u64, mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..most / STEP { if done() { return true; } h.pause(STEP); }
    done()
}
pub(crate) fn same(a: &str, b: &str) -> bool { a.split_whitespace().eq(b.split_whitespace()) }
/// Writes, and looks whether it is really in there: the app may still be drawing.
fn fill(h: &dyn Hands, part: Part, words: &str) -> bool {
    wait(h, 4000, || h.words(part).is_some_and(|w| same(&w, words)) || { h.write(part, words); false })
}
fn is_list(path: &str) -> bool { path.trim_end_matches('/').ends_with("/projects/browse") }
pub(crate) fn is_project(path: &str) -> bool { path.split_once("/project/").is_some_and(|(_, id)| !id.is_empty()) }

/// To be called once PROJECTS_PAGE was opened. Can take more than a minute, so not on the thread that draws.
pub fn make(h: &dyn Hands, new: &NewProject) -> Made {
    let is_there = || h.path().is_some_and(|p| is_list(&p));
    // A form that is open already may hold something the person typed.
    if !wait(h, 15_000, || is_there() && h.has(Part::NewButton)) || h.has(Part::Name) { return Made::No; }
    if !h.press(Part::NewButton) || !wait(h, 10_000, || h.has(Part::Name)) { return Made::No; }
    if !fill(h, Part::Name, &new.name) { return Made::No; }
    // Without this box the project can still be made: the prompt tells what it is too.
    if !new.goal.is_empty() && wait(h, 2000, || h.has(Part::Goal)) { fill(h, Part::Goal, &new.goal); }
    if !h.words(Part::Name).is_some_and(|w| same(&w, &new.name)) || !is_there() { return Made::No; }
    if !wait(h, 8000, || h.press(Part::Create)) { return Made::No; }
    if !wait(h, 60_000, || h.path().is_some_and(|p| is_project(&p)) && !h.has(Part::Name)) { return Made::Unsure; }
    fill_in(h, new)
}

/// This many looks at the same address.
const STILL: u32 = 5;

/// The rest, on the page of a project that was just made: the first message.
pub fn fill_in(h: &dyn Hands, new: &NewProject) -> Made {
    // The address can change once more while the app opens it.
    let mut last = None;
    let mut still = 0;
    if !wait(h, 15_000, || { let p = h.path().filter(|p| is_project(p)); still = if p.is_some() && p == last { still + 1 } else { 0 }; last = p; still >= STILL && h.has(Part::Prompt) }) { return Made::NoPrompt; }
    let home = last;
    // Should the person go elsewhere meanwhile, nothing is typed there.
    let is_home = || h.path() == home;
    if h.words(Part::Prompt).is_some_and(|w| w.trim().len() > 60) || !fill(h, Part::Prompt, &new.prompt) || !is_home() { return Made::NoPrompt; }
    if !wait(h, 5000, || is_home() && h.press(Part::Send)) { return Made::NoPrompt; }
    // Sent, the box is empty again.
    if wait(h, 8000, || !h.words(Part::Prompt).is_some_and(|w| same(&w, &new.prompt))) { Made::Started } else { Made::NoPrompt }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A pretend app. `breaks` is the step that does not work.
    #[derive(Default)]
    struct App {
        path: RefCell<String>, breaks: &'static str, form: Cell<bool>, name: RefCell<String>, goal: RefCell<String>,
        prompt: RefCell<String>, sent: RefCell<Vec<String>>, made: Cell<u32>, time: Cell<u64>, slow: u64,
    }
    impl App {
        fn at(breaks: &'static str) -> App { App { path: RefCell::new("/epitaxy/projects/browse".into()), breaks, slow: 3, ..App::default() } }
        fn cell(&self, p: Part) -> &RefCell<String> { match p { Part::Name => &self.name, Part::Goal => &self.goal, _ => &self.prompt } }
        fn is_home(&self) -> bool { is_project(&self.path.borrow()) }
    }
    impl Hands for App {
        fn path(&self) -> Option<String> { (self.breaks != "page").then(|| self.path.borrow().clone()) }
        fn has(&self, p: Part) -> bool {
            self.time.get() > self.slow * STEP && match p {
                Part::NewButton => self.breaks != "button", Part::Name => self.form.get() && self.breaks != "form", Part::Goal => self.form.get() && self.breaks != "goal",
                Part::Create => self.form.get() && !self.name.borrow().is_empty() && self.breaks != "create",
                Part::Prompt => self.is_home() && self.breaks != "prompt", Part::Send => self.is_home() && !self.prompt.borrow().is_empty() && self.breaks != "send",
            }
        }
        fn press(&self, p: Part) -> bool {
            if !self.has(p) { return false; }
            match p {
                Part::NewButton => self.form.set(true),
                Part::Create => { self.made.set(self.made.get() + 1); if self.breaks != "made" { self.form.set(false); *self.path.borrow_mut() = "/epitaxy/project/abc".into(); } }
                _ => { let w = self.prompt.take(); if self.breaks == "taken" { *self.prompt.borrow_mut() = w.clone(); } self.sent.borrow_mut().push(w); }
            }
            true
        }
        fn write(&self, p: Part, words: &str) -> bool {
            if !self.has(p) || self.breaks == "writing" { return false; }
            // The box of a chat gives its lines back in another way.
            *self.cell(p).borrow_mut() = if p == Part::Prompt { words.replace("\n\n", "\n") } else { words.into() };
            if self.breaks == "leaves" && p == Part::Prompt { *self.path.borrow_mut() = "/epitaxy/project/other".into(); }
            true
        }
        fn words(&self, p: Part) -> Option<String> { self.has(p).then(|| self.cell(p).borrow().clone()) }
        fn pause(&self, ms: u64) {
            self.time.set(self.time.get() + ms);
            // The real app shows another address first.
            if self.breaks == "address" && self.time.get() % 100 == 0 && self.is_home() { *self.path.borrow_mut() = "/epitaxy/project/abcdef".into(); }
        }
    }
    fn new() -> NewProject { NewProject { name: "Shop".into(), goal: "a shop".into(), prompt: "the prompt\n\n- two".into() } }

    #[test]
    fn a_project_is_made_and_told() {
        for breaks in ["", "goal", "address"] {
            let app = App::at(breaks);
            assert_eq!((make(&app, &new()), app.made.get(), app.sent.take()), (Made::Started, 1, vec!["the prompt\n- two".to_string()]), "{breaks}");
            assert_eq!((app.name.take(), app.goal.take()), ("Shop".into(), if breaks == "goal" { "" } else { "a shop" }.into()));
        }
    }

    #[test]
    fn it_stops_when_the_app_is_not_as_expected() {
        for (breaks, end, made) in [("page", Made::No, 0), ("button", Made::No, 0), ("form", Made::No, 0), ("writing", Made::No, 0), ("create", Made::No, 0), ("made", Made::Unsure, 1), ("prompt", Made::NoPrompt, 1), ("send", Made::NoPrompt, 1), ("taken", Made::NoPrompt, 1), ("leaves", Made::NoPrompt, 1)] {
            let app = App::at(breaks);
            assert_eq!((make(&app, &new()), app.made.get()), (end, made), "{breaks}");
            assert!(breaks == "taken" || app.sent.borrow().is_empty(), "{breaks}: nothing is sent");
            assert!(app.time.get() < 90_000, "{breaks}: it gives up in time");
        }
        // Another page, and a form with something of the person's own.
        let app = App::at("");
        *app.path.borrow_mut() = "/epitaxy/project/mine".into();
        assert_eq!((make(&app, &new()), app.form.get()), (Made::No, false));
        let app = App::at("");
        (app.form.set(true), *app.name.borrow_mut() = "Mine".into());
        assert_eq!((make(&app, &new()), app.name.take(), app.made.get()), (Made::No, "Mine".into(), 0));
    }

    #[test]
    fn parts_by_their_names() {
        assert!(Part::Goal.is_called("What do you want to work on? (optional)") && Part::Create.is_called("Create project") && !Part::Create.is_called("Create project from a chat"));
        assert!(!Part::Send.is_called("Send feedback") && Part::Name.is_called("Name") && !Part::Name.is_called("Name of the chat"));
        assert!(is_project("/epitaxy/project/a") && !is_project("/epitaxy/project/") && !is_project("/epitaxy/projects/browse") && is_list("/code/projects/browse/"));
    }
}
