//! A pretend app window and the real overlay, on a desktop that is never shown. The test program starts itself again there: once as the app,
//! under another name so that no real one is meant, and once with the overlay and the checks.
#![allow(dead_code)]
use overlay_platform::*;
use std::{cell::Cell, collections::HashMap, fs, path::PathBuf, process::exit, sync::{mpsc, Arc, Mutex}, thread, time::{Duration, Instant}};
use windows::{core::{w, PCWSTR, PWSTR}, Win32::{Foundation::*, Graphics::Dwm::*, System::{LibraryLoader::GetModuleHandleW, ProcessStatus::*, StationsAndDesktops::*, Threading::*}, UI::{HiDpi::*, WindowsAndMessaging::*}}};

pub fn text(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn me() -> PathBuf { std::env::current_exe().unwrap() }
/// What the pretend app is called: another name for every run.
pub fn app_name(id: &str) -> String { format!("overlay-pretend-{id}.exe") }

pub struct Child { pub process: HANDLE, pub pid: u32 }
impl Child {
    pub fn has_ended(&self, ms: u32) -> bool { unsafe { WaitForSingleObject(self.process, ms) == WAIT_OBJECT_0 } }
    pub fn stop(&self) { unsafe { _ = TerminateProcess(self.process, 9); } }
}
pub fn start(exe: &str, args: &str, desktop: &str) -> Child {
    let (mut line, mut desk) = (text(&format!("\"{exe}\" {args}")), text(desktop));
    let how = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desk.as_mut_ptr()), ..Default::default() };
    let mut p = PROCESS_INFORMATION::default();
    unsafe { CreateProcessW(None, PWSTR(line.as_mut_ptr()), None, None, false, CREATE_NO_WINDOW, None, None, &how, &mut p).expect("no start"); _ = CloseHandle(p.hThread); }
    Child { process: p.hProcess, pid: p.dwProcessId }
}

/// The main of a test program. `checks` runs beside the overlay.
pub fn main(name: &str, seconds: u32, checks: fn(&Stage)) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--as-app") => return app(),
        Some("--as-overlay") => return overlay(&args[1], &args[2], &args[3], checks),
        Some("--list") => return,
        _ => {}
    }
    let id = std::process::id().to_string();
    let dir = std::env::temp_dir().join(format!("overlay-{name}-{id}"));
    fs::create_dir_all(&dir).unwrap();
    let (fake, said, desk) = (dir.join(app_name(&id)), dir.join("said.txt"), format!("overlay-test-{name}-{id}"));
    fs::copy(me(), &fake).unwrap();
    let wide = text(&desk);
    let _desktop = unsafe { CreateDesktopW(PCWSTR(wide.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x10000000, None).expect("no desktop") };
    let a = start(&fake.to_string_lossy(), "--as-app", &desk);
    let o = start(&me().to_string_lossy(), &format!("--as-overlay {id} \"{}\" {desk}", said.display()), &desk);
    let is_done = o.has_ended(seconds * 1000);
    if !is_done { o.stop(); }
    if !a.has_ended(0) { a.stop(); }
    a.has_ended(3000);
    let all = fs::read_to_string(&said).unwrap_or_default();
    _ = fs::remove_dir_all(&dir);
    print!("{all}");
    if !is_done { println!("FAIL took too long"); }
    let ok = all.lines().filter(|l| l.starts_with("ok")).count();
    if !is_done || all.contains("FAIL") || !all.contains("ok   end") { println!("{name}: {ok} ok, FAILED"); exit(1); }
    println!("{name}: {ok} ok");
}

// The pretend app.

/// Messages for it: what to do with its own window.
pub const PLACE: u32 = WM_APP + 1; // At x and y, or as it is when y is -1; as wide as w's upper half, if that is not 0.
pub const ACTIVATE: u32 = WM_APP + 2; // As Windows does when a menu with the keyboard closes.
pub const SHOW: u32 = WM_APP + 3; // With one of ShowWindow's numbers.
pub const CLOAK: u32 = WM_APP + 4; // As on another virtual desktop.
pub const END: u32 = WM_APP + 5;
pub const NAME: u32 = WM_APP + 6;
pub const TO_TOP: u32 = WM_APP + 7;
thread_local! { static OTHER: Cell<isize> = const { Cell::new(0) }; }

unsafe extern "system" fn on_message(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
    let keep = SWP_NOZORDER | SWP_NOACTIVATE;
    match m {
        WM_NCCALCSIZE if w.0 != 0 => return LRESULT(0), // No frame, as in the app.
        PLACE => {
            let mut r = RECT::default();
            _ = GetWindowRect(h, &mut r);
            let (x, y, wide) = ((w.0 & 0xFFFF) as i32, l.0 as i32, (w.0 >> 16) as i32);
            _ = if wide != 0 { SetWindowPos(h, None, 0, 0, wide, r.bottom - r.top, keep | SWP_NOMOVE) } else { SetWindowPos(h, None, x, y, 0, 0, keep | SWP_NOSIZE) };
        }
        ACTIVATE => { _ = SetActiveWindow(HWND(OTHER.get() as _)); _ = SetActiveWindow(h); }
        SHOW => { _ = ShowWindow(h, SHOW_WINDOW_CMD(w.0 as i32)); }
        CLOAK => { let on = BOOL(w.0 as i32); _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &on as *const _ as _, 4); }
        NAME => { _ = SetWindowTextW(h, w!("Another chat - Claude")); }
        TO_TOP => { _ = SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        END => exit(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

fn app() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let i = GetModuleHandleW(None).unwrap().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: i, lpszClassName: w!("Chrome_WidgetWin_1"), ..Default::default() });
        let style = WS_POPUP | WS_VISIBLE | WS_MINIMIZEBOX | WS_THICKFRAME;
        let make = |ex, title, style, x, y, w, h| CreateWindowExW(ex, w!("Chrome_WidgetWin_1"), title, style, x, y, w, h, None, None, i, None).unwrap();
        make(WINDOW_EX_STYLE(0), w!("Test - Claude"), style, 100, 100, 1500, 700);
        OTHER.set(make(WS_EX_TOOLWINDOW, w!(""), WS_POPUP | WS_VISIBLE, -3000, -3000, 10, 10).0 as isize);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    }
}

// The overlay and what the checks can do with it.

pub type Job = Box<dyn FnOnce(&mut dyn Desk) + Send>;
/// What the pretend ui knows, and how it acts.
#[derive(Default)]
pub struct Ui { pub told: Vec<Event>, pub open: Option<MenuId>, pub opens: u32, pub last_turn: Option<Instant>, pub slow: Duration, pub clicks: Vec<(u32, Instant)> }
pub struct Stage { /** The program of a second app, and the desktop to start it on. */ pub other: (PathBuf, String), pub app: HWND, pub parts: [HWND; 3], pub ui: Arc<Mutex<Ui>>, jobs: mpsc::Sender<Job>, waker: Waker, said: Mutex<fs::File>, pub thread: u32 }

pub const FULL: [i32; 3] = [260, 420, 110];
pub const TIGHT: [i32; 3] = [170, 200, 80];
/// The button that is pressed in each part, and its menu's number.
pub const BUTTONS: [(Part, i32); 3] = [(Part::Right, 100), (Part::Middle, 30), (Part::Left, 60)];
pub fn button(part: Part) -> Rect { let x = BUTTONS.iter().find(|b| b.0 == part).unwrap().1; Rect::new(x, 0, x + 40, 26) }
pub fn anchor(part: Part) -> Anchor { Anchor { part, button: button(part), edge: if part == Part::Right { Edge::Right } else { Edge::Left } } }
pub fn face(i: usize) -> Face { Face { full: Pixels::plain(FULL[i], 26, [90, 90, 90, 255]), tight: (i < 2).then(|| Pixels::plain(TIGHT[i], 26, [90, 90, 90, 255])), usual_width: None } }
pub fn menu_picture() -> Pixels { Pixels::plain(300, 400, [40, 40, 40, 255]) }
/// Chat at the left, and two icons left of Windows' own buttons.
pub fn icons() -> Taken { Taken { spans: vec![Span::new(60, 120), Span::new(1274, 1306), Span::new(1318, 1350)], wide: 1500, middle: None } }

fn overlay(id: &str, said: &str, desk: &str, checks: fn(&Stage)) {
    let (jobs, todo) = mpsc::channel::<Job>();
    let ui = Arc::new(Mutex::new(Ui::default()));
    let mut target = Target::claude();
    target.program = app_name(id);
    let second = Target { program: app_name(&format!("{id}-two")), ..Target::antigravity() };
    let other = (PathBuf::from(said).with_file_name(&second.program), desk.to_string());
    let mut options = Options::new([target, second]);
    options.grace = Duration::from_secs(5);
    let (shared, said) = (ui.clone(), Mutex::new(fs::File::create(said).unwrap()));
    let thread = unsafe { GetCurrentThreadId() };
    run(options, move |waker| {
        let ui = shared.clone();
        thread::spawn(move || {
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); windows::Win32::Media::timeBeginPeriod(1); }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mine = std::process::id();
                let is_there = until(8000, || top_windows().iter().filter(|w| w.pid == mine && w.is_visible).count() == 3);
                let all = top_windows();
                let part = |title: &str| all.iter().find(|w| w.pid == mine && w.title == title).map_or(HWND::default(), |w| w.h);
                let app = all.iter().find(|w| w.title == "Test - Claude").map_or(HWND::default(), |w| w.h);
                let s = Stage { other, app, parts: [part("Claude usage"), part("Claude buttons"), part("Claude sync")], ui, jobs, waker, said, thread };
                s.say(is_there, "all three parts of the overlay show");
                wait(1000); // The first looks at a new window may still differ.
                if is_there { checks(&s); }
                s.say(true, "end");
            }));
            exit(result.is_err() as i32);
        });
        move |event: Event, desk: &mut dyn Desk| {
            match &event {
                Event::Start => { desk.set_taken(icons()); for (i, p) in Part::ALL.into_iter().enumerate() { desk.set_part(p, face(i)); } }
                // One at a time, as each has a wake of its own: the parts are put in place after this, and the next job may only run after that.
                Event::Woken => if let Ok(job) = todo.try_recv() { job(desk); },
                Event::Mouse { on: Place::Part(part, _), what: Mouse::Up { x, y, button: Button::Left, at } } if button(*part).has(*x, *y) => {
                    let from = Instant::now();
                    shared.lock().unwrap().clicks.push((*at, from));
                    desk.toggle_menu(*part as u32, anchor(*part), By::Click { at: *at });
                }
                Event::MenuOpening { menu, .. } => { let slow = shared.lock().unwrap().slow; thread::sleep(slow); desk.show_menu(*menu, menu_picture()); }
                _ => {}
            }
            let mut u = shared.lock().unwrap();
            let open = (0..3).find(|m| desk.is_open(*m));
            if open != u.open { if open.is_some() { u.opens += 1; } u.open = open; u.last_turn = Some(Instant::now()); }
            u.told.push(event);
        }
    }).unwrap();
}

#[derive(Debug, Clone)]
pub struct TopWindow { pub h: HWND, pub pid: u32, pub title: String, pub is_visible: bool }
/// From the frontmost down.
pub fn top_windows() -> Vec<TopWindow> {
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL { (*(p.0 as *mut Vec<HWND>)).push(h); true.into() }
    let mut all: Vec<HWND> = Vec::new();
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)); }
    all.into_iter().map(|h| unsafe {
        let (mut pid, mut t) = (0, [0u16; 64]);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let n = GetWindowTextW(h, &mut t) as usize;
        TopWindow { h, pid, title: String::from_utf16_lossy(&t[..n]), is_visible: IsWindowVisible(h).as_bool() }
    }).collect()
}
pub fn rect(h: HWND) -> Rect { let mut r = RECT::default(); unsafe { _ = GetWindowRect(h, &mut r); } Rect::new(r.left, r.top, r.right, r.bottom) }
pub fn is_visible(h: HWND) -> bool { unsafe { IsWindowVisible(h).as_bool() } }
pub fn is_topmost(h: HWND) -> bool { unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 } }
pub fn wait(ms: u64) { thread::sleep(Duration::from_millis(ms)); }
pub fn until(ms: u64, is: impl Fn() -> bool) -> bool { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { if is() { return true; } wait(2); } is() }
/// In milliseconds: how long this program has worked.
pub fn worked() -> f64 {
    let (mut a, mut b, mut kernel, mut user) = Default::default();
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut kernel, &mut user).unwrap(); }
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.0;
    n(kernel) + n(user)
}
/// Private memory in KB.
pub fn memory() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32).unwrap(); }
    m.PrivateUsage / 1024
}

impl Stage {
    pub fn say(&self, ok: bool, words: impl AsRef<str>) { use std::io::Write; _ = writeln!(self.said.lock().unwrap(), "{} {}", if ok { "ok  " } else { "FAIL" }, words.as_ref()); }
    /// Does something on the overlay's own thread, and waits for it.
    pub fn with<T: Send + 'static>(&self, act: impl FnOnce(&mut dyn Desk) -> T + Send + 'static) -> T {
        let (to, from) = mpsc::channel();
        self.jobs.send(Box::new(move |d| { _ = to.send(act(d)); })).unwrap();
        self.waker.wake();
        from.recv_timeout(Duration::from_secs(10)).expect("the overlay does not answer")
    }
    /// Until all that was asked before is done, and the parts are in place.
    pub fn sync(&self) { self.with(|_| {}); self.with(|_| {}); }
    pub fn tell(&self, message: u32, w: usize, l: isize) { unsafe { _ = PostMessageW(self.app, message, WPARAM(w), LPARAM(l)); } }
    pub fn resize(&self, wide: i32) { self.tell(PLACE, (wide as usize) << 16, 0); }
    pub fn move_to(&self, x: i32, y: i32) { self.tell(PLACE, x as usize, y as isize); }
    pub fn post(&self, h: HWND, message: u32, w: usize, x: i32, y: i32) { unsafe { _ = PostMessageW(h, message, WPARAM(w), LPARAM(((y as isize) << 16) | (x as isize & 0xFFFF))); } }
    pub fn click(&self, i: usize) { let b = button(Part::ALL[i]); self.post(self.parts[i], WM_LBUTTONUP, 0, b.l + 5, 10); }
    pub fn open(&self) -> Option<MenuId> { self.ui.lock().unwrap().open }
    pub fn seen(&self) -> usize { self.parts.iter().filter(|h| is_visible(**h)).count() }
    pub fn places(&self) -> String { self.parts.iter().map(|h| if is_visible(*h) { let r = rect(*h); format!("{},{},{}", r.l, r.t, r.r) } else { "-".into() }).collect::<Vec<_>>().join(" ") }
    pub fn forget(&self) { self.ui.lock().unwrap().told.clear(); }
    pub fn told(&self) -> Vec<Event> { self.ui.lock().unwrap().told.clone() }
    pub fn menu_window(&self) -> Option<HWND> { top_windows().into_iter().find(|w| w.title == "Overlay menu" && w.is_visible).map(|w| w.h) }
    pub fn count(&self) -> HashMap<String, usize> { let mut m = HashMap::new(); for w in top_windows() { if w.pid == std::process::id() { *m.entry(w.title).or_default() += 1; } } m }
}


