//! Reads the title bar of a real window, only reading: how long a whole look and a small check take. Prints no names.
//! measure [claude|antigravity] [tree]
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() {
    use overlay_titlebar::*;
    use std::{hash::{DefaultHasher, Hash, Hasher}, time::Instant};
    use windows::{core::PWSTR, Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*}};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let app = if args.iter().any(|a| a == "antigravity") { &ANTIGRAVITY } else { &CLAUDE };

    struct Find { app: &'static TargetApp, found: Option<HWND> }
    unsafe fn exe_of(h: HWND) -> String {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut path, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if ok.is_err() { return String::new(); }
        String::from_utf16_lossy(&path[..n as usize]).rsplit('\\').next().unwrap_or("").to_string()
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let find = &mut *(l.0 as *mut Find);
        let mut class = [0u16; 64];
        let n = GetClassNameW(h, &mut class) as usize;
        let ok = IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && String::from_utf16_lossy(&class[..n]) == find.app.class && GetWindowTextLengthW(h) > 0
            && exe_of(h).eq_ignore_ascii_case(find.app.exe);
        if ok { find.found = Some(h); }
        BOOL(!ok as i32)
    }
    fn cpu(p: HANDLE) -> f64 {
        let mut t = [FILETIME::default(); 4];
        let [a, b, k, u] = &mut t;
        if unsafe { GetProcessTimes(p, a, b, k, u) }.is_err() { return 0.0; }
        [t[2], t[3]].iter().map(|f| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.0).sum()
    }
    fn tag(s: &str) -> String { let mut h = DefaultHasher::new(); s.hash(&mut h); if s.is_empty() { "-".into() } else { format!("{} letters #{:04x}", s.chars().count(), h.finish() & 0xffff) } }

    let mut find = Find { app, found: None };
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut find as *mut _ as isize)); }
    let Some(h) = find.found else { println!("no such window in sight"); return };
    let screen = Uia::new().unwrap();
    let at = Target { window: h.0 as isize, app };
    let (frame, scale, title) = (screen.frame(at.window).unwrap(), screen.scale(at.window), screen.title(at.window));
    println!("window {}x{} at scale {scale}, title {}", frame.width(), frame.height(), tag(&title));

    if args.iter().any(|a| a == "tree") {
        fn walk(s: &Uia, p: &Element, f: Place, scale: f64, deep: usize) {
            if deep > 40 { return; }
            for k in s.kids(p, Ask::All).unwrap_or_default() {
                let r = k.place;
                if r.width() > 3 && r.height() > 3 && (r.t as f64 >= f.t as f64 + 90.0 * scale || r.b <= f.t) { continue; }
                println!("{}{:?} {},{} {}x{} {}{}", "  ".repeat(deep), k.kind, r.l - f.l, r.t - f.t, r.width(), r.height(), tag(&k.name), if k.scrolls { " scrolls" } else { "" });
                walk(s, &k.piece, f, scale, deep + 1);
            }
        }
        walk(&screen, &screen.root(at.window).unwrap(), frame, scale, 0);
    }

    let me = unsafe { GetCurrentProcess() };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
    let theirs = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.unwrap();
    let mut seen = look(&screen, at, frame, scale, &title).unwrap();
    for (what, n) in [("whole look", 40), ("small check", 400)] {
        let (mut took, mut still, mine, app) = (Vec::new(), 0, cpu(me), cpu(theirs));
        for _ in 0..n {
            let from = Instant::now();
            if what == "whole look" { seen = look(&screen, at, frame, scale, &title).unwrap(); } else if seen.is_still(&screen, frame, scale) { still += 1; }
            took.push(from.elapsed().as_secs_f64() * 1000.0);
        }
        took.sort_by(f64::total_cmp);
        println!("{what}: {:.1} ms (middle; {:.1} to {:.1}), CPU {:.2} ms here, {:.2} ms in the app's main process{}", took[n / 2], took[0], took[n - 1], (cpu(me) - mine) / n as f64, (cpu(theirs) - app) / n as f64,
            if still > 0 { format!(", {still} of {n} said still") } else { String::new() });
    }
    let l = &seen.look;
    println!("read {}, can check {}, wide {}, line {:?}, taken {:?}", l.is_read, seen.can_check(), l.wide, l.line, l.taken);
    println!("names: {}; first is the title: {}", l.names.iter().map(|n| tag(n)).collect::<Vec<_>>().join(", "), l.names.first().is_some_and(|n| title.contains(n.as_str())));
}
