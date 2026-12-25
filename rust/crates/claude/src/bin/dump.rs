//! Prints what the reader makes of a set of folders, and how long it takes: dump <home> <local> <roaming> <data folder>.
//! With "all" behind that, also names, files and what other PCs would get. With "walks", only what earlier GalleryWalks took.
use overlay_claude::{answer, ClaudeReader};
use overlay_model::Provider;
use std::time::Instant;

/// How long this program was at work, in ms, on all its threads. 0 where that is not known.
#[cfg(windows)]
fn cpu() -> f64 {
    #[link(name = "kernel32")]
    extern "system" { fn GetCurrentProcess() -> isize; fn GetProcessTimes(p: isize, made: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> i32; }
    let (mut a, mut b, mut kernel, mut user) = (0, 0, 0, 0);
    // SAFETY: four places of the 8 bytes it writes.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut kernel, &mut user); }
    (kernel + user) as f64 / 1e4
}
#[cfg(not(windows))]
fn cpu() -> f64 { 0.0 }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [home, local, roaming, data, more @ ..] = &a[..] else { eprintln!("dump <home> <local> <roaming> <data folder> [all]"); std::process::exit(2) };
    if more.iter().any(|m| m == "walks") {
        let (t, mut w) = (Instant::now(), overlay_claude::walks::Walks::default());
        for w in w.find(home.as_ref(), None, overlay_model::time::now()).walks { println!("{w:?}"); }
        println!("{:?}, and again {:?}", t.elapsed(), { let t = Instant::now(); w.find(home.as_ref(), None, overlay_model::time::now()); t.elapsed() });
        return;
    }
    let mut reader = ClaudeReader::new(home, local, roaming, data);
    let (c, t) = (cpu(), Instant::now());
    let mut shot = reader.read(&[]);
    let (first, first_cpu) = (t.elapsed(), cpu() - c);
    shot.chats.sort_by(|a, b| a.id.cmp(&b.id));
    let word = |b: bool| if b { "True" } else { "False" };
    for c in &shot.chats {
        println!("{}|{}|{}|{}|{:.3}|{}|{}|{}|{}|{}|{}|{}", c.id, c.tokens, c.window_tokens, c.total_tokens, c.window_cost, c.last_at, c.percent.map_or(String::new(), |p| p.to_string()), word(c.is_open), word(c.is_waiting),
            word(c.can_take_own), c.project_id.as_deref().unwrap_or(""), c.doing.join(";").replace(['\r', '\n'], " "));
    }
    if more.first().is_some_and(|m| m == "all") {
        println!("{}", answer(&shot));
        for c in &shot.chats { println!("chat|{}|{}|{}|{}", c.id, c.color, c.app_id.as_deref().unwrap_or(""), c.folder.as_deref().unwrap_or("")); }
        for f in &shot.files { println!("file|{}|{}|{}|{}", f.path, f.at, word(f.is_made), f.chats.join(",")); }
        for c in &shot.known { println!("known|{}|{}|{}", c.id, c.title, c.last_at); }
        println!("full|{:?}", shot.full_at);
        return;
    }
    println!("first read {:.1} ms, {first_cpu:.0} ms cpu, {} chats, {} files", first.as_secs_f64() * 1e3, shot.chats.len(), shot.files.len());
    let (c, t) = (cpu(), Instant::now());
    for _ in 0..100 { reader.read(&[]); }
    println!("next reads {:.3} ms, {:.3} ms cpu", t.elapsed().as_secs_f64() * 10.0, (cpu() - c) / 100.0);
}
