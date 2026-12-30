//! The names of all files the overlay has, and putting a program in place safely.
use crate::System;
use overlay_model::Trouble;
use std::{fs, io, path::{Path, PathBuf}};

/// The same names as the C# version and the net crate use.
pub const EXE: &str = "ClaudeUsage.exe";
pub const OLD: &str = "ClaudeUsage.old.exe";
pub const FRESH: &str = "ClaudeUsage.new.exe";
/// Without ".exe".
pub const NAME: &str = "ClaudeUsage";
/// There while linking with other PCs is off.
pub const LINKING_OFF: &str = "linking-off";
pub const LAST_ERROR: &str = "last-error.txt";
/// How often the program started without staying up.
pub const STARTS: &str = "starts.txt";
/// The C# version and a copy of the settings, from before this one was put in its place.
pub const BEFORE: &str = "before-rust";

/// Choices, own buttons and hidden parts; links of projects; My PCs and their code; limits; history; open gallery walks; schedules of progress reports; to-do lists.
pub const SETTINGS: [&str; 9] = ["choices.json", "caps.json", "sync.json", "pcs.json", "limits.json", "history.json", "walks.json", "reports.json", "todos.json"];
/// The folder with a small note of each Antigravity chat, from the overlay's plugin there.
pub const NOTES: &str = "antigravity-chats";
/// What it keeps for Antigravity.
pub const ANTIGRAVITY: [&str; 7] = ["antigravity-caps.json", "antigravity-stops.json", "antigravity-limits.json", "antigravity-sync.json", "antigravity-walks.json", "antigravity-reports.json", "antigravity-todos.json"];
/// What the C# version consists of.
pub const PROGRAM: [&str; 10] = [EXE, "ClaudeUsage.exe.config", "app.manifest", "build.ps1", "ClaudeUsage.cs", "Buttons.cs", "Look.cs", "Extras.cs", "Update.cs", "Pcs.cs"];

/// Every file in the app folder that Install put there, or the overlay wrote.
pub fn all() -> Vec<String> {
    let mut names: Vec<String> = PROGRAM.iter().chain(&[OLD, FRESH, LINKING_OFF, LAST_ERROR, STARTS]).map(|n| n.to_string()).collect();
    for s in SETTINGS.iter().chain(&ANTIGRAVITY) { names.extend([s.to_string(), format!("{s}.old"), format!("{s}.new")]); }
    names
}

/// True for a program made with .NET, as the C# version is: its header names a place for .NET.
pub fn is_dotnet(program: &[u8]) -> bool {
    let n = |at: usize, len: usize| program.get(at..at.checked_add(len)?).map(|b| b.iter().rev().fold(0usize, |sum, b| sum << 8 | *b as usize));
    let look = || -> Option<bool> {
        let at = n(0x3C, 4)?;
        if program.get(..2)? != b"MZ" || program.get(at..at.checked_add(4)?)? != b"PE\0\0" { return None; }
        let list = at + 24 + match n(at + 24, 2)? { 0x10B => 96, 0x20B => 112, _ => return None };
        Some(n(list - 4, 4)? > 14 && n(list + 14 * 8, 4)? != 0)
    };
    look().unwrap_or(false)
}
/// True when the program in this folder is the C# version.
pub fn is_from_before(app: &Path) -> bool { fs::read(app.join(EXE)).is_ok_and(|b| is_dotnet(&b)) }

/// All files below a folder, as paths from there.
pub fn below(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let (mut found, mut left) = (Vec::new(), vec![PathBuf::new()]);
    while let Some(at) = left.pop() {
        for e in fs::read_dir(folder.join(&at))? {
            let e = e?;
            let to = at.join(e.file_name());
            if e.file_type()?.is_dir() { left.push(to); } else { found.push(to); }
        }
    }
    found.sort();
    Ok(found)
}

pub fn copy(s: &dyn System, from: &Path, to: &Path) -> io::Result<()> { s.write(to, &fs::read(from)?) }
pub fn copy_folder(s: &dyn System, from: &Path, to: &Path) -> io::Result<()> {
    for f in below(from)? {
        let at = to.join(&f);
        s.make_folder(at.parent().unwrap_or(to))?;
        copy(s, &from.join(f), &at)?;
    }
    Ok(())
}

/// Puts a program in place. One that runs can be renamed but not overwritten, so the old one steps aside, and stays until the new one has started.
pub fn replace(s: &dyn System, program: &[u8], app: &Path) -> io::Result<()> {
    let (exe, old, fresh) = (app.join(EXE), app.join(OLD), app.join(FRESH));
    // On the disk in full first, so a power cut or a full disk can't leave half a program under the real name.
    s.write(&fresh, program).inspect_err(|_| { let _ = s.delete(&fresh); })?;
    // The old one still runs under its other name when the last new one could not start.
    if s.delete(&old).is_err() { s.delete(&exe)?; } else if exe.exists() { s.rename(&exe, &old)?; }
    s.rename(&fresh, &exe).inspect_err(|_| if old.exists() && !exe.exists() { let _ = s.rename(&old, &exe); })
}

/// Puts the old program back when the new one can't start. False when that did not work either.
pub fn put_back(s: &dyn System, app: &Path) -> bool {
    let (exe, old) = (app.join(EXE), app.join(OLD));
    old.exists() && step_aside(s, app).is_ok() && s.rename(&old, &exe).is_ok()
}
/// Away from the real name: deleted, or, while it runs, under the name for a new one, which the next start clears away.
pub(crate) fn step_aside(s: &dyn System, app: &Path) -> io::Result<()> {
    let (exe, fresh) = (app.join(EXE), app.join(FRESH));
    s.delete(&exe).or_else(|_| { s.delete(&fresh)?; s.rename(&exe, &fresh) })
}

pub(crate) fn words(e: io::Error) -> Trouble {
    Trouble::new(if e.kind() == io::ErrorKind::PermissionDenied && !matches!(e.raw_os_error(), Some(32 | 33)) { "Windows didn't let me replace the overlay" } else { "Some files were in use. Try again" })
}
