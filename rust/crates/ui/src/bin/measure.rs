//! How long drawing takes and how much memory it needs. No window is shown.
use overlay_model::time::now;
use overlay_ui::*;
use std::time::Instant;

fn memory() -> f64 {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" { fn GetCurrentProcess() -> isize; fn K32GetProcessMemoryInfo(p: isize, out: *mut [usize; 10], size: u32) -> i32; }
        let mut out = [0usize; 10];
        // SAFETY: `out` has the size that is told; the private bytes are its tenth value.
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut out, 80); }
        return out[9] as f64 / 1e6;
    }
    #[cfg(not(windows))]
    0.0
}
fn main() {
    let scale: f32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1.5);
    let (empty, t) = (memory(), Instant::now());
    let text = Text::new();
    println!("scale {scale}\nfonts opened      {:>8.2} ms", t.elapsed().as_secs_f64() * 1e3);
    let shot = sample::shot(now());
    let bar = Bar { shot: shot.clone(), ideas: "50".into(), ..Default::default() };
    fn go<A: Clone + PartialEq>(name: &str, text: &Text, scale: f32, make: &dyn Fn() -> El<A>) {
        let one = |v: &mut View<A>| { let t = Instant::now(); v.open(text, make(), 0, false); let mut px = vec![0; (v.size().0 * v.size().1 * 4) as usize]; v.draw(text, &mut px, true, 9000); (t.elapsed().as_secs_f64() * 1e3, px) };
        let mut v = View::new(scale);
        let first = one(&mut v).0;
        let mut px = vec![];
        let later = (0..50).map(|_| { let x = one(&mut v); px = x.1; x.0 }).fold(f64::MAX, f64::min);
        let t = Instant::now();
        for _ in 0..200 { v.set(text, make(), 9000); assert!(v.draw(text, &mut px, false, 9000).is_none()); }
        println!("{name:<17} {first:>8.2} ms first {later:>8.2} ms later {:>8.3} ms when nothing changed", t.elapsed().as_secs_f64() * 5.0);
    }
    go("usage button", &text, scale, &|| pill::<()>(&shot, &Theme::DARK, false, false));
    go("right buttons", &text, scale, &|| bar.row(Row::Right, false, &Theme::DARK));
    go("middle buttons", &text, scale, &|| bar.row(Row::Middle, false, &Theme::DARK));
    go("left buttons", &text, scale, &|| bar.row(Row::Left, false, &Theme::DARK));
    println!("memory            {:>8.2} MB", memory() - empty);
    let lists = Lists::default();
    go("usage list", &text, scale, &|| usage(&shot, &lists, &Theme::DARK, &Clock::system()));
    go("Logistics", &text, scale, &|| logistics(&shot, &lists, &Theme::DARK, &Clock::system()));
    println!("memory            {:>8.2} MB", memory() - empty);
    go("emoji and more", &text, scale, &|| overlay_ui::text::<()>("👩‍👩‍👧 日本語 שלום مرحبا हिन्दी 🎉", Color::WHITE, 12.0));
    println!("memory            {:>8.2} MB, of {:.2} in all", memory() - empty, memory());
}
