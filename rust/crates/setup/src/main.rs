//! overlay-setup install | uninstall | go-back, each also with --dry-run, which tells what it would do and changes nothing.
#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use overlay_setup::{back, choose, dry::Dry, install, pick, uninstall, windows::Windows, Options, System, Tone::*};
    const HOW: &str = "overlay-setup install [--ask | --apps claude,antigravity,chatgpt] [--no-questions] [--from FOLDER] [--dry-run]\noverlay-setup uninstall [--dry-run]\noverlay-setup go-back [--dry-run]\n\n--ask           a window asks for the AI apps\n--apps          the AI apps to set it up for; without either, Claude\n--no-questions  put everything in place, but start nothing and add no Windows task\n--from          the folder with \"app\" and \"mod\"; else the one this program is in\n--dry-run       tell what would change, and change nothing";
    let real = match Windows::new() { Ok(w) => w, Err(t) => { eprintln!("{t}"); return 1.into() } };
    let (mut what, mut is_dry, mut asks, mut o) = (None, false, false, Options { from: std::env::current_exe().ok().and_then(|e| e.parent().map(Into::into)).unwrap_or_default(), ..Default::default() });
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some(w @ ("install" | "uninstall" | "go-back")) if what.is_none() => what = Some(w.to_string()),
            Some("--dry-run") => is_dry = true,
            Some("--ask") => asks = true,
            Some("--apps") => match args.next().and_then(|a| choose::list(a.to_str()?)) { Some(all) => o.apps = all, None => { println!("{HOW}"); return 2.into(); } },
            Some("--no-questions") => o.no_questions = true,
            Some("--from") => match args.next() { Some(f) => o.from = f.into(), None => { println!("{HOW}"); return 2.into(); } },
            _ => { println!("{HOW}"); return 2.into(); }
        }
    }
    let dry = Dry(&real);
    let s: &dyn System = if is_dry { &dry } else { &real };
    if is_dry { s.say(Warning, "Only a look: nothing is changed."); }
    if what.as_deref() == Some("install") && asks && !is_dry && !o.no_questions {
        // When there is no screen to ask on, it goes on with Claude.
        match pick::pick(choose::rows(&real.places(), &o.ready)) {
            Ok(Some(apps)) => o.apps = apps,
            Ok(None) => { s.say(Plain, "Nothing was installed."); return 1.into(); }
            Err(_) => {}
        }
    }
    let is_done = match what.as_deref() {
        Some("install") => install(s, &o),
        Some("uninstall") => uninstall(s),
        Some(_) => match back::go_back(s) { Ok(()) => { s.say(Good, "The version from before is back."); true } Err(t) => { s.say(Warning, &format!("{t}.")); false } },
        None => { println!("{HOW}"); return 2.into(); }
    };
    if is_done { 0.into() } else { 1.into() }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode { eprintln!("Not made for this system yet: see LINUX-SETUP.md."); 1.into() }
