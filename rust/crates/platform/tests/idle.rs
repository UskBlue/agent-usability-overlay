//! What the overlay costs: while nothing happens, and while the window is dragged. The checks themselves only sleep meanwhile.
mod common;
use common::*;
use overlay_platform::testing::WAKES;
use std::{sync::atomic::Ordering::Relaxed, time::Instant};
use windows::Win32::{System::{Threading::*, WindowsProgramming::QueryThreadCycleTime}};

fn main() { common::main("idle", 90, checks); }

fn checks(s: &Stage) {
    let thread = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, s.thread) }.unwrap();
    let cycles = |h| { let mut n = 0u64; unsafe { QueryThreadCycleTime(h, &mut n).unwrap(); } n };
    // How many of these there are in a second, from a thread that does nothing else.
    let (from, n) = (Instant::now(), cycles(unsafe { GetCurrentThread() }));
    while from.elapsed().as_millis() < 200 {}
    let a_second = (cycles(unsafe { GetCurrentThread() }) - n) as f64 / from.elapsed().as_secs_f64();
    wait(3000);
    let measure = |name: &str, most: f64, act: &dyn Fn()| {
        let (from, c, w, cpu) = (Instant::now(), cycles(thread), WAKES.load(Relaxed), worked());
        act();
        let sec = from.elapsed().as_secs_f64();
        let of_core = (cycles(thread) - c) as f64 / a_second / sec * 100.0;
        s.say(of_core < most, format!("{name}, {sec:.0} s: {of_core:.4}% of a core, awake {:.1} times a second, {:.0} ms of processor time in all", (WAKES.load(Relaxed) - w) as f64 / sec, worked() - cpu));
        (WAKES.load(Relaxed) - w) as f64 / sec
    };
    let wakes = measure("idle", 0.1, &|| wait(25_000));
    s.say(wakes < 1.0, "asleep nearly all the time");
    measure("dragged, 100 moves a second", 12.0, &|| for i in 0..500 { s.move_to(100 + i % 200, 100 + i % 90); wait(10); });
    measure("resized, 100 times a second", 12.0, &|| for i in 0..500 { s.resize(1500 - (i % 100) * 5); wait(10); });
    // The app ended: nothing to follow, but its end is told every 3 seconds.
    s.say(memory() < 20_000, format!("uses {} KB of memory", memory()));
}
