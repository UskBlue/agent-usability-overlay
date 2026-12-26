//! Copies and pastes on a clipboard of its own: each window station has one, so the person's is left alone. It may still hold what an earlier run copied.
use overlay_platform::*;
use windows::{core::{w, PCWSTR}, Win32::System::{StationsAndDesktops::*, Threading::GetCurrentThreadId}};

fn main() {
    unsafe {
        // Without all of these it would be the person's own clipboard, so then it ends here.
        let own = CreateWindowStationW(PCWSTR::null(), 0, 0x10000000, None).expect("no window station");
        SetProcessWindowStation(own).expect("not on it");
        let desk = CreateDesktopW(w!("overlay-clipboard"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x10000000, None).expect("no desktop");
        SetThreadDesktop(desk).expect("not on it");
        assert_eq!(GetProcessWindowStation().unwrap(), own);
        assert_eq!(GetThreadDesktop(GetCurrentThreadId()).unwrap(), desk);
    }
    let mut target = Target::claude();
    target.program = "overlay-no-such-program.exe".into();
    let mut is_told = false;
    run(Options::new([target]), |_| move |event: Event, desk: &mut dyn Desk| if event == Event::Start {
        for text in ["Continue \"Café\"\r\nsecond line \u{1F600}", "", "x"] {
            desk.copy(text).unwrap();
            assert_eq!(desk.paste().as_deref(), Some(text));
        }
        desk.copy("Picks 12345").unwrap();
        assert_eq!(desk.peek("Picks ", 11).as_deref(), Some("Picks 12345"));
        for (start, most) in [("picks", 100), ("Picks ", 10), ("Picks 123456", 100)] { assert_eq!(desk.peek(start, most), None, "{start}"); }
        desk.copy("x").unwrap();
        assert_eq!(desk.peek("Picks ", 100), None);
        desk.watch_copies(true);
        desk.watch_copies(true);
        desk.copy("Picks later").unwrap();
        desk.set_timer(1, std::time::Duration::from_secs(5));
        assert!(!desk.is_shown() && desk.shape(Part::Right).is_none());
    } else if event == Event::Copied {
        if is_told { panic!("told of a copy after it was turned off"); }
        is_told = true;
        assert_eq!(desk.peek("Picks ", 100).as_deref(), Some("Picks later"));
        desk.watch_copies(false);
        desk.copy("Picks unseen").unwrap();
        desk.set_timer(1, std::time::Duration::from_millis(300));
    } else if event == Event::Timer(1) {
        assert!(is_told, "not told of a copy");
        desk.quit();
    }).unwrap();
    println!("clipboard: ok");
}
