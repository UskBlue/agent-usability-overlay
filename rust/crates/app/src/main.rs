#![windows_subsystem = "windows"]
#![cfg_attr(not(windows), allow(unused))]
//! The overlay itself. `overlay_setup::life::Start` lists how it can be started.
use overlay_app::{page, real, Core};
use overlay_model::{time, App, Provider};
use overlay_platform::{run, Desk, Event, Options, Target};
use overlay_setup::{life::{self, Mistakes, Start}};
#[cfg(windows)]
use overlay_setup::windows::Windows;
use std::{cell::{Cell, RefCell}, panic::{catch_unwind, AssertUnwindSafe}, rc::Rc, sync::Mutex};

static MISTAKE: Mutex<String> = Mutex::new(String::new());

#[cfg(not(windows))]
fn main() { eprintln!("The overlay does not work here yet."); }

/// Antigravity's plugin, and the small helper that starts the overlay with Antigravity: both on, or both off.
#[cfg(windows)]
fn plugin(is_on: bool) -> Result<(), overlay_model::Trouble> {
    let bad = |e: std::io::Error| overlay_model::Trouble::new(format!("Antigravity's plugin folder could not be changed: {e}"));
    let (system, gemini) = (Windows::new()?, overlay_antigravity::default_home());
    if !is_on { overlay_setup::install::stop_waiting(&system).map_err(bad)?; return overlay_antigravity::disconnect(&gemini).map_err(bad); }
    let program = std::env::current_exe().map_err(bad)?;
    overlay_antigravity::connect(&gemini, &program).map_err(bad)?;
    // Without the helper it still works whenever the overlay runs.
    let _ = overlay_setup::install::wait_for_antigravity(&system, program.parent().unwrap_or(&program));
    Ok(())
}

#[cfg(windows)]
fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Antigravity tells of its chats, and asks before each call of a model: answered at once, and beside an overlay that runs.
    if args.first().is_some_and(|a| a == "--antigravity-hook") {
        use overlay_actions::caps::{hook, read_stops, stops_file};
        let mut asked = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut asked);
        let paths = overlay_actions::Paths::real();
        overlay_antigravity::hear(&asked, &paths.data.join(overlay_setup::files::NOTES), time::now());
        let said = hook(&asked, &read_stops(&stops_file(&paths, App::Antigravity)), time::now());
        let _ = std::io::Write::write_all(&mut std::io::stdout(), said.as_bytes());
        return;
    }
    // From Install, for who ticked Antigravity there. The same as Connect Antigravity in the Usage menu.
    if let [what, app] = &args[..] { if what == "--connect" { std::process::exit(if app == "Antigravity" && plugin(true).is_ok() { 0 } else { 1 }); } }
    // Beside the others, as the new version also has to know which app it is for.
    let after = args.iter().position(|a| a == "--after").and_then(|at| args.drain(at..(at + 2).min(args.len())).nth(1));
    let start = Start::of(&args);
    let Ok(system) = Windows::new() else { return };
    let s = Rc::new(system);
    let paths = overlay_actions::Paths::real();
    let folder = paths.data.clone();
    match &start {
        Start::Wait(name) => return life::wait_for_app(&*s, &folder, name, || true),
        Start::Sample(to) | Start::Picture(to) => {
            let shot = matches!(start, Start::Picture(_)).then(|| overlay_claude::ClaudeReader::default().read(&[]));
            if page::draw_to(to, shot.as_ref(), &Default::default(), &Default::default(), &overlay_ui::Theme::DARK).is_err() { std::process::exit(1); }
            return;
        }
        _ => {}
    }
    if let Some(id) = &after { life::after(&*s, id); }
    let Some(_one) = life::only_one(&*s) else { return };
    if life::begin(&*s, &folder) {
        // This version kept falling over, and the one before is back in its place.
        let _ = std::fs::write(folder.join("bad-version.txt"), overlay_net::update::VERSION.to_string());
        drop(_one);
        let _ = life::start_new(&*s, &folder);
        return;
    }
    std::panic::set_hook(Box::new(|p| { if let Ok(mut m) = MISTAKE.lock() { *m = p.to_string(); } }));

    // It goes to whichever of the two is in front. The first is only where it begins.
    let (claude, antigravity) = ((App::Claude, Target::claude()), (App::Antigravity, Target::antigravity()));
    let both = match &start {
        Start::With(name) if name.eq_ignore_ascii_case("antigravity") => vec![antigravity, claude],
        Start::With(name) => vec![(App::Claude, Target { program: format!("{name}.exe"), ..Target::claude() })],
        _ => vec![claude, antigravity],
    };
    let (apps, targets): (Vec<App>, Vec<Target>) = both.into_iter().unzip();
    let mut outside = real(&apps, paths);
    outside.plugin = std::sync::Arc::new(plugin);
    let (a, b, f, g) = (s.clone(), s.clone(), folder.clone(), folder.clone());
    outside.hand_over = Box::new(move || life::hand_over(&*a, &f));
    outside.stands = Box::new(move || life::stands(&*b, &g));
    outside.is_updated = after.is_some() && outside.bad_version <= overlay_net::update::VERSION; // Else it is the old one that came back.
    outside.tries = start == Start::Try;

    let mistakes = RefCell::new(Mistakes::default());
    let (c, f) = (s.clone(), folder.clone());
    let is_broken = Rc::new(Cell::new(false));
    let broke = is_broken.clone();
    let done = run(Options::new(targets), move |waker| {
        let mut core = Core::new(outside, waker);
        move |event: Event, desk: &mut dyn Desk| {
            // One mistake must not take all the buttons away. It is written down, and only many in a row end it.
            if catch_unwind(AssertUnwindSafe(|| core.on(event, desk))).is_err() {
                let words = MISTAKE.lock().map(|m| m.clone()).unwrap_or_default();
                if !mistakes.borrow_mut().heard(&*c, &f, time::now(), &words) { broke.set(true); desk.quit(); }
                core.recover();
            }
        }
    });
    // Only a good end is told: after two bad ones, the version from before comes back.
    match done { Err(trouble) => { Mistakes::default().heard(&*s, &folder, time::now(), &trouble.0); } Ok(_) if !is_broken.get() => life::ended(&*s, &folder), Ok(_) => {} }
}
