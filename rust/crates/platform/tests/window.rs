//! Does the overlay follow the app's window, make room, and come and go with it?
mod common;
use common::*;
use overlay_platform::{testing::SNAP, *};
use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

fn main() { common::main("window", 120, checks); }

fn checks(s: &Stage) {
    follow(s, "1500 to 1100", |i| s.resize(1500 - 400 * i / 60));
    follow(s, "1100 to 1500", |i| s.resize(1100 + 400 * i / 60));
    follow(s, "1500 to 1250", |i| s.resize(1500 - 250 * i / 60));
    narrower(s);
    s.move_to(100, 100);
    wait(300);
    follow(s, "moved", |i| s.move_to(100 + i * 5, 100 + i * 2));
    s.move_to(100, 100);
    wait(500);
    room(s);
    hidden_parts(s);
    menus(s);
    snap_bar(s);
    order(s);
    away(s);
    input(s);
    timers(s);
    s.say(memory() < 20_000, format!("uses {} KB of memory after all this", memory()));
    stays(s);
    ends(s);
}

/// How far the parts are from their places while the window changes, in 60 steps of 15 ms.
fn follow(s: &Stage, name: &str, step: impl Fn(i32)) {
    type Look = (f64, Rect, Vec<Option<Rect>>);
    let (app, parts) = (s.app.0 as isize, s.parts.map(|h| h.0 as isize));
    let (is_on, seen, clock) = (AtomicBool::new(true), Mutex::new(Vec::<Look>::new()), Instant::now());
    let end = thread::scope(|scope| {
        scope.spawn(|| {
            unsafe { windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
            let (app, parts) = (HWND(app as _), parts.map(|h| HWND(h as _)));
            while is_on.load(Relaxed) {
                let (a, all) = (rect(app), parts.iter().map(|h| is_visible(*h).then(|| rect(*h))).collect());
                seen.lock().unwrap().push((clock.elapsed().as_secs_f64() * 1000.0, a, all));
                wait(1);
            }
        });
        for i in 1..=60 { step(i); wait(15); }
        let end = clock.elapsed().as_secs_f64() * 1000.0;
        wait(700);
        is_on.store(false, Relaxed);
        end
    });
    let seen = seen.into_inner().unwrap();
    let last = seen.last().unwrap();
    let settled = seen.iter().rev().find(|l| l.0 > end && l.2 != last.2).map_or(end, |l| l.0);
    // The right part hangs at the right edge: how far is it from its place there?
    let rest = last.1.r - last.2[0].unwrap().r;
    let off: Vec<i32> = seen.iter().filter(|l| l.0 < end).filter_map(|l| Some((l.1.r - l.2[0]?.r - rest).abs())).collect();
    let covered = seen.iter().filter(|l| l.2.iter().flatten().any(|p| p.l < l.1.r - 138 - 12 && p.r > l.1.r - 138 - 88)).count();
    let average = off.iter().sum::<i32>() as f64 / off.len() as f64;
    // The window and the parts are looked at one after the other, so a look can fall between the two.
    s.say(average < 15.0 && covered <= 3 && settled - end < 150.0, format!("{name}: {average:.1} px off on average, {} at most, in place {:.0} ms after, over the app's icons {covered} times in {} looks", off.iter().max().unwrap(), settled - end, seen.len()));
}

fn narrower(s: &Stage) {
    // Smaller and smaller: the words go first, then whole parts, but nothing may ever lie over something else.
    for wide in [1500, 1200, 1050, 900, 800, 700, 600, 1500] {
        s.resize(wide);
        wait(300);
        let f = rect(s.app);
        let mut all: Vec<Rect> = s.parts.iter().filter(|h| is_visible(**h)).map(|h| rect(*h)).collect();
        all.sort_by_key(|r| r.l);
        let ok = all.iter().all(|p| p.l >= f.l + 120 && p.r <= f.r - 138 && !(p.r > f.r - 138 - 88 && p.l < f.r - 138 - 12)) && all.windows(2).all(|w| w[0].r <= w[1].l);
        s.say(ok && f.wide() == wide && (wide < 1500 || all.len() == 3), format!("window {wide} wide: {}, nothing over anything", all.iter().map(|r| format!("{}-{}", r.l - f.l, r.r - f.l)).collect::<Vec<_>>().join(" ")));
    }
}

fn room(s: &Stage) {
    // An icon that comes: the overlay makes room.
    let before = s.places();
    let mut more = icons();
    more.spans.push(Span::new(700, 800));
    let is_covered = || s.parts.iter().any(|h| { let (r, f) = (rect(*h), rect(s.app)); is_visible(*h) && r.l < f.l + 800 && r.r > f.l + 700 });
    let was = is_covered();
    s.with(move |d| d.set_taken(more));
    s.sync();
    s.say(was && !is_covered(), "an icon that comes is free at once");
    s.with(|d| d.set_taken(icons()));
    s.sync();
    s.say(s.places() == before, "and once it is gone all is as before");
    // Other words on a button: the row is in its new place as soon as it has its new width.
    let mid = || { let r = rect(s.parts[1]); (r.l + r.r) / 2 };
    let (at, wide) = (mid(), rect(s.parts[1]).wide());
    s.with(|d| d.set_part(Part::Middle, Face { full: Pixels::plain(FULL[1] + 40, 26, [90, 90, 90, 255]), usual_width: Some(FULL[1]), ..face(1) }));
    s.sync();
    let (moved, wider) = ((mid() - at).abs(), rect(s.parts[1]).wide() - wide);
    s.with(|d| d.set_part(Part::Middle, face(1)));
    s.sync();
    s.say(wider == 40 && moved < 3 && s.places() == before, format!("other words on a button: {wider} px wider, {moved} px off its place"));
}

fn hidden_parts(s: &Stage) {
    let before = s.places();
    s.forget();
    s.with(|d| { d.set_part(Part::Right, Face::default()); d.set_part(Part::Middle, Face::default()); });
    s.sync();
    s.say(!is_visible(s.parts[0]) && !is_visible(s.parts[1]) && is_visible(s.parts[2]), "two parts hidden by the person: only the left one stays");
    s.say(s.told().contains(&Event::Shape { part: Part::Right, shape: None }), "and the ui is told");
    s.with(|d| d.toggle_menu(9, anchor(Part::Right), By::Key));
    s.sync();
    s.say(!s.told().iter().any(|e| matches!(e, Event::MenuOpening { .. })), "a menu does not open at a button that is out of sight");
    s.with(|d| d.set_part(Part::Middle, face(1)));
    s.sync();
    s.say(is_visible(s.parts[1]) && !is_visible(s.parts[0]), "one shown again: only that comes back");
    s.with(|d| d.set_part(Part::Right, face(0)));
    s.sync();
    s.say(s.places() == before, "all shown again: just as before");
}

fn menus(s: &Stage) {
    for part in Part::ALL {
        let i = part as usize;
        let mut took = Vec::new();
        let mut is_right = true;
        for _ in 0..4 {
            let from = Instant::now();
            s.with(move |d| d.toggle_menu(i as u32, anchor(part), By::Itself));
            is_right &= until(1000, || s.menu_window().is_some());
            took.push(from.elapsed().as_secs_f64() * 1000.0);
            if let Some(m) = s.menu_window() {
                let (r, p, b) = (rect(m), rect(s.parts[i]), button(part));
                is_right &= r.t == p.t + b.b + 4 && if part == Part::Right { r.r == p.l + b.r } else { r.l == p.l + b.l } && (r.wide(), r.high()) == (300, 400);
            }
            s.with(move |d| d.close_menu(i as u32));
            s.sync();
            is_right &= s.menu_window().is_none();
        }
        let most = took.iter().cloned().fold(0.0, f64::max);
        s.say(is_right && most < 100.0, format!("{part:?}: its menu hangs under its button, opens in {:.0} ms, {most:.0} at most", took.iter().cloned().fold(1e9, f64::min)));
    }
    s.say(!s.count().contains_key("Overlay menu"), "and keeps nothing once closed");
    // It goes along, also when its button does, and takes another size.
    s.with(|d| d.toggle_menu(0, anchor(Part::Right), By::Itself));
    s.sync();
    let gap = |m: HWND| rect(s.parts[0]).l - rect(m).l;
    let Some(m) = s.menu_window() else { return s.say(false, "no menu") };
    let was = gap(m);
    s.move_to(140, 130);
    s.say(until(500, || rect(s.app).l == 140 && rect(m).t == 130 + 9 + 26 + 4) && gap(m) == was, "an open menu goes along with the window");
    s.with(|d| { d.show_menu(0, Pixels::plain(200, 100, [1, 1, 1, 255])); d.move_menu(0, Anchor { button: Rect::new(150, 0, 190, 26), ..anchor(Part::Right) }); });
    let r = rect(m);
    s.say((r.wide(), r.high()) == (200, 100) && r.r == rect(s.parts[0]).l + 190, "and has the new size and button at once");
    s.resize(500);
    s.say(until(800, || s.menu_window().is_none()), "no room for its part: it closes");
    s.resize(1500);
    s.move_to(100, 100);
    until(800, || s.seen() == 3 && rect(s.parts[0]).t == 109);
}

fn snap_bar(s: &Stage) {
    wait(200);
    let before = s.places();
    // Nothing of the overlay may float there, and it comes back as it was.
    s.with(|d| d.toggle_menu(0, anchor(Part::Right), By::Itself));
    s.sync();
    s.forget();
    SNAP.store(2, Relaxed);
    let is_gone = until(600, || s.seen() == 0 && s.menu_window().is_none());
    s.say(is_gone && s.told().contains(&Event::Shown(false)) && s.told().contains(&Event::MenuClosed { menu: 0 }), "in the snap bar: the overlay and its menus are out of sight");
    SNAP.store(1, Relaxed);
    s.say(until(600, || s.seen() == 3) && s.places() == before, "let go: the overlay is back in its place");
    let mut took = [0.0f64; 2];
    for i in 0..20 {
        SNAP.store(if i % 2 == 0 { 2 } else { 1 }, Relaxed);
        let from = Instant::now();
        // Anything that makes it look: here an icon that comes and goes.
        s.with(move |d| { let mut t = icons(); t.spans.push(Span::new(10 + i % 2, 20)); d.set_taken(t); });
        s.with(|_| {});
        took[i as usize % 2] += from.elapsed().as_secs_f64() * 100.0;
        if s.seen() != if i % 2 == 0 { 0 } else { 3 } { took[i as usize % 2] += 1000.0; }
        wait(10);
    }
    s.say(took[0] < 8.0 && took[1] < 8.0, format!("in and out of the bar 10 times: gone in {:.1} ms, back in {:.1} ms", took[0], took[1]));
    SNAP.store(0, Relaxed);
    s.with(|d| d.set_taken(icons()));
    wait(900);
}

fn is_directly_over(s: &Stage) -> bool {
    let all: Vec<HWND> = top_windows().into_iter().map(|w| w.h).collect();
    let app = all.iter().position(|h| *h == s.app).unwrap();
    app >= 3 && [s.parts[2], s.parts[1], s.parts[0]].iter().zip(&all[app - 3..app]).all(|(a, b)| a == b)
}
fn order(s: &Stage) {
    s.say(is_directly_over(s) && !s.parts.iter().any(|h| is_topmost(*h)), "the parts are directly over the app, and not on top of others");
    s.tell(TO_TOP, 0, 0);
    wait(50);
    let from = Instant::now();
    s.say(until(4600, || is_directly_over(s)), format!("the app raised over them without a word from Windows: back over it after {} ms", from.elapsed().as_millis()));
    s.forget();
    s.tell(NAME, 0, 0);
    s.say(until(500, || s.told().contains(&Event::LookSoon)), "another name of the window: the title bar is to be looked at");
}

fn away(s: &Stage) {
    let id = Some(s.app.0 as u64);
    let before = s.places();
    for (name, go, back) in [("minimized", (SHOW, 6), (SHOW, 9)), ("hidden", (SHOW, 0), (SHOW, 5)), ("on another desktop", (CLOAK, 1), (CLOAK, 0))] {
        s.forget();
        s.tell(go.0, go.1, 0);
        let from = Instant::now();
        let is_gone = until(5000, || s.seen() == 0);
        let gone = from.elapsed().as_millis();
        wait(100);
        let is_told = s.told().contains(&Event::Window(None)) && s.told().contains(&Event::Shown(false));
        s.tell(back.0, back.1, 0);
        let from = Instant::now();
        let is_back = until(5000, || s.seen() == 3 && s.places() == before);
        s.say(is_gone && is_told && is_back && until(300, || s.told().contains(&Event::Window(id))), format!("the app {name}: gone after {gone} ms, back after {} ms", from.elapsed().as_millis()));
        wait(900);
    }
}

fn input(s: &Stage) {
    let p = s.parts[0];
    s.forget();
    for (m, w, x, y) in [(WM_MOUSEMOVE, 0, 5, 6), (WM_MOUSEMOVE, 0, 5, 6), (WM_LBUTTONDOWN, 1, 5, 6), (WM_RBUTTONUP, 0, 7, 8), (0x02A3, 0, 0, 0)] { s.post(p, m, w, x, y); wait(20); }
    let r = rect(p);
    s.post(p, WM_MOUSEWHEEL, (-240i32 as u32 as usize & 0xFFFF) << 16, r.l + 3, r.t + 4);
    s.post(p, WM_HOTKEY, 1, 0, 0);
    wait(50);
    let on = Place::Part(Part::Right, Shape::Full);
    let mut got: Vec<Event> = s.told().into_iter().filter(|e| matches!(e, Event::Mouse { what, .. } if *what != Mouse::Leave)).collect();
    got.dedup(); // No real mouse is there, so Windows tells at once that it left.
    let is_right = matches!(&got[..], [Event::Mouse { on: a, what: Mouse::Move { x: 5, y: 6 } }, Event::Mouse { what: Mouse::Down { x: 5, y: 6, button: Button::Left, .. }, .. },
        Event::Mouse { what: Mouse::Up { x: 7, y: 8, button: Button::Right, .. }, .. }, Event::Mouse { what: Mouse::Wheel { x: 3, y: 4, notches }, .. }, ..] if *a == on && *notches == -2.0);
    s.say(is_right, format!("the mouse is told in the part's own pixels{}", if is_right { String::new() } else { format!(": {got:?}") }));
    s.say(!s.told().contains(&Event::Shortcut(0)), "a shortcut that nobody asked for is none");
    s.post(p, WM_LBUTTONUP, 0, 5, 6);
    wait(50);
    s.forget();
    for (m, w, x, y) in [(WM_LBUTTONDOWN, 1, 5, 6), (WM_MOUSEMOVE, 1, -60, 7), (0x02A3, 0, 0, 0), (WM_LBUTTONUP, 0, -61, 8)] { s.post(p, m, w, x, y); wait(20); }
    let told = s.told();
    let at = |what: &dyn Fn(&Mouse) -> bool| told.iter().position(|e| matches!(e, Event::Mouse { on: a, what: w } if *a == on && what(w)));
    let (moved, up, left) = (at(&|w| *w == Mouse::Move { x: -60, y: 7 }), at(&|w| matches!(w, Mouse::Up { x: -61, y: 8, .. })), at(&|w| *w == Mouse::Leave));
    s.say(moved.is_some() && moved < up && left.is_none_or(|l| Some(l) > up), format!("a button that is held can be dragged out of its part: {told:?}"));
    let there = rect(p);
    s.with(move |d| assert_eq!(d.part_at(Part::Right), Some(there)));
    s.with(|d| d.set_shortcuts(vec![Combo::parse("Ctrl+Alt+G")], false));
    s.post(p, WM_HOTKEY, 1, 0, 0);
    s.say(until(300, || s.told().contains(&Event::Shortcut(0))), "a shortcut is told by its place in the list");
    s.with(|d| d.set_shortcuts(vec![], false));

    s.with(|d| d.toggle_menu(2, anchor(Part::Left), By::Itself));
    s.sync();
    let Some(m) = s.menu_window() else { return s.say(false, "no menu to type in") };
    s.forget();
    for (msg, w) in [(WM_KEYDOWN, 0x1B), (WM_KEYDOWN, 0x25), (WM_KEYDOWN, 0x41), (WM_CHAR, 0x61), (WM_CHAR, 0x08), (WM_CHAR, 0xD83D), (WM_CHAR, 0xDE00), (WM_CHAR, 0xE9)] { s.post(m, msg, w, 0, 0); }
    wait(100);
    let told: Vec<String> = s.told().iter().filter_map(|e| match e { Event::Key { key, .. } => Some(format!("{key:?}")), Event::Text { text, .. } => Some(text.clone()), _ => None }).collect();
    // Key-down of a letter also makes Windows send its text.
    let want = ["Escape", "Left", "a", "\u{1F600}", "é"];
    let mut rest = told.iter();
    s.say(want.iter().all(|w| rest.any(|t| t == w)), format!("keys and text are told, {}", told.join(" ")));
    s.with(|d| { d.set_caret(2, Rect::new(5, 5, 6, 20)); d.set_cursor(Cursor::Text); d.set_tip(Some(Pixels::plain(50, 20, [9, 9, 9, 255]))); });
    let has_tip = s.count().contains_key("Overlay tip");
    s.with(|d| d.set_tip(None));
    s.say(has_tip && !s.count().contains_key("Overlay tip"), "a tip shows and goes");
    s.post(m, WM_CLOSE, 0, 0, 0);
    s.say(until(300, || s.menu_window().is_none()), "a menu that is asked to close does");
    s.post(p, WM_CLOSE, 0, 0, 0);
    wait(50);
    s.say(s.seen() == 3, "a part does not");
    let ask = |h: HWND| unsafe { SendMessageW(h, WM_QUERYENDSESSION, WPARAM(0), LPARAM(0)).0 };
    let free = ask(p);
    s.with(|d| d.hold_log_off(true));
    let held = ask(p);
    s.with(|d| d.hold_log_off(false));
    s.say((free, held, ask(p)) == (1, 0, 1), "holds up a log off only while files are written");
}

fn timers(s: &Stage) {
    s.forget();
    let from = Instant::now();
    s.with(|d| { d.set_timer(5, Duration::from_millis(120)); d.set_timer(6, Duration::from_millis(40)); d.set_timer(7, Duration::from_millis(60)); d.set_timer(6, Duration::from_millis(80)); d.stop_timer(7); });
    let is_first = until(500, || s.told().contains(&Event::Timer(6))).then(|| from.elapsed().as_millis());
    let is_second = until(500, || s.told().contains(&Event::Timer(5))).then(|| from.elapsed().as_millis());
    s.say(is_first.is_some_and(|t| (78..110).contains(&t)) && is_second.is_some_and(|t| (118..150).contains(&t)) && !s.told().contains(&Event::Timer(7)), format!("timers of 80 and 120 ms: {is_first:?} {is_second:?}, a stopped one is not heard"));
    let (n, from) = (Arc::new(Mutex::new(0)), Instant::now());
    for _ in 0..30 { s.with(|d| d.set_timer(8, Duration::from_millis(10))); let had = s.told().iter().filter(|e| **e == Event::Timer(8)).count(); until(200, || s.told().iter().filter(|e| **e == Event::Timer(8)).count() > had); *n.lock().unwrap() += 1; }
    let each = from.elapsed().as_secs_f64() * 1000.0 / 30.0;
    s.say(each < 14.5, format!("timers of 10 ms take {each:.1} ms each"));
}

/// Another app, for which this overlay is not: it stays with its own.
fn stays(s: &Stage) {
    use overlay_platform::testing::FRONT;
    std::fs::copy(std::env::current_exe().unwrap(), &s.other.0).unwrap();
    let before = s.places();
    let two = start(&s.other.0.to_string_lossy(), "--as-app", &s.other.1);
    let window = || top_windows().into_iter().find(|w| w.pid == two.pid && w.title == "Test - Claude" && w.is_visible).map(|w| w.h);
    s.say(until(5000, || window().is_some()), "a second app opens");
    let Some(h) = window() else { two.stop(); return };
    unsafe { _ = PostMessageW(h, PLACE, WPARAM(300), LPARAM(250)); }
    s.forget();
    FRONT.store(h.0 as isize, Relaxed);
    wait(4500);
    s.say(s.places() == before && !s.told().iter().any(|e| matches!(e, Event::Window(_))), "nothing moves when that one comes to the front");
    // An overlay of its own, in the same program: both show at once, each on its own app.
    let (mine, target) = (std::process::id(), Target { program: s.other.0.file_name().unwrap().to_string_lossy().into_owned(), ..Target::antigravity() });
    let (is_over, told) = (Arc::new(std::sync::atomic::AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
    let (over, heard) = (is_over.clone(), told.clone());
    let own = std::thread::spawn(move || run(Options { grace: Duration::from_secs(2), ..Options::new(target) }, move |_| move |e: Event, d: &mut dyn Desk| {
        if e == Event::Start { for (i, p) in Part::ALL.into_iter().enumerate() { d.set_part(p, face(i)); } }
        if e == Event::AppEnded { over.store(true, Relaxed); d.quit(); }
        heard.lock().unwrap().push(e);
    }));
    let theirs = || top_windows().into_iter().filter(|w| w.pid == mine && w.is_visible && !s.parts.contains(&w.h)).map(|w| rect(w.h)).collect::<Vec<_>>();
    let is_on = || { let (f, all) = (rect(h), theirs()); all.len() == 3 && all.iter().all(|r| r.l >= f.l && r.r <= f.r && r.t >= f.t && r.b <= f.t + 60) };
    s.say(until(5000, is_on) && s.places() == before && s.seen() == 3, format!("the overlay of the second app sits there, and this one stays: {:?}", theirs()));
    s.with(|d| d.toggle_menu(2, anchor(Part::Left), By::Itself));
    s.say(until(1000, || s.menu_window().is_some()) && !told.lock().unwrap().iter().any(|e| matches!(e, Event::MenuOpening { .. })), "a menu here opens only here");
    s.with(|d| d.close_menu(2));
    s.sync();
    s.forget();
    unsafe { _ = PostMessageW(h, END, WPARAM(0), LPARAM(0)); }
    s.say(until(10_000, || is_over.load(Relaxed)) && own.join().is_ok_and(|r| r.is_ok()), "the second app has ended, and its overlay with it");
    FRONT.store(0, Relaxed);
    s.say(until(2000, || theirs().is_empty() && s.places() == before) && !s.told().contains(&Event::AppEnded), "which leaves this one as it was");
}

fn ends(s: &Stage) {
    s.forget();
    s.tell(END, 0, 0);
    let from = Instant::now();
    s.say(until(600, || s.seen() == 0), format!("the app has ended: out of sight after {} ms", from.elapsed().as_millis()));
    let ended = |n: usize| s.told().iter().filter(|e| **e == Event::AppEnded).count() >= n;
    let is_told = until(8000, || ended(1));
    let ms = from.elapsed().as_millis();
    s.say(is_told && ms > 2500, format!("told after {ms} ms, not at once, as it may only update itself"));
    s.say(until(3500, || ended(2)), "and told again while the overlay is still busy");
}
