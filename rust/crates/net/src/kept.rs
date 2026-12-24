//! Reads and writes a settings file so that a cut-off or locked one loses nothing. The version before is kept beside it, as .old.
use crate::js;
use serde_json::Value;
use std::{fs, io::{self, ErrorKind, Write}, path::{Path, PathBuf}, thread, time::Duration};

fn beside(file: &Path, end: &str) -> PathBuf { let mut name = file.as_os_str().to_os_string(); name.push(end); name.into() }

/// The file as last written, or else the version before it; null when there is neither.
pub fn read(file: &Path) -> Value {
    for (each, turns) in [(file.to_path_buf(), 30), (beside(file, ".old"), 5)] { // Waits rather long for the first: the one before it would lose what was changed last.
        for _ in 0..turns {
            match fs::read(&each) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    match js::parse(text.trim_start_matches('\u{feff}'), usize::MAX) { Some(map) if map.is_object() => return map, _ => break } // Not whole.
                }
                Err(e) if e.kind() == ErrorKind::NotFound || !is_busy(&e) => break,
                Err(_) => thread::sleep(Duration::from_millis(100)), // In use for a moment, as by a virus scanner.
            }
        }
    }
    Value::Null
}
/// Another program holds the file.
fn is_busy(e: &io::Error) -> bool { !cfg!(windows) || matches!(e.raw_os_error(), Some(32 | 33)) }

/// Written beside it first, then swapped in, so the file is never half there.
pub fn write(file: &Path, map: &Value) {
    if file.as_os_str().is_empty() { return; }
    let (text, fresh) = (js::write(map), beside(file, ".new"));
    for _ in 0..3 {
        match put(&fresh, &text).and_then(|_| if file.exists() { swap(&fresh, file, &beside(file, ".old")) } else { fs::rename(&fresh, file) }) {
            Ok(()) => return,
            Err(e) if e.kind() == ErrorKind::PermissionDenied && !is_busy(&e) => return,
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}
fn put(fresh: &Path, text: &str) -> io::Result<()> {
    let mut how = fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; how.mode(0o600); } // The code is in it.
    how.open(fresh)?.write_all(text.as_bytes())
}
#[cfg(windows)]
fn swap(fresh: &Path, file: &Path, old: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_IGNORE_MERGE_ERRORS};
    let [fresh, file, old] = [fresh, file, old].map(|p| crate::get::wide(p.as_os_str()));
    if unsafe { ReplaceFileW(file.as_ptr(), fresh.as_ptr(), old.as_ptr(), REPLACEFILE_IGNORE_MERGE_ERRORS, std::ptr::null(), std::ptr::null()) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
#[cfg(not(windows))]
fn swap(fresh: &Path, file: &Path, old: &Path) -> io::Result<()> { let _ = fs::remove_file(old); fs::hard_link(file, old)?; fs::rename(fresh, file) }
