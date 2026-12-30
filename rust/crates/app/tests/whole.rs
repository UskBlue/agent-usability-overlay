//! The whole overlay on a pretend app's window, on a desktop that is never shown: real windows, real clicks, made-up chats.
#[cfg(windows)]
#[path = "../../platform/tests/common/mod.rs"]
mod common;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() { on_windows::main() }

#[cfg(windows)]
mod on_windows {
use super::common::{self, app_name, is_visible, memory, rect, top_windows, until, wait, worked};
use overlay_app::{Core, Outside, Vault, Watching};
use overlay_model::{time, App, Chat, Limit, Provider, Snapshot, Trouble};
use overlay_platform::{run, Desk, Event, Options, Part, Target};
use overlay_titlebar::{Look, Span};
use overlay_ui::Menu;
use std::{cell::RefCell, fs, io::Write, path::PathBuf, process::exit, sync::{Arc, Mutex}, thread, time::Instant};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

const ALL: [Menu; 10] = [Menu::Usage, Menu::Logistics, Menu::Walk, Menu::New, Menu::Saves, Menu::Mine, Menu::Settings, Menu::Sync, Menu::Project, Menu::Report];

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--as-overlay") { overlay(&args[1], PathBuf::from(&args[2])); } else { common::main("whole", 100, |_| ()); }
}

struct Told(Snapshot);
impl Provider for Told { fn app(&self) -> App { App::Claude } fn read(&mut self, _: &[serde_json::Value]) -> Snapshot { self.0.clone() } }

fn chats(folder: &str) -> Snapshot {
    let all: Vec<Chat> = (0..30).map(|i| Chat {
        app: App::Claude, id: format!("chat{i}"), title: format!("Chat {i}"), color: "#4C8DF6".into(), folder: Some(folder.into()), project: Some("Shop".into()), percent: Some(3), tokens: 50_000, last_at: time::now(), ..Default::default()
    }).collect();
    let mut shot = Snapshot::default();
    shot.limits.push(Limit { kind: "five_hour".into(), percent: 40.0, resets_at: Some(time::now() + time::HOUR) });
    (shot.chats, shot.known) = (all.clone(), all);
    shot
}

type Places = Arc<Mutex<Vec<Option<(Part, i32, i32)>>>>;

fn overlay(id: &str, said: PathBuf) {
    let dir = said.parent().unwrap().join("work");
    let folder = dir.join("projects").join("Shop");
    for d in [&folder, &dir.join("data"), &dir.join("home")] { fs::create_dir_all(d).unwrap(); }
    fs::write(folder.join("index.html"), "one").unwrap();
    let no = || Trouble::new("no");
    let outside = Outside {
        app: App::Claude, reader: Box::new(Told(chats(&folder.to_string_lossy()))), together: Default::default(), plugin: Arc::new(|_| Ok(())), paths: overlay_actions::Paths::below(&dir), open: Box::new(|_| true), title: Box::new(|_| "Chat 0 - Claude".into()), is_in_front: Box::new(|_| true), is_shift: Box::new(|| false), make_project: Arc::new(|_, _| overlay_titlebar::project::Made::No), ask_project: Arc::new(|_, _, _| (overlay_titlebar::chat::Asked::Elsewhere, String::new())),
        project_here: Arc::new(|_| None), fire: Arc::new(|_, _, _| overlay_net::fire::Fired::NotNow), vault: Vault { seal: |_| None, open: |_| None },
        watch: Box::new(|on_look| {
            let on_look = RefCell::new(on_look);
            Box::new(move |w| if let Watching::At(_, Some(id)) = w {
                let taken = vec![Span::new(60, 120), Span::new(1274, 1306), Span::new(1318, 1350)];
                on_look.borrow_mut()(Look { window: id as _, title: "Chat 0 - Claude".into(), is_read: true, wide: 1500, taken, names: vec!["Chat 0".into()], ..Default::default() });
            })
        }),
        download: Arc::new(move |_| Err(no())), published: Arc::new(move || Err(no())), update: Arc::new(|| Ok(false)), can_update: false, bad_version: 0, hand_over: Box::new(|| None), stands: Box::new(|| ()), walked: Arc::new(|_| Default::default()), pcs: None, is_updated: false, tries: false,
    };
    let mut target = Target::claude();
    target.program = app_name(id);
    let places: Places = Default::default();
    let told = places.clone();
    let said = Arc::new(Mutex::new(fs::File::create(said).unwrap()));
    let on_panic = said.clone();
    std::panic::set_hook(Box::new(move |p| { if let Ok(mut f) = on_panic.lock() { _ = writeln!(f, "FAIL {p}"); } }));
    run(Options::new(target), move |waker| {
        thread::spawn(move || { checks(&places, &said, &folder); exit(0); });
        let mut core = Core::new(outside, waker);
        move |event: Event, desk: &mut dyn Desk| {
            core.on(event, desk);
            *told.lock().unwrap() = ALL.iter().map(|m| core.button_of(*m, desk)).collect();
        }
    }).unwrap();
}

fn checks(places: &Places, said: &Mutex<fs::File>, folder: &std::path::Path) {
    let say = |ok: bool, words: String| { _ = writeln!(said.lock().unwrap(), "{} {words}", if ok { "ok  " } else { "FAIL" }); };
    let mine = std::process::id();
    let parts = || top_windows().into_iter().filter(|w| w.pid == mine && w.is_visible && ["Claude usage", "Claude buttons", "Claude sync"].contains(&w.title.as_str())).collect::<Vec<_>>();
    let there = until(10_000, || parts().len() == 3 && places.lock().unwrap().iter().filter(|p| p.is_some()).count() == ALL.len());
    say(there, format!("all three parts and all buttons show: {:?}", places.lock().unwrap()));
    if !there { return; }
    wait(1500);
    let app = top_windows().into_iter().find(|w| w.title == "Test - Claude").unwrap().h;
    let a = rect(app);
    let find = |part: Part| { let name = match part { Part::Right => "Claude usage", Part::Middle => "Claude buttons", Part::Left => "Claude sync" }; parts().into_iter().find(|w| w.title == name).map(|w| w.h) };
    let mut spots: Vec<_> = parts().iter().map(|w| rect(w.h)).collect();
    spots.sort_by_key(|r| r.l);
    say(spots.windows(2).all(|w| w[0].r <= w[1].l) && spots[0].l >= a.l + 120 && spots[2].r <= a.r - 226, format!("in the free room, none over another: {spots:?}"));
    let post = |h: HWND, m: u32, x: i32, y: i32| unsafe { _ = PostMessageW(h, m, WPARAM(0), LPARAM(((y as isize) << 16) | (x as isize & 0xFFFF))); };
    let click = |n: usize| {
        let Some((part, x, y)) = places.lock().unwrap()[n] else { return };
        let Some(h) = find(part) else { return };
        for m in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] { post(h, m, x, y); }
    };
    let menu = || top_windows().into_iter().find(|w| w.pid == mine && w.title == "Overlay menu" && w.is_visible).map(|w| w.h);
    let mut took = vec![];
    for round in ["first", "again"] {
        for (n, name) in ALL.iter().enumerate() {
            let from = Instant::now();
            click(n);
            let is_open = until(3000, || menu().is_some());
            let ms = from.elapsed().as_secs_f64() * 1000.0;
            wait(250);
            let r = menu().map(rect);
            took.push(ms);
            say(is_open && r.is_some_and(|r| r.r - r.l > 200 && r.b - r.t > 40 && r.t >= a.t), format!("{name:?} opens, {round}: {ms:.0} ms, {r:?}"));
            wait(500); // Two quick clicks are something else.
            click(n);
            say(until(3000, || menu().is_none()), format!("{name:?} closes"));
            wait(550);
        }
    }
    // One slow opening is the PC being busy; menus that are slow as a rule are not.
    took.sort_by(f64::total_cmp);
    let usual = took[took.len() / 2];
    say(usual < 200.0, format!("menus usually open in {usual:.0} ms, the slowest in {:.0}", took[took.len() - 1]));
    // From one menu straight to the next.
    click(0);
    until(2000, || menu().is_some());
    wait(600);
    click(2);
    wait(600);
    say(top_windows().iter().filter(|w| w.pid == mine && w.title == "Overlay menu" && w.is_visible).count() == 1, "one menu at a time".into());
    click(2);
    until(2000, || menu().is_none());
    // A list dragged off its button stays, above the app and also without it, until its button is clicked.
    wait(600);
    click(0);
    until(3000, || menu().is_some());
    wait(500);
    let torn = menu().unwrap();
    let at = rect(torn);
    let middle = (at.r - at.l) / 2;
    for (m, x, y) in [(WM_MOUSEMOVE, middle, 7), (WM_LBUTTONDOWN, middle, 7), (WM_MOUSEMOVE, middle - 60, 47)] { post(torn, m, x, y); wait(100); }
    post(torn, WM_MOUSEMOVE, middle - 40, 17);
    wait(100);
    post(torn, WM_LBUTTONUP, middle, 7);
    wait(700);
    let now = rect(torn);
    say(is_visible(torn) && (now.l - at.l, now.t - at.t) == (-100, 50), format!("dragged off its button: moved {} and {}", now.l - at.l, now.t - at.t));
    click(1);
    say(until(3000, || top_windows().iter().filter(|w| w.pid == mine && w.title == "Overlay menu" && w.is_visible).count() == 2), "another menu opens beside it".into());
    wait(500);
    click(1);
    wait(600);
    unsafe { _ = PostMessageW(app, common::SHOW, WPARAM(SW_MINIMIZE.0 as usize), LPARAM(0)); }
    say(until(3000, || parts().is_empty()) && is_visible(torn) && common::is_topmost(torn), "it stays while the app is minimized".into());
    unsafe { _ = PostMessageW(app, common::SHOW, WPARAM(SW_RESTORE.0 as usize), LPARAM(0)); }
    until(6000, || parts().len() == 3);
    wait(700);
    click(0);
    say(until(3000, || menu().is_none()), "its button puts it away".into());
    wait(600);
    // Every other menu the same.
    for (n, name) in ALL.iter().enumerate().skip(1) {
        click(n);
        until(3000, || menu().is_some());
        wait(400);
        let Some(h) = menu() else { say(false, format!("{name:?} opens to be dragged off")); continue };
        let (at, x) = (rect(h), 180);
        for (m, x, y) in [(WM_MOUSEMOVE, x, 7), (WM_LBUTTONDOWN, x, 7), (WM_MOUSEMOVE, x - 60, 57), (WM_LBUTTONUP, x, 7)] { post(h, m, x, y); wait(60); }
        wait(200);
        let now = rect(h);
        say(is_visible(h) && common::is_topmost(h) && (now.l - at.l, now.t - at.t) == (-60, 50), format!("{name:?} dragged off its button: moved {} and {}", now.l - at.l, now.t - at.t));
        if *name == Menu::New {
            // A desktop that is never shown gives no window the keyboard, so what counts is that it is asked for: by the text box only.
            let fronts = || overlay_platform::testing::FRONTS.load(std::sync::atomic::Ordering::Relaxed);
            let press = |y: i32| for m in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] { post(h, m, 100, y); };
            let (before, high) = (fronts(), now.b - now.t);
            press(7);
            wait(200);
            let beside = fronts() - before;
            press(high - 109);
            say(until(2000, || fronts() > before) && beside == 0, format!("a text box in it asks for the keyboard, a click beside it does not ({beside})"));
            unsafe { _ = PostMessageW(h, WM_KEYDOWN, WPARAM(0x1B), LPARAM(0)); }
            wait(200);
            say(is_visible(h), "Esc leaves the menu open".into());
        }
        click(n);
        say(until(3000, || menu().is_none()), format!("{name:?}: its button puts it away"));
        wait(550);
    }
    // Follows, hides and comes back.
    let before = rect(find(Part::Right).unwrap());
    unsafe { _ = PostMessageW(app, common::PLACE, WPARAM(300), LPARAM(200)); }
    say(until(2000, || find(Part::Right).is_some_and(|h| { let r = rect(h); r.l - before.l == 200 && r.t - before.t == 100 })), "follows a moved window".into());
    unsafe { _ = PostMessageW(app, common::SHOW, WPARAM(SW_MINIMIZE.0 as usize), LPARAM(0)); }
    say(until(3000, || parts().is_empty()), "gone while minimized".into());
    unsafe { _ = PostMessageW(app, common::SHOW, WPARAM(SW_RESTORE.0 as usize), LPARAM(0)); }
    say(until(6000, || parts().len() == 3), "back again".into());
    say(is_visible(app), "the app itself is still there".into());
    wait(4500);
    let (from, cpu) = (Instant::now(), worked());
    wait(20_000);
    let of_core = (worked() - cpu) / from.elapsed().as_secs_f64() / 10.0;
    say(of_core < 1.0, format!("idle for 20 s, with made-up chats: {of_core:.2}% of a core"));
    say(memory() < 40_000, format!("uses {} KB of memory after every menu", memory()));
    say(fs::read_to_string(folder.join("index.html")).is_ok_and(|t| t == "one"), "the project's files are as they were".into());
    say(true, "end".into());
}
}
