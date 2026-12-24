//! Taking over an overlay that is there already, and going back to the C# version.
use crate::{files::{self, BEFORE, EXE, FRESH, LINKING_OFF, OLD, PROGRAM, SETTINGS, STARTS}, find, System};
use overlay_model::Trouble;
use std::{fs, io, path::Path, time::Duration};

/// In the kept folder once this version has worked: it is then never swapped back by itself.
const WORKED: &str = "new-one-works.txt";

/// Keeps a copy of the C# version in `from`, with its settings as they are now, in the new app folder.
pub fn keep(s: &dyn System, from: &Path, app: &Path) -> io::Result<()> {
    let (to, next) = (app.join(BEFORE), app.join(format!("{BEFORE}.new")));
    s.delete_folder(&next)?;
    s.make_folder(&next)?;
    for name in PROGRAM.iter().chain(&SETTINGS).chain(&[LINKING_OFF]) {
        if from.join(name).is_file() { files::copy(s, &from.join(name), &next.join(name))?; }
    }
    s.delete_folder(&to)?;
    s.rename(&next, &to) // Last, so it is only there in full.
}

/// Takes the settings of an overlay in another folder along. That folder stays as it is. Settings already here stay beside them as .old.
pub fn carry(s: &dyn System, from: &Path, app: &Path) -> io::Result<()> {
    for name in SETTINGS {
        // The settings may be half written: then the .old one is the last whole one.
        let Some(file) = [from.join(name), from.join(format!("{name}.old"))].into_iter().find(|f| is_whole(f)) else { continue };
        let to = app.join(name);
        if to.is_file() { let old = app.join(format!("{name}.old")); s.delete(&old)?; s.rename(&to, &old)?; }
        files::copy(s, &file, &to)?;
    }
    if from.join(LINKING_OFF).is_file() { s.write(&app.join(LINKING_OFF), b"") } else { s.delete(&app.join(LINKING_OFF)) }
}
fn is_whole(file: &Path) -> bool { fs::read(file).is_ok_and(|b| serde_json::from_slice::<serde_json::Value>(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).is_ok_and(|v| v.is_object())) }

/// Whether the C# version from before can be put back.
pub fn can_go_back(app: &Path) -> bool { files::is_from_before(&app.join(BEFORE)) }
pub(crate) fn has_worked(app: &Path) -> bool { app.join(BEFORE).join(WORKED).is_file() }
pub(crate) fn works(s: &dyn System, app: &Path) { if can_go_back(app) && !has_worked(app) { let _ = s.write(&app.join(BEFORE).join(WORKED), b""); } }

/// Puts the C# version back, also while this program itself runs. The settings of now stay; one that is not whole comes from the copy.
pub fn put_first_back(s: &dyn System, app: &Path) -> io::Result<()> {
    let kept = app.join(BEFORE);
    if !can_go_back(app) { return Err(io::ErrorKind::NotFound.into()); }
    for name in &PROGRAM[1..] { if kept.join(name).is_file() { files::copy(s, &kept.join(name), &app.join(name))?; } }
    for name in SETTINGS { if !is_whole(&app.join(name)) && is_whole(&kept.join(name)) { files::copy(s, &kept.join(name), &app.join(name))?; } }
    // Under another name first, so the real one is never half a program.
    let (exe, next) = (app.join(EXE), app.join(format!("{BEFORE}.exe")));
    files::copy(s, &kept.join(EXE), &next)?;
    files::step_aside(s, app)?;
    s.rename(&next, &exe)?;
    for name in [OLD, FRESH, STARTS] { let _ = s.delete(&app.join(name)); }
    let _ = s.delete_folder(&kept);
    Ok(())
}

/// Ends the overlay, puts the C# version back and starts that.
pub fn go_back(s: &dyn System) -> Result<(), Trouble> {
    let app = s.places().app();
    if !can_go_back(&app) { return Err(Trouble::new("There is no version from before to go back to")); }
    stop(s, &[&app]);
    put_first_back(s, &app).map_err(files::words)?;
    s.start(&app.join(EXE), "", &app).map(drop)
}

/// Ends the overlays that run from these folders. True when there was one.
pub(crate) fn stop(s: &dyn System, folders: &[&Path]) -> bool {
    let mut was_on = false;
    for exe in [EXE, OLD, FRESH] {
        for p in s.programs(exe.trim_end_matches(".exe")) {
            if !folders.iter().any(|f| find::is_same(&p.path, &f.join(exe))) { continue; }
            s.stop(p.id);
            s.wait_for(p.id, Duration::from_secs(5));
            was_on = true;
        }
    }
    was_on
}
