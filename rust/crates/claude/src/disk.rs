//! Folders and files. One that is missing or may not be read is an empty one.
use std::{ffi::OsString, fs, io::Read, path::{Path, PathBuf}, time::SystemTime};

pub struct Listed { pub name: OsString, pub path: PathBuf, pub len: u64, pub stamp: SystemTime, pub made: SystemTime }

// Windows tells all of this along with the names. A link to a folder counts as one, as in .NET.
#[cfg(windows)]
fn look(e: &fs::DirEntry) -> Option<(fs::Metadata, bool)> { use std::os::windows::fs::MetadataExt; let m = e.metadata().ok()?; let is_dir = m.file_attributes() & 0x10 != 0; Some((m, is_dir)) }
#[cfg(not(windows))]
fn look(e: &fs::DirEntry) -> Option<(fs::Metadata, bool)> { let m = fs::metadata(e.path()).ok()?; let is_dir = m.is_dir(); Some((m, is_dir)) }

/// By name, as Windows gives them. Elsewhere they come in any order.
fn sorted<T>(mut all: Vec<T>, name: impl Fn(&T) -> &std::ffi::OsStr) -> Vec<T> { if !cfg!(windows) { all.sort_by(|a, b| name(a).cmp(name(b))); } all }

pub fn dirs(path: &Path) -> Vec<PathBuf> {
    let Ok(all) = fs::read_dir(path) else { return Vec::new() };
    sorted(all.flatten().filter(|e| look(e).is_some_and(|l| l.1)).map(|e| e.path()).collect(), |p: &PathBuf| p.as_os_str())
}

/// The files whose names begin and end so. Capitals make no difference on Windows.
pub fn files(path: &Path, start: &str, end: &str) -> Vec<Listed> {
    let Ok(all) = fs::read_dir(path) else { return Vec::new() };
    let is = |a: &[u8], b: &str| if cfg!(windows) { a.eq_ignore_ascii_case(b.as_bytes()) } else { a == b.as_bytes() };
    sorted(all.flatten().filter_map(|e| {
        let name = e.file_name();
        let n = name.as_encoded_bytes();
        if n.len() < start.len() + end.len() || !is(&n[..start.len()], start) || !is(&n[n.len() - end.len()..], end) { return None; }
        let (m, is_dir) = look(&e)?;
        if is_dir { return None; }
        let stamp = m.modified().ok()?;
        Some(Listed { path: e.path(), len: m.len(), stamp, made: m.created().unwrap_or(stamp), name })
    }).collect(), |f: &Listed| &f.name)
}

pub fn read(path: &Path, into: &mut Vec<u8>) -> bool { into.clear(); fs::File::open(path).and_then(|mut f| f.read_to_end(into)).is_ok() }

/// Whether a file is there. One of these is asked for each file that chats changed in a day, on every read, so it is the quickest way there is.
#[cfg(windows)]
pub fn is_file(path: &str) -> bool {
    #[link(name = "kernel32")]
    extern "system" { fn GetFileAttributesW(name: *const u16) -> u32; }
    if path.contains('\0') { return false; }
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: the name ends with a zero and lives through the call, which only reads it.
    let is = unsafe { GetFileAttributesW(wide.as_ptr()) };
    is != u32::MAX && is & 0x10 == 0
}
#[cfg(not(windows))]
pub fn is_file(path: &str) -> bool { Path::new(path).is_file() }
