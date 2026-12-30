//! Tries `chat::ask` in the real Claude app. It SENDS a message to the main chat of the project on screen: ask the person first.
//! `tell_project <the project's id> <file with the words>`. Over 8000 bytes they go as a file, for which the mouse moves for a moment.
#[cfg(windows)]
fn main() {
    use overlay_titlebar::{chat, project::Hands, Buttons, CLAUDE};
    use windows::{core::w, Win32::Foundation::HWND, Win32::UI::WindowsAndMessaging::*};
    let args: Vec<String> = std::env::args().collect();
    let [_, id, file] = &args[..] else { panic!("tell_project <id> <file>") };
    let words = std::fs::read_to_string(file).unwrap();
    // Every window of that kind, until one shows a page of the app.
    let mut last = HWND::default();
    let app = loop {
        last = unsafe { FindWindowExW(None, last, w!("Chrome_WidgetWin_1"), None) }.expect("Claude's window");
        if !unsafe { IsWindowVisible(last) }.as_bool() { continue; }
        if let Ok(b) = Buttons::new(last.0 as isize, &CLAUDE) { if b.path().is_some_and(|p| p.starts_with("/epitaxy")) { break b; } }
    };
    let start = std::time::Instant::now();
    println!("{:?} after {} ms", chat::ask(&app, words.trim(), Some(id)).0, start.elapsed().as_millis());
}
#[cfg(not(windows))]
fn main() {}
