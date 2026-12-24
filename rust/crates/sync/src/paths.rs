//! Where a file may go. Every path is text, as chats and records keep them.
use crate::names::place;
use overlay_model::Trouble;
use std::{fs, io, path::{Path, PathBuf}};

pub const SEP: char = std::path::MAIN_SEPARATOR;

/// The folders that Sync never writes in, or above. The app passes the real ones, a test its own.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The person's home, Windows and Program Files: they, and the folders they are in, are no project folders.
    pub big: Vec<PathBuf>,
    /// Where the save points are: nothing in it is a project folder either.
    pub saves: PathBuf,
}

/// The whole path, with long names for short ones such as CLAUDE~1. None when it is not a path of this PC.
#[cfg(windows)]
pub fn full(path: &str) -> Option<String> {
    let body = path.strip_prefix(r"\\?\").unwrap_or(path);
    if path.is_empty() || !is_name(body) || body.contains(['*', '?']) || body.char_indices().any(|(i, c)| c == ':' && i != 1) { return None; }
    let full = std::path::absolute(path).ok()?.into_os_string().into_string().ok()?;
    let full = if full.contains('~') { long(&full) } else { full };
    (full.encode_utf16().count() < 260).then_some(full) // Longer ones are no use to most programs.
}

#[cfg(windows)]
fn long(path: &str) -> String {
    #[link(name = "kernel32")]
    extern "system" { fn GetLongPathNameW(short: *const u16, long: *mut u16, size: u32) -> u32; }
    let mut cut = path.len();
    loop {
        let from: Vec<u16> = path[..cut].encode_utf16().chain([0]).collect();
        let mut to = vec![0u16; 32768];
        // SAFETY: both are whole buffers, the first ends with a zero, and the size of the second is passed.
        let n = unsafe { GetLongPathNameW(from.as_ptr(), to.as_mut_ptr(), to.len() as u32) } as usize;
        if n > 0 && n < to.len() { return String::from_utf16_lossy(&to[..n]) + &path[cut..]; }
        // Not there yet: the folder it is in may be.
        match path[..cut].rfind('\\') { Some(up) if up > 2 => cut = up, _ => return path.to_string() }
    }
}

#[cfg(not(windows))]
pub fn full(path: &str) -> Option<String> {
    if !path.starts_with('/') || path.contains('\0') { return None; }
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') { match p { "" | "." => {} ".." => { parts.pop(); } _ => parts.push(p) } }
    Some(format!("/{}", parts.join("/")))
}

/// Whether the system can have a file with these signs.
pub fn is_name(name: &str) -> bool { if cfg!(windows) { !name.contains(|c| c < ' ' || "\"<>|".contains(c)) } else { !name.contains('\0') } }

/// The full path of a file from a zip, or None when it would land outside the folder or under another name. The root ends with a separator.
pub fn inside(root: &str, at: &str) -> Option<String> {
    if at.contains('\\') || at.split('/').any(|s| matches!(s, "" | "." | "..")) { return None; }
    // Windows drops dots and spaces at the end of a name, so ".claude./x" would become ".claude/x".
    if cfg!(windows) && (at.contains(':') || at.split('/').any(|s| s.ends_with(['.', ' ']))) { return None; }
    let to = root.to_string() + &at.replace('/', std::path::MAIN_SEPARATOR_STR);
    full(&to).filter(|f| place(f) == place(&to))
}

/// A symbolic link or junction. Files of OneDrive and the like have a mark much like it, but are the person's own; Rust tells them apart.
fn is_link(path: &str) -> bool { fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) }

/// Whether there is a file, also one that can't be opened now, such as one of a cloud drive that is off. An error when that can't be told.
pub fn is_file(path: &str) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(!m.is_dir()),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The path goes through a link, so it is really a file somewhere else.
pub fn has_link(root: &str, path: &str) -> bool {
    let mut p = path;
    while p.len() > root.len() {
        if is_link(p) { return true; }
        match p.rfind(SEP) { Some(cut) => p = &p[..cut], None => break }
    }
    false
}

/// The folder as its link is kept: whole, and without a separator at the end. One that is not of this PC stays as it is.
pub fn key(folder: &str) -> String { full(folder).map_or_else(|| folder.to_string(), |f| f.trim_end_matches(SEP).to_string()) }
/// The same, with one at the end.
pub fn root(folder: &str) -> String { key(folder) + std::path::MAIN_SEPARATOR_STR }

/// Only a project's own folder is written to, never a drive or the person's whole home. Gives the root.
pub fn check(folder: &str, places: &Places) -> Result<String, Trouble> {
    let whole = full(folder).filter(|_| Path::new(folder).is_dir()).ok_or_else(|| Trouble::new("The project folder is gone"))?;
    let root = whole.trim_end_matches(SEP).to_string() + std::path::MAIN_SEPARATOR_STR;
    // A link to such a folder is looked through too.
    let real = fs::canonicalize(folder).ok().and_then(|p| p.into_os_string().into_string().ok()).map(|p| match p.strip_prefix(r"\\?\UNC\") { Some(p) => format!(r"\\{p}"), None => p.strip_prefix(r"\\?\").unwrap_or(&p).to_string() });
    for each in [Some(root.clone()), real.map(|r| r.trim_end_matches(SEP).to_string() + std::path::MAIN_SEPARATOR_STR)].into_iter().flatten() {
        let mine = place(&each);
        let of = |p: &Path| (!p.as_os_str().is_empty()).then(|| place(&crate::paths::root(&p.to_string_lossy())));
        let is_big = places.big.iter().filter_map(|b| of(b)).any(|b| b.starts_with(&mine));
        let is_save = of(&places.saves).is_some_and(|s| s.starts_with(&mine) || mine.starts_with(&s));
        if is_big || is_save || Path::new(&each).parent().is_none() { return Err(Trouble::new("This chat's folder is not a project folder")); }
    }
    Ok(root)
}

/// In a worktree, as Claude makes them, .git is a file.
pub fn uses_git(folder: &str) -> bool { fs::symlink_metadata(Path::new(folder).join(".git")).is_ok() }

/// Takes the room on the disk first, so a full disk does not leave half a file. Not while another program writes in it.
pub fn write(to: &str, data: &[u8]) -> io::Result<()> {
    use io::Write;
    let is_new = !is_file(to)?;
    let mut how = fs::OpenOptions::new();
    how.write(true).create(true).truncate(false);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut how, 1); // Others may read.
    let mut f = how.open(to)?;
    let mut fill = || { if data.len() as u64 > f.metadata()?.len() { f.set_len(data.len() as u64)?; } f.write_all(data)?; f.set_len(data.len() as u64) };
    let done = fill();
    drop(f);
    if done.is_err() && is_new { let _ = fs::remove_file(to); }
    done
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    /// Each answer is what the C# version gave for the same name on this Windows. Names such as "con" are left out: that differs by version of Windows.
    #[test]
    fn nothing_lands_outside_the_folder() {
        let dir = std::env::temp_dir().join(format!("overlay-sync-{}-inside", std::process::id()));
        let r = root(dir.to_str().unwrap());
        fs::create_dir_all(r.clone() + ".claude").unwrap();
        fs::create_dir_all(r.clone() + "long folder name").unwrap();
        for good in ["a", "a/b", " a", "nul.txt", "x/aux.c", "long folder name/x", "none~1/x", "ünï/日本.txt"] { assert_eq!(inside(&r, good), Some(r.clone() + &good.replace('/', "\\")), "{good}"); }
        let (long, two) = ("x".repeat(300), "y".repeat(150) + "/" + &"z".repeat(150));
        for bad in ["a//b", "a.", "a./b", "a /b", "...", "../x", "..", ".", "a/../../Shopping/x", "a:b", "a\\b", "nul", "NUL", "x/nul", "a*b", "a?b", "/abs", "C:/abs", "a|b", "a\u{1}b", "", &long, &two] { assert_eq!(inside(&r, bad), None, "{bad}"); }
        // Only where Windows makes short names.
        if Path::new(&(r.clone() + "CLAUDE~1")).exists() { assert_eq!(inside(&r, "CLAUDE~1/x"), None); assert_eq!(inside(&r, "LONGFO~1/x"), None); } else { println!("no short names on this drive"); }
        assert_eq!(key("C:/a/b/../c/"), "C:\\a\\c");
        for odd in ["ssh://pc/home/x", "a|b", ""] { assert_eq!(key(odd), odd); }
        fs::remove_dir_all(dir).unwrap();
    }

    /// Files of cloud drives have a mark like that of a link.
    #[test]
    fn links_and_cloud_files() {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        #[link(name = "kernel32")]
        extern "system" { fn DeviceIoControl(h: *mut std::ffi::c_void, code: u32, from: *const u8, n: u32, to: *mut u8, most: u32, got: *mut u32, x: *mut u8) -> i32; }
        let dir = std::env::temp_dir().join(format!("overlay-sync-{}-cloud", std::process::id()));
        let r = root(dir.to_str().unwrap());
        fs::create_dir_all(r.clone() + "real").unwrap();
        let (cloud, link) = (r.clone() + "cloud.txt", r.clone() + "link");
        fs::write(&cloud, "1").unwrap();
        let f = fs::OpenOptions::new().access_mode(0x4000_0000).custom_flags(0x0220_0000).open(&cloud).unwrap();
        let mut b = [0u8; 28]; // A tag that is no link, a size, an id and four bytes.
        (b[0], b[1], b[4]) = (0x23, 1, 4); b[8..24].fill(7);
        let mut got = 0;
        // SAFETY: the buffer and its size go together, and nothing is given back.
        assert!(unsafe { DeviceIoControl(f.as_raw_handle(), 0x000900A4, b.as_ptr(), b.len() as u32, std::ptr::null_mut(), 0, &mut got, std::ptr::null_mut()) } != 0);
        drop(f);
        assert!(!has_link(&r, &cloud) && is_file(&cloud).unwrap(), "there, and the person's own");
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &link, &(r.clone() + "real")]).stdout(std::process::Stdio::null()).status().unwrap().success());
        assert!(has_link(&r, &(link.clone() + "\\new\\x")) && !has_link(&r, &(r.clone() + "real\\x")));
        fs::remove_dir(link).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
