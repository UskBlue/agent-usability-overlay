//! The same overlay button pressed again and again: does anything flicker?
mod common;
use common::*;
use overlay_platform::{testing::FRONTS, *};
use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, thread, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, UI::{HiDpi::*, WindowsAndMessaging::*}};

fn main() { common::main("flicker", 90, checks); }

const NAMES: [&str; 3] = ["right", "middle", "left"];

/// Presses the button as a mouse would, and waits until it counted.
fn press(s: &Stage, i: usize) -> bool {
    let was = s.open().is_some();
    let before = s.ui.lock().unwrap().clicks.len();
    s.click(i);
    until(1000, || s.ui.lock().unwrap().clicks.len() > before);
    s.sync();
    was != s.open().is_some()
}

fn checks(s: &Stage) { spam(s); in_a_hurry(s); steady(s); another(s); }

fn spam(s: &Stage) {
    for (i, name) in NAMES.into_iter().enumerate() {
        let (is_on, under, hidden, looks, places) = (AtomicBool::new(true), Mutex::new((0, 0.0f64)), Mutex::new(0), Mutex::new(0), Mutex::new(std::collections::HashSet::new()));
        let (app, parts) = (s.app.0 as isize, s.parts.map(|h| h.0 as isize));
        let (mut wrong, mut late, mut low, mut took) = (0, 0, 0, 0);
        let count = || FRONTS.load(Relaxed);
        let (from, mut quick) = (count(), 0);
        thread::scope(|scope| {
            scope.spawn(|| {
                unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
                let mut since: Option<Instant> = None;
                while is_on.load(Relaxed) {
                    let order: Vec<isize> = top_windows().into_iter().map(|w| w.h.0 as isize).collect();
                    let at = |h: isize| order.iter().position(|o| *o == h);
                    if parts.iter().any(|p| at(*p) > at(app)) {
                        let t = *since.get_or_insert_with(Instant::now);
                        let mut u = under.lock().unwrap();
                        *u = (u.0 + 1, u.1.max(t.elapsed().as_secs_f64() * 1000.0));
                    } else { since = None; }
                    let parts = parts.map(|h| HWND(h as _));
                    if !parts.iter().all(|h| is_visible(*h)) { *hidden.lock().unwrap() += 1; }
                    places.lock().unwrap().insert(parts.map(|h| { let r = rect(h); (r.l, r.r) }));
                    *looks.lock().unwrap() += 1;
                    wait(1);
                }
            });
            // Windows brings the app to the front each time a menu with the keyboard closes. Nothing is in front on a desktop that is not shown, so that is done here.
            let mut had = 0;
            let mut turn = |wrong: &mut i32| {
                let was = s.open().is_some();
                if !was { had = count(); }
                if !press(s, i) { *wrong += 1; }
                if was && count() > had { s.tell(ACTIVATE, 0, 0); }
            };
            for _ in 0..20 {
                turn(&mut wrong);
                let (n, at) = (count(), Instant::now());
                wait(90);
                if count() > n && at.elapsed().as_millis() > 280 { late += 1; } // On a busy PC a press can take too long to be a quick one.
            }
            quick = count() - from - late;
            wait(400);
            if s.open().is_some() { s.with(move |d| d.close_menu(i as u32)); wait(300); }
            let slow = count();
            for _ in 0..6 {
                turn(&mut wrong);
                let not_on_top = || s.parts.iter().filter(|h| !is_topmost(**h)).count();
                if s.open().is_some() { low += not_on_top(); }
                wait(450);
                if s.open().is_some() { low += 100 * not_on_top(); }
            }
            took = count() - slow;
            wait(500);
            is_on.store(false, Relaxed);
        });
        let (under, hidden, looks, places) = (under.into_inner().unwrap(), hidden.into_inner().unwrap(), looks.into_inner().unwrap(), places.into_inner().unwrap());
        s.say(under.0 == 0 && hidden == 0 && wrong == 0 && places.len() == 1 && low == 0, format!("{name} pressed 26 times: under the app in {} of {looks} looks, {:.0} ms at most; hidden {hidden}, wrong {wrong}, places {places:?}, not on top {low}", under.0, under.1));
        s.say(quick == 0 && took == 3, format!("{name}: the menu took the keyboard {quick} times in 20 quick presses, {took} times in 3 slow openings"));
        s.say(!s.parts.iter().any(|h| is_topmost(*h)), format!("{name}: the parts are not left on top of other apps"));
    }
}

/// Clicks that come whether or not the overlay keeps up, as from a real mouse: they may not pile up and go on after the last one.
fn in_a_hurry(s: &Stage) {
    for is_slow in [false, true] {
        for (i, name) in NAMES.into_iter().enumerate() {
            let count = if is_slow { 40 } else { 41 };
            { let mut u = s.ui.lock().unwrap(); u.slow = Duration::from_millis(if is_slow { 150 } else { 0 }); u.opens = 0; u.clicks.clear(); u.last_turn = None; }
            wait(500);
            let cpu = worked();
            let mut last = Instant::now();
            for _ in 0..count { last = Instant::now(); s.click(i); wait(50); }
            until(8000, || s.ui.lock().unwrap().clicks.len() == count);
            wait(700);
            let cpu = worked() - cpu;
            let (opens, turned) = { let mut u = s.ui.lock().unwrap(); u.slow = Duration::ZERO; (u.opens, u.last_turn) };
            let after = turned.map_or(-1, |t| t.saturating_duration_since(last).as_millis() as i64);
            let is_open = s.open().is_some();
            s.with(move |d| d.close_menu(i as u32));
            wait(100);
            s.say((is_slow || opens >= 13) && after < if is_slow { 700 } else { 150 } && is_open == !is_slow,
                format!("{name}{} clicked {count} times, 20 a second: opened {opens} times; done {after} ms after the last; {} at the end; {cpu:.0} ms of processor time", if is_slow { ", slow to open," } else { "" }, if is_open { "open" } else { "closed" }));
        }
    }
}

/// At the pace of a person in a hurry every click does something, at once.
fn steady(s: &Stage) {
    for (i, name) in NAMES.into_iter().enumerate() {
        let mut dead = 0;
        for _ in 0..12 { let was = s.open(); s.click(i); wait(20); if s.open() == was { dead += 1; } wait(130); }
        s.with(move |d| d.close_menu(i as u32));
        wait(100);
        s.say(dead == 0, format!("{name} clicked every 150 ms: {dead} of 12 clicks did nothing"));
    }
}

/// Another menu while one is open: only the last one stays.
fn another(s: &Stage) {
    for ms in [90, 450] {
        s.click(0);
        wait(ms);
        s.forget();
        s.click(2);
        wait(450);
        let menus = top_windows().iter().filter(|w| w.title == "Overlay menu").count();
        s.say(s.open() == Some(2) && menus == 1 && s.told().contains(&Event::MenuClosed { menu: 0 }), format!("another menu opened after {ms} ms: the first one closes"));
        s.with(|d| d.close_menu(2));
        wait(100);
    }
    // One that opens by itself leaves the keyboard where it is; a shortcut's takes it at once.
    let n = FRONTS.load(Relaxed);
    s.with(|d| d.toggle_menu(1, anchor(Part::Middle), By::Itself));
    wait(450);
    let itself = FRONTS.load(Relaxed) - n;
    s.with(|d| d.close_menu(1));
    s.with(|d| d.toggle_menu(1, anchor(Part::Middle), By::Key));
    s.sync();
    s.say((itself, FRONTS.load(Relaxed) - n) == (0, 1), "the keyboard: not for one that opens by itself, at once for a shortcut's");
    // As when the person clicks elsewhere.
    if let Some(m) = s.menu_window() { s.post(m, WM_ACTIVATE, 0, 0, 0); }
    s.say(until(300, || s.open().is_none()), "a menu that loses the keyboard closes");
}
