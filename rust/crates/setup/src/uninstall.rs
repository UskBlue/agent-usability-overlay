//! Takes the overlay off this PC. Only what Install put there, or the overlay wrote. Save points stay.
use crate::{back, files, find, install::MOD, task, System, Tone::*};
use std::fs;

/// True when everything is gone.
pub fn uninstall(s: &dyn System) -> bool {
    let places = s.places();
    let (app, target) = (places.app(), places.target());
    back::stop(s, &[&app]);
    let mut is_gone = true;
    // Only the task that starts this copy.
    let by_task = s.task(task::NAME).and_then(|x| task::program(&x));
    let is_ours = by_task.as_deref().is_some_and(|p| find::is_same(p, &places.exe()));
    if is_ours { is_gone &= s.remove_task(task::NAME).is_ok(); }
    if let Some(claude) = find::claude_code(&places) {
        s.run(&claude, &["plugin", "uninstall", MOD]);
        s.run(&claude, &["plugin", "marketplace", "remove", "usage-button"]);
    }
    for link in [places.menu_link(), places.start_link(), places.wait_link()].into_iter().chain(places.old_links()) { is_gone &= s.delete(&link).is_ok(); }
    for name in files::all() { is_gone &= s.delete(&app.join(name)).is_ok(); }
    let kept = format!("{}.new", files::BEFORE);
    is_gone &= s.delete(&app.join(format!("{}.exe", files::BEFORE))).is_ok();
    for name in ["hooks.json", "plugin.json"] { is_gone &= s.delete(&places.antigravity_plugin().join(name)).is_ok(); }
    for folder in [app.join(files::NOTES), places.mod_folder(), app.join(files::BEFORE), app.join(kept)] { is_gone &= s.delete_folder(&folder).is_ok(); }
    // What the overlay and its mod kept beside Claude Code's own files.
    let (asked, store) = (places.claude().join("usage-button"), places.claude().join("plugins").join("store"));
    for name in ["request.json", "request.json.new", "stops.json", "stops.json.new"] { is_gone &= s.delete(&asked.join(name)).is_ok(); }
    for e in fs::read_dir(store).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("usage-button-feed_") && name.ends_with(".json") { is_gone &= s.delete(&e.path()).is_ok(); }
    }
    // The encrypted tokens that version 29 could keep.
    let quiet = places.local.join("Agent Usability Overlay");
    for name in ["quiet.json", "quiet.json.new", "antigravity-quiet.json", "antigravity-quiet.json.new"] { is_gone &= s.delete(&quiet.join(name)).is_ok(); }
    for folder in [&quiet, &app, &target, &asked, &places.antigravity_plugin()] { let _ = s.delete_empty(folder); }
    if is_gone { s.say(Good, "The overlay is removed."); } else { s.say(Warning, "Some parts could not be removed, as they were in use. Run Uninstall again."); }
    if let Some(other) = by_task.filter(|p| !is_ours && p.is_file()) { s.say(Plain, &format!("Another copy of the overlay still starts with Claude: {}", other.display())); }
    if places.save_points().exists() { s.say(Plain, "Your save points are still in \"Claude save points\" in your user folder."); }
    is_gone
}
