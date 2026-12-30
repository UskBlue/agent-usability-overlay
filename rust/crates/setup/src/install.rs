//! Installs for the person who runs it, without administrator rights.
use crate::{back, choose::{self, Ai}, files::{self, EXE, LINKING_OFF, OLD, PROGRAM}, find, task, System, Tone::*};
use overlay_model::Trouble;
use std::{path::{Path, PathBuf}, time::Duration};

pub const MOD: &str = "usage-button-feed@usage-button";
pub const MISSING: &str = "Some files are missing. Right-click the zip, choose Extract All, and run Install from the new folder.";

#[derive(Debug, Clone)]
pub struct Options {
    /// The folder with "app" and "mod" of the new version.
    pub from: PathBuf,
    /// Puts everything in place, but starts nothing and adds no Windows task.
    pub no_questions: bool,
    /// The AI apps the person chose.
    pub apps: Vec<Ai>,
    /// The apps that can be connected at all: choose::READY, but for tests.
    pub ready: Vec<Ai>,
}
impl Default for Options { fn default() -> Self { Options { from: PathBuf::new(), no_questions: false, apps: vec![Ai::Claude], ready: choose::READY.into() } } }

/// True when it is installed.
pub fn install(s: &dyn System, o: &Options) -> bool {
    let places = s.places();
    let (app, exe) = (places.app(), places.exe());
    s.say(Plain, ""); s.say(Title, overlay_model::NAME); s.say(Plain, "");

    let program = std::fs::read(o.from.join("app").join(EXE)).ok().filter(|p| !p.is_empty());
    let new_mod = o.from.join("mod");
    let (Some(program), true) = (program, new_mod.join("usage-button-feed").is_dir()) else { s.say(Warning, MISSING); return false };
    if !s.is_supported() { s.say(Warning, "This needs 64-bit Windows 10 or 11."); return false; }
    let wants = |ai: Ai| o.apps.contains(&ai) && o.ready.contains(&ai);
    for ai in o.apps.iter().filter(|ai| !o.ready.contains(ai)) { s.say(Warning, &format!("{}: {}", ai.name(), ai.not_yet())); }
    if !choose::ALL.into_iter().any(wants) { s.say(Warning, "There is nothing to install for the apps you chose."); return false; }
    let claude = find::claude_code(&places).filter(|_| wants(Ai::Claude));
    let antigravity = find::antigravity(&places);
    let connects = wants(Ai::Antigravity) && antigravity.is_some();
    if wants(Ai::Antigravity) && !connects { s.say(Warning, "Antigravity was not found on this PC."); }
    if wants(Ai::Claude) && claude.is_none() {
        s.say(Warning, "Claude Code was not found on this PC.");
        s.say(Plain, "Open the Claude app, go to the Code tab, start one chat there, and then run Install again.");
    }
    if claude.is_none() && !connects { return false; }

    s.say(Plain, "1 of 3  Putting the overlay in place...");
    let found = find::installed(s);
    let before = found.clone().filter(|f| files::is_from_before(f));
    let elsewhere = found.clone().filter(|f| !find::is_same(f, &app));
    let was_on = back::stop(s, &[&app, found.as_deref().unwrap_or(&app)]);
    let put = || -> std::io::Result<()> {
        s.make_folder(&app)?;
        if let Some(from) = &before { back::keep(s, from, &app)?; }
        if let Some(from) = &elsewhere { back::carry(s, from, &app)?; }
        // Linking with another PC is off until the person turns it on.
        if found.is_none() { s.write(&app.join(LINKING_OFF), b"")?; }
        s.delete_folder(&places.mod_folder())?;
        files::copy_folder(s, &new_mod, &places.mod_folder())?;
        files::replace(s, &program, &app)?;
        for name in &PROGRAM[1..] { let _ = s.delete(&app.join(name)); } // The C# version's own files. The copy has them.
        Ok(())
    };
    if let Err(e) = put() {
        s.say(Warning, &format!("The overlay could not be put in place: {}.", files::words(e)));
        // As it was: the one from before is still whole.
        if let Some(from) = found.filter(|_| was_on) { let _ = s.start(&from.join(EXE), "", &from); }
        return false;
    }

    s.say(Plain, if claude.is_some() { "2 of 3  Adding the mod that reads your limits..." } else { "2 of 3  Adding the plugin for Antigravity..." });
    let is_fed = claude.as_ref().map(|c| add_mod(s, c));
    // The overlay itself knows what goes in there, and also sets the helper that waits for Antigravity.
    let is_connected = connects && !o.no_questions && s.run(&exe, &["--connect", "Antigravity"]).is_ok;

    s.say(Plain, "3 of 3  Starting it...");
    for link in places.old_links() { let _ = s.delete(&link); }
    let has_link = s.save_link(&places.menu_link(), &exe, "").is_ok();
    let _ = s.delete(&places.start_link()); // Not with Windows, as an earlier version could.
    let mut is_started = false;
    if !o.no_questions {
        is_started = claude.is_some() && s.add_task(task::NAME, &task::xml(&exe, &s.user())).is_ok() && s.is_claude_packaged();
        if !start(s, &app) { return went_wrong(s, &app, before.is_some()); }
        let _ = s.delete(&app.join(OLD));
    }
    let waits = !o.no_questions && antigravity.is_some() && (is_connected || places.wait_link().is_file()) && wait_for_antigravity(s, &app).is_ok();

    s.say(Plain, "");
    match is_fed {
        Some(true) => {
            s.say(Good, "Done. Look at the top of the Claude window.");
            s.say(Plain, "Your limits show once a NEW Code chat has replied. Chats already open do not have the mod.");
        }
        Some(false) => {
            s.say(Warning, "The overlay works, but the mod could not be added, so it cannot show your limits or send prompts.");
            s.say(Plain, "Your Claude app is probably older than the mod needs. Update Claude, then run Install again.");
        }
        None => {}
    }
    if is_connected { s.say(Good, "Antigravity is connected. Chats show there after their next message."); s.say(Plain, "For your limits there, install Google's Antigravity CLI and sign in to it once."); }
    else if connects && !o.no_questions { s.say(Warning, "The plugin could not be added to Antigravity. Open Antigravity once, then run Install again."); }
    if is_started { s.say(Plain, "It starts when Claude starts, and closes when Claude closes."); }
    else if claude.is_some() && !o.no_questions { s.say(Warning, "It could not be set to start with Claude on this PC. Start it from the Start menu."); }
    if waits { s.say(Plain, "Windows does not write down when Antigravity starts. So a small helper starts with Windows, looks for Antigravity every few seconds, and then starts the overlay."); }
    else if is_connected { s.say(Plain, "It could not be set to start with Antigravity."); }
    else if antigravity.is_some() && !connects && !o.no_questions && o.ready.contains(&Ai::Antigravity) { s.say(Plain, "Antigravity is on this PC too. To connect it, click Connect Antigravity in the Usage menu."); }
    if let Some(from) = &elsewhere { s.say(Plain, &format!("Your settings came along from {}. That folder is no longer used.", from.display())); }
    if back::can_go_back(&app) { s.say(Plain, "To go back to the version from before, run: overlay-setup go-back"); }
    if has_link { s.say(Plain, &format!("If the overlay is not running, find \"{}\" in the Start menu.", overlay_model::NAME)); }
    s.say(Plain, "");
    true
}

/// Through Claude's own plugin commands. False when Claude does not list the mod after that.
fn add_mod(s: &dyn System, claude: &Path) -> bool {
    let places = s.places();
    let (folder, feed) = (places.mod_folder(), places.mod_folder().join("usage-button-feed"));
    let run = |args: &[&str]| s.run(claude, args);
    if !run(&["plugin", "validate", &feed.to_string_lossy()]).is_ok { return false; }
    // One that Claude knows from another folder would stay there, with the mod of then.
    if find::marketplace(&places).is_some_and(|at| !find::is_same(&at, &folder)) { run(&["plugin", "marketplace", "remove", "usage-button"]); }
    if !run(&["plugin", "marketplace", "add", &folder.to_string_lossy()]).is_ok { run(&["plugin", "marketplace", "update", "usage-button"]); }
    run(&["plugin", "install", MOD, "--scope", "user"]);
    run(&["plugin", "update", MOD]);
    run(&["plugin", "list"]).out.contains(MOD)
}

/// Starts it, and looks whether it stays up: it takes far longer than this to find that its app is closed.
fn start(s: &dyn System, app: &Path) -> bool { s.start(&app.join(EXE), "", app).is_ok_and(|id| s.wait_for(id, Duration::from_secs(3)).is_none()) }

/// `is_first`: the one from before is the C# version, which is more than one file.
fn went_wrong(s: &dyn System, app: &Path, is_first: bool) -> bool {
    back::stop(s, &[app]);
    let is_back = if is_first { back::put_first_back(s, app).is_ok() } else { files::put_back(s, app) };
    let is_on = is_back && start(s, app);
    s.say(Plain, "");
    s.say(Warning, if is_on { "The new version could not start on this PC. The version from before is back and runs." } else if is_back { "The new version could not start on this PC. The version from before is back. Start it from the Start menu." } else { "The overlay could not start on this PC." });
    false
}

/// Windows writes nothing down when Antigravity starts, so a small helper starts with Windows and waits for it.
pub fn wait_for_antigravity(s: &dyn System, app: &Path) -> Result<(), Trouble> {
    let args = "--wait Antigravity";
    s.save_link(&s.places().wait_link(), &app.join(EXE), args)?;
    s.start(&app.join(EXE), args, app).map(drop)
}
/// From the next start of Windows on. A helper that runs now goes on until then.
pub fn stop_waiting(s: &dyn System) -> std::io::Result<()> { s.delete(&s.places().wait_link()) }
