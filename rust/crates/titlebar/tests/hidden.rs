//! Pretend Claude and Antigravity windows, and real looks at them, on a desktop that is never shown. From RamTest.cs and WindowTest.cs.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() { std::process::exit(on_windows::main()) }

#[cfg(windows)]
mod on_windows {
    use overlay_titlebar::*;
    use std::{cell::Cell, fmt::Write, path::PathBuf, sync::mpsc, thread::sleep, time::{Duration, Instant}};
    use windows::{core::{w, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, ProcessStatus::*, StationsAndDesktops::*, Threading::*}, UI::{HiDpi::*, WindowsAndMessaging::*}}};

    const HANG: u32 = WM_APP + 1;
    fn ms(n: u64) -> Duration { Duration::from_millis(n) }

    pub fn main() -> i32 {
        let args: Vec<String> = std::env::args().collect();
        match args.get(1).map(String::as_str) {
            Some("pretend") => { pretend(); return 0; }
            Some("look") => { std::fs::write(&args[2], looks()).unwrap(); return 0; }
            _ => {}
        }
        let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("looks-{}.txt", std::process::id()));
        let desk = format!("overlay-titlebar-{}", std::process::id());
        unsafe {
            let desktop = CreateDesktopW(&HSTRING::from(&desk), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), 0x10000000, None).expect("a hidden desktop");
            let start = |words: &str| {
                let mut line: Vec<u16> = format!("\"{}\" {words}\0", args[0]).encode_utf16().collect();
                let mut name: Vec<u16> = format!("{desk}\0").encode_utf16().collect();
                let info = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(name.as_mut_ptr()), ..Default::default() };
                let mut p = PROCESS_INFORMATION::default();
                CreateProcessW(None, PWSTR(line.as_mut_ptr()), None, None, false, CREATE_NO_WINDOW, None, None, &info, &mut p).expect("a start");
                p.hProcess
            };
            let (fake, look) = (start("pretend"), start(&format!("look \"{}\"", out.display())));
            WaitForSingleObject(look, 110_000);
            for p in [fake, look] { let _ = TerminateProcess(p, 0); } // Both were started here.
            let _ = CloseDesktop(desktop);
        }
        let said = std::fs::read_to_string(&out).unwrap_or_default();
        let _ = std::fs::remove_file(&out);
        print!("{said}");
        let is_fine = said.ends_with("end\n") && !said.contains("FAIL");
        println!("{}", if is_fine { "hidden desktop: all ok" } else { "hidden desktop: FAILED" });
        !is_fine as i32
    }

    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_NCCALCSIZE if w.0 != 0 => LRESULT(0), // No frame, as in the app.
            HANG => { sleep(ms(w.0 as u64)); LRESULT(0) }
            _ => DefWindowProcW(h, m, w, l),
        }
    }

    fn pretend() {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE);
            let me = GetModuleHandleW(None).unwrap();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: w!("Chrome_WidgetWin_1"), ..Default::default() });
            let window = |name: &str, wide| CreateWindowExW(WINDOW_EX_STYLE(0), w!("Chrome_WidgetWin_1"), &HSTRING::from(name), WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN, 100, 100, wide, 700, None, None, me, None).unwrap();
            let button = |on: HWND, name: &str, l: i32, r: i32, t: i32, is_shown: bool| { let _ = CreateWindowExW(WINDOW_EX_STYLE(0), w!("BUTTON"), &HSTRING::from(name), if is_shown { WS_CHILD | WS_VISIBLE } else { WS_CHILD }, l, t, r - l, 28, on, None, me, None).unwrap(); };
            let claude = window("Test - Claude", 1500);
            for i in 0..8 { button(claude, &format!("Icon{i}"), 900 + 40 * i, 932 + 40 * i, 6, true); }
            button(claude, "Late", 700, 800, 6, false);
            let other = window("Antigravity", 1416);
            for (name, l, r) in [("Application Menu", 20, 62), ("Search Conversations", 162, 190), ("Conversation: One", 362, 477), ("Toggle Side Panel", 1276, 1304), ("Minimize", 1312, 1340), ("Close", 1372, 1400)] { button(other, name, l, r, 11, true); }
            SetTimer(None, 0, 120_000, None); // Never left behind.
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_TIMER && m.hwnd.is_invalid() { return; } DispatchMessageW(&m); }
        }
    }

    fn kb() -> i64 {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32) }.unwrap();
        (c.PrivateUsage / 1024) as i64
    }

    fn looks() -> String {
        let mut said = String::new();
        let mut is = |ok: bool, words: String| { let _ = writeln!(said, "{} {words}", if ok { "ok  " } else { "FAIL" }); };
        let find = |name: &str| { for _ in 0..100 { if let Ok(h) = unsafe { FindWindowW(w!("Chrome_WidgetWin_1"), &HSTRING::from(name)) } { return h; } sleep(ms(100)); } panic!("no pretend window") };
        let (claude, other) = (find("Test - Claude"), find("Antigravity"));
        sleep(ms(500));
        let screen = Uia::new().unwrap();
        let at = Target { window: claude.0 as isize, app: &CLAUDE };
        let take = |at: Target| look(&screen, at, screen.frame(at.window).unwrap(), screen.scale(at.window), &screen.title(at.window)).unwrap();
        let still = |s: &Seen<Element>| s.is_still(&screen, screen.frame(at.window).unwrap(), screen.scale(at.window));

        // Looking at the icons again and again takes no more memory.
        let (mut seen, mut all_still) = (take(at), true);
        let mut times = |n: u32| for _ in 0..n { seen = take(at); all_still &= still(&seen); };
        times(60);
        let a = kb();
        times(100);
        let b = kb();
        times(100);
        let more = (b - a).min(kb() - b); // The lesser of two rounds: Windows may set something up once.
        is(seen.look.taken.len() == 8 && seen.look.names[0] == "Test" && all_still, "all 8 icons are seen, and seen to be still there".into());
        is(more < 1500, format!("100 more looks and checks took {more} KB more"));
        seen.let_go();
        is(!still(&seen), "one that was let go of says nothing about them".into());

        // The small check tells every change of the icons, and nothing else.
        let late = unsafe { FindWindowExW(claude, None, w!("BUTTON"), w!("Late")) }.unwrap();
        let put = |h: HWND, x: i32, y: i32, how: u32| { let _ = unsafe { SetWindowPos(h, None, x, y, 0, 0, SET_WINDOW_POS_FLAGS(how)) }; };
        put(late, 0, 0, 0x57);
        let seen = take(at);
        let same = still(&seen);
        put(claude, 130, 120, 0x15);
        let moved = still(&seen);
        put(late, 720, 6, 0x15);
        let other_place = still(&seen);
        put(late, 0, 0, 0x97);
        let gone = still(&seen);
        let seen = take(at);
        let again = still(&seen);
        put(late, 700, 6, 0x55);
        let come = still(&seen);
        put(late, 0, 0, 0x97);
        is(same && moved && again && !other_place && !gone && !come, format!("the small check: the same {same} {moved} {again}, changed {} {} {}", !other_place, !gone, !come));
        drop(seen);

        // The real thread.
        let (tell, told) = mpsc::channel();
        let watch = Watch::start(|| Uia::new().ok(), move |l| { let _ = tell.send((Instant::now(), l)); }).unwrap();
        watch.set_target(Some(at));
        let first = told.recv_timeout(ms(5000)).map(|t| t.1);
        is(first.is_ok_and(|l| l.taken.len() == 8 && l.names[0] == "Test"), "the thread tells what it saw".into());
        sleep(ms(2500));
        let (before, from) = (watch.looks(), Instant::now());
        sleep(ms(25_000));
        let (n, quiet) = (watch.looks() - before, from.elapsed().as_secs_f64());
        is(n as f64 <= quiet / 12.0 + 1.0 && told.try_recv().is_err(), format!("{n} whole looks in {quiet:.0} quiet seconds"));

        let from = Instant::now();
        put(late, 0, 0, 0x57);
        let came = told.recv_timeout(ms(6000)).map(|t| t.1);
        is(came.is_ok_and(|l| l.taken.contains(&Span::new(700, 800))), format!("an icon that comes by itself is seen after {} ms", from.elapsed().as_millis()));
        sleep(ms(1500));

        // Dragged.
        put(claude, 100, 100, 0x15);
        sleep(ms(20));
        watch.soon();
        sleep(ms(150));
        let before = watch.looks();
        for i in 0..100 { put(claude, 100 + i * 3, 100 + i, 0x15); sleep(ms(10)); }
        let during = watch.looks() - before;
        sleep(ms(2500));
        is(during <= 1 && watch.looks() - before >= 1, format!("{during} looks in a drag of a second, and {} after it", watch.looks() - before - during));
        while told.try_recv().is_ok() {}

        // Busy for 3 seconds: nobody else waits for it.
        let _ = unsafe { PostMessageW(claude, HANG, WPARAM(3000), LPARAM(0)) };
        sleep(ms(100));
        let (from, worst) = (Instant::now(), Cell::new(0.0f64));
        while from.elapsed() < ms(2000) {
            let one = Instant::now();
            watch.soon();
            watch.set_target(Some(at));
            watch.looks();
            worst.set(worst.get().max(one.elapsed().as_secs_f64() * 1000.0));
            sleep(ms(20));
        }
        is(worst.get() < 30.0, format!("the app was busy, and others waited {:.2} ms at most", worst.get()));
        sleep(ms(3000));
        let last = std::iter::from_fn(|| told.try_recv().ok()).last();
        is(last.is_none_or(|t| t.1.taken.len() == 9), "and it is seen again after that".into());

        // Antigravity: the button names the chat, and another name on the same button is seen without being told of it.
        let there = Target { window: other.0 as isize, app: &ANTIGRAVITY };
        watch.set_target(Some(there));
        let got = told.recv_timeout(ms(5000)).map(|t| t.1);
        let is_right = got.as_ref().is_ok_and(|l| l.window == there.window && l.chat_names() == Some(&["One".to_string()][..]) && l.taken == [(20, 62), (162, 190), (362, 477), (1276, 1304)].map(|s| Span::new(s.0, s.1)));
        is(is_right, format!("Antigravity's icons and chat: {:?}", got.map(|l| l.taken)));
        sleep(ms(2500));
        let chat = unsafe { FindWindowExW(other, None, w!("BUTTON"), w!("Conversation: One")) }.unwrap();
        let two = HSTRING::from("Conversation: Two");
        let from = Instant::now();
        unsafe { SendMessageW(chat, WM_SETTEXT, WPARAM(0), LPARAM(two.as_ptr() as isize)) };
        let got = told.recv_timeout(ms(6000)).map(|t| t.1);
        is(got.is_ok_and(|l| l.names == ["Two"]), format!("another chat is seen after {} ms, also when nothing tells of it", from.elapsed().as_millis()));
        is(look_now(&screen, there).is_some_and(|l| l.names == ["Two"]), "and at once when asked for".into());
        said + "end\n"
    }
}
