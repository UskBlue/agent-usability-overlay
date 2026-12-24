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
    run(Options::new(target), |_| |event: Event, desk: &mut dyn Desk| if event == Event::Start {
        for text in ["Continue \"Café\"\r\nsecond line \u{1F600}", "", "x"] {
            desk.copy(text).unwrap();
            assert_eq!(desk.paste().as_deref(), Some(text));
        }
        assert!(!desk.is_shown() && desk.shape(Part::Right).is_none());
        desk.quit();
    }).unwrap();
    println!("clipboard: ok");
}
