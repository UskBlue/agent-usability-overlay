//! Reads and writes a settings file so that a cut-off or locked one loses nothing. The version before is kept beside it, as .old.
use crate::paths::read_text;
use serde_json::{Map, Value};
use std::{fs, io::{self, ErrorKind}, path::{Path, PathBuf}, thread::sleep, time::Duration};

fn beside(file: &Path, end: &str) -> PathBuf { let mut name = file.as_os_str().to_owned(); name.push(end); name.into() }

/// The file as last written, or else the version before it; None when there is neither.
pub fn read(file: &Path) -> Option<Map<String, Value>> {
    // Waits rather long for the first: the one before it would lose what was changed last.
    for (each, turns) in [(file.to_path_buf(), 30), (beside(file, ".old"), 5)] {
        for _ in 0..turns {
            match read_text(&each) {
                Ok(text) => { if let Ok(Value::Object(map)) = serde_json::from_str(&text) { return Some(map); } break; }
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::PermissionDenied | ErrorKind::InvalidInput | ErrorKind::NotADirectory | ErrorKind::IsADirectory | ErrorKind::InvalidFilename) => break,
                Err(_) => sleep(Duration::from_millis(100)), // In use for a moment, as by a virus scanner.
            }
        }
    }
    None
}

/// Written beside it first, then swapped in, so the file is never half there. False when it could not be. An empty name is for a picture: nothing is kept.
pub fn write(file: &Path, map: &Value) -> bool {
    if file.as_os_str().is_empty() { return false; }
    for turn in 0..3 {
        if turn > 0 { sleep(Duration::from_millis(50)); }
        if swap(file, map).is_ok() { return true; }
    }
    false
}

fn swap(file: &Path, map: &Value) -> io::Result<()> {
    let next = beside(file, ".new");
    fs::write(&next, map.to_string())?;
    match fs::metadata(file) {
        Ok(m) if m.permissions().readonly() => return Err(ErrorKind::PermissionDenied.into()),
        Ok(_) => { fs::copy(file, beside(file, ".old"))?; }
        Err(_) => {}
    }
    fs::rename(next, file)
}
