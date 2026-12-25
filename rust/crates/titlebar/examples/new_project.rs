//! Tries the new project form in the real Claude app. It changes what the app shows, and `make` makes a project in the person's account: ask them first.
//! Open `PROJECTS_PAGE` before it. `new_project look` | `make <name> <goal> <file with the rules> <line>`
//! `drop <file>` puts a file in the form, and makes nothing.
//! It tells each step with its time.
#[cfg(windows)]
fn main() {
    use overlay_titlebar::{project::*, Buttons, CLAUDE};
    use std::{cell::RefCell, time::Instant};
    use windows::{core::w, Win32::Foundation::HWND, Win32::UI::WindowsAndMessaging::*};
    struct Told(Buttons, Instant, RefCell<String>);
    impl Told { fn tell(&self, s: String) { if *self.2.borrow() != s { println!("{:6} ms  {s}", self.1.elapsed().as_millis()); *self.2.borrow_mut() = s; } } }
    impl Hands for Told {
        fn path(&self) -> Option<String> { let p = self.0.path(); self.tell(format!("path of {:?} letters, {:?}", p.as_ref().map(|p| p.len()), p.as_ref().and_then(|p| p.split("/project/").next()))); p }
        fn is_titled(&self, n: &str) -> bool { let b = self.0.is_titled(n); self.tell(format!("titled {b}")); b }
        fn has(&self, p: Part) -> bool { let b = self.0.has(p); self.tell(format!("has {p:?} {b}")); b }
        fn press(&self, p: Part) -> bool { let b = self.0.press(p); self.tell(format!("press {p:?} {b}")); b }
        fn write(&self, p: Part, w: &str) -> bool { let b = self.0.write(p, w); self.tell(format!("write {p:?} {b}")); b }
        fn words(&self, p: Part) -> Option<String> { let w = self.0.words(p); self.tell(format!("words {p:?} {:?}", w.as_ref().map(|w| w.len()))); w }
        fn attach(&self, n: &str, w: &str) -> bool { let b = self.0.attach(n, w); self.tell(format!("attach {b}")); b }
        fn pause(&self, ms: u64) { self.0.pause(ms) }
    }
    let args: Vec<String> = std::env::args().collect();
    let at = |n: usize| args.get(n).cloned().unwrap_or_default();
    // Every window of that kind, until one shows a page of the app.
    let mut last = HWND::default();
    let app = loop {
        last = unsafe { FindWindowExW(None, last, w!("Chrome_WidgetWin_1"), None) }.expect("Claude's window");
        if !unsafe { IsWindowVisible(last) }.as_bool() { continue; }
        if let Ok(b) = Buttons::new(last.0 as isize, &CLAUDE) { if b.path().is_some_and(|p| p.starts_with("/epitaxy")) { break Told(b, Instant::now(), RefCell::default()); } }
    };
    if at(1) == "look" {
        for p in [Part::NewButton, Part::Name, Part::Goal, Part::Create, Part::Prompt, Part::Send] { app.has(p); }
        return;
    }
    if at(1) == "drop" {
        app.press(Part::NewButton);
        for _ in 0..100 { if app.has(Part::Name) { break; } app.pause(20); }
        app.attach(RULES_FILE, &std::fs::read_to_string(at(2)).unwrap());
        return;
    }
    let rules = std::fs::read_to_string(at(4)).unwrap();
    let new = NewProject { name: at(2), goal: at(3), line: at(5), prompt: rules.clone(), rules };
    if at(1) == "make" { println!("{:?}", make(&app, &new)); }
    drop(app);
    std::thread::sleep(std::time::Duration::from_secs(17)); // For the file to be deleted.
}
#[cfg(not(windows))]
fn main() {}
