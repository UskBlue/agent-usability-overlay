//! The window with the AI apps, on a desktop that is never shown.
#![cfg(windows)]
use overlay_setup::{choose::Row, pick::{pick, CLASS, FIRST}, Ai};
use std::{thread, time::{Duration, Instant}};
use windows::core::w;
use windows::Win32::{Foundation::{HWND, LPARAM, WPARAM}, System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS, HDESK}, UI::{Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*}};

fn hidden() -> HDESK {
    unsafe {
        let d = CreateDesktopW(w!("overlay-setup-test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None).unwrap();
        SetThreadDesktop(d).unwrap();
        d
    }
}
/// Opens the window with these rows, and does this in it.
fn with(rows: Vec<Row>, act: impl FnOnce(HWND)) -> Option<Vec<Ai>> {
    let shown = thread::spawn(move || { hidden(); pick(rows).unwrap() });
    let until = Instant::now() + Duration::from_secs(20);
    let window = loop {
        if let Ok(w) = unsafe { FindWindowW(CLASS, None) } { if unsafe { IsWindowVisible(w) }.as_bool() { break w; } }
        assert!(Instant::now() < until, "no window");
        thread::sleep(Duration::from_millis(20));
    };
    act(window);
    shown.join().unwrap()
}
fn click(window: HWND, id: i32) { unsafe { SendMessageW(GetDlgItem(window, id).unwrap(), BM_CLICK, WPARAM(0), LPARAM(0)); } }
fn can(window: HWND, id: i32) -> bool { unsafe { IsWindowEnabled(GetDlgItem(window, id).unwrap()) }.as_bool() }

#[test]
fn ticks_and_buttons() {
    hidden();
    let row = |ai, can, is_on| Row { ai, words: "Words", can, is_on };
    let rows = || vec![row(Ai::Claude, true, true), row(Ai::Antigravity, true, false), row(Ai::ChatGpt, false, false)];
    assert_eq!(with(rows(), |w| click(w, IDOK.0)), Some(vec![Ai::Claude]), "as it was ticked");
    assert_eq!(with(rows(), |w| { click(w, FIRST + 1); assert!(!can(w, FIRST + 2)); click(w, IDOK.0) }), Some(vec![Ai::Claude, Ai::Antigravity]));
    assert_eq!(with(rows(), |w| { click(w, FIRST); assert!(!can(w, IDOK.0), "nothing ticked"); click(w, FIRST + 1); assert!(can(w, IDOK.0)); click(w, IDOK.0) }), Some(vec![Ai::Antigravity]));
    assert_eq!(with(rows(), |w| click(w, IDCANCEL.0)), None);
    assert_eq!(with(rows(), |w| unsafe { SendMessageW(w, WM_CLOSE, WPARAM(0), LPARAM(0)); }), None);
    assert_eq!(with(vec![row(Ai::Claude, false, false)], |w| { assert!(!can(w, IDOK.0)); click(w, IDCANCEL.0) }), None);
}
