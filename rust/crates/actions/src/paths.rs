//! Folders and files: which may be written to, and reading, writing and deleting that loses nothing.
use overlay_model::{App, Trouble};
use std::{collections::HashSet, fs::{self, File, OpenOptions}, io::{self, Read, Write}, path::{Path, PathBuf}};

/// Where everything is, for the overlay of one app: Claude's, unless `of` says another. Tests give their own, so they never touch the real ones.
#[derive(Debug, Clone)]
pub struct Paths {
    pub app: App,
    /// The person's own folder.
    pub home: PathBuf,
    /// Where apps keep their settings.
    pub app_data: PathBuf,
    /// Where choices.json and sync.json are: beside the program on Windows, as ever.
    pub data: PathBuf,
    /// Not used in this crate.
    pub temp: PathBuf,
    pub saves: PathBuf,
    /// Folders of the system. Neither these nor a folder they lie in is ever a project.
    pub system: Vec<PathBuf>,
}

impl Paths {
    /// All below one folder, for tests.
    pub fn below(dir: &Path) -> Paths {
        Paths { app: App::Claude, home: dir.join("home"), app_data: dir.join("home").join("appdata"), data: dir.join("data"), temp: dir.join("temp"), saves: dir.join("saves"), system: Vec::new() }
    }
    pub fn real() -> Paths {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).or_else(std::env::home_dir).unwrap_or_default();
        let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
        let (app_data, data, system) = if cfg!(windows) {
            let system = ["SystemRoot", "ProgramFiles"].into_iter().filter_map(var).collect();
            (var("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local")), beside.unwrap_or_else(|| home.clone()), system)
        } else {
            let share = var("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
            (share.clone(), share.join("claude-usage"), ["/usr", "/etc", "/var", "/opt", "/bin", "/boot"].map(PathBuf::from).to_vec())
        };
        Paths { app: App::Claude, saves: home.join("Claude save points"), temp: std::env::temp_dir(), home, app_data, data, system }
    }
    pub fn of(self, app: App) -> Paths { Paths { app, ..self } }
    /// What is known of one app's chats is in files of that app alone. Claude's have the names they always had.
    fn own(&self, folder: &Path, name: &str) -> PathBuf { folder.join(match self.app { App::Claude => name.to_string(), App::Antigravity => format!("antigravity-{name}") }) }
    /// The only one that the overlays of all apps share: what the person chose, own buttons and the look.
    pub fn choices(&self) -> PathBuf { self.data.join("choices.json") }
    pub fn walks(&self) -> PathBuf { self.own(&self.data, "walks.json") }
    /// The encrypted tokens. Away from the program, which can lie in a folder that save points copy.
    /// Version 29 could keep tokens of Claude's scheduled tasks here, for sending to projects. No version uses them any more.
    pub fn forget_tokens(&self) {
        let folder = self.app_data.join("Agent Usability Overlay");
        for name in ["quiet.json", "quiet.json.new"] { let _ = std::fs::remove_file(folder.join(name)); }
        let _ = std::fs::remove_dir(folder); // Only when nothing else is in it.
    }
    pub fn reports(&self) -> PathBuf { self.own(&self.data, "reports.json") }
    pub fn todos(&self) -> PathBuf { self.own(&self.data, "todos.json") }
    pub fn caps(&self) -> PathBuf { self.own(&self.data, "caps.json") }
    pub fn sync(&self) -> PathBuf { self.own(&self.data, "sync.json") }

    /// Only a project's own folder is copied or written to, never a drive or the person's whole home. Gives its full path.
    pub fn check(&self, folder: &str) -> Result<PathBuf, Trouble> {
        let root = full(folder).filter(|f| f.is_dir()).ok_or_else(|| Trouble::new("The project folder is gone"))?;
        let not = || Trouble::new("This chat's folder is not a project folder");
        if root.parent().is_none() { return Err(not()); }
        // Also where a link leads: one to the whole home is no project either.
        let real = fs::canonicalize(&root).ok().map(plain);
        for at in [Some(&root), real.as_ref()].into_iter().flatten() {
            for big in self.system.iter().chain([&self.home]).filter(|b| !b.as_os_str().is_empty()) { if is_in(big, at) { return Err(not()); } }
            if is_in(&self.saves, at) || is_in(at, &self.saves) { return Err(not()); }
        }
        Ok(root)
    }
}

/// Without the \\?\ that Windows puts before a whole path.
fn plain(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(net) = s.strip_prefix(r"\\?\UNC\") { return format!(r"\\{net}").into(); }
    if let Some(p) = s.strip_prefix(r"\\?\") { return p.to_string().into(); }
    path
}

/// `path` is `folder` or lies in it.
fn is_in(path: &Path, folder: &Path) -> bool {
    let mut path = path.components();
    folder.components().all(|c| path.next().is_some_and(|p| fold(&p.as_os_str().to_string_lossy()) == fold(&c.as_os_str().to_string_lossy())))
}

/// How two names of one file are told to be the same: on Windows, big and small letters are.
pub fn fold(name: &str) -> String { if cfg!(windows) { upper(name) } else { name.to_string() } }

/// Big letters, one for one as Windows does it: no SS for ß, and no letter outside ASCII becomes one inside it.
pub fn upper(s: &str) -> String {
    s.chars().map(|c| {
        if c.is_ascii() { return c.to_ascii_uppercase(); }
        let mut u = c.to_uppercase();
        match (u.next(), u.next()) { (Some(u), None) if !u.is_ascii() => u, _ => c }
    }).collect()
}

/// The whole path without a mark at the end; None when it is no folder of this PC, such as ssh://pc/shop.
pub fn full(folder: &str) -> Option<PathBuf> {
    if folder.is_empty() || folder.contains('\0') { return None; }
    #[cfg(windows)]
    {
        let bare = folder.strip_prefix(r"\\?\").unwrap_or(folder);
        if bare.char_indices().any(|(i, c)| c < ' ' || matches!(c, '"' | '<' | '>' | '|') || c == ':' && i != 1) { return None; }
        Some(long_names(std::path::absolute(folder).ok()?.components().collect()))
    }
    #[cfg(not(windows))]
    {
        let mut whole = PathBuf::new();
        for c in std::path::absolute(folder).ok()?.components() { if c == std::path::Component::ParentDir { whole.pop(); } else { whole.push(c); } }
        Some(whole)
    }
}

/// PROGRA~1 is another name of Program Files: the long one is used.
#[cfg(windows)]
fn long_names(path: PathBuf) -> PathBuf {
    if !path.to_string_lossy().contains('~') { return path; }
    let mut whole = PathBuf::new();
    for c in path.components() {
        whole.push(c);
        if c.as_os_str().to_string_lossy().contains('~') && is_alias(&whole) && !is_link(&whole) {
            if let Some(name) = fs::canonicalize(&whole).ok().as_deref().and_then(Path::file_name) { whole.set_file_name(name); }
        }
    }
    whole
}

/// It is there, but its folder does not list it under this name.
fn is_alias(path: &Path) -> bool {
    let (Some(name), Some(dir)) = (path.file_name(), path.parent()) else { return false };
    let name = fold(&name.to_string_lossy());
    fs::symlink_metadata(path).is_ok() && !fs::read_dir(dir).is_ok_and(|all| all.flatten().any(|e| fold(&e.file_name().to_string_lossy()) == name))
}

/// A symbolic link or junction. Files of OneDrive and the like have the same mark but are the person's own, and Rust tells them apart.
pub fn is_link(path: &Path) -> bool { fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) }

/// The path goes through a link, so it is really a file somewhere else.
pub fn has_link(root: &Path, path: &Path) -> bool { path.ancestors().take_while(|p| *p != root).any(is_link) }

/// Windows reads "..." or "a." as another name, and "nul" as a device, so such a file can't be told from its neighbor.
pub fn is_odd(dir: &Path, name: &str) -> bool {
    if !cfg!(windows) { return false; }
    if name.ends_with(['.', ' ']) { return true; }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let is_device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.chars().count() == 4;
    // Which of them are devices depends on the version of Windows, so it is asked.
    is_device && { let whole = dir.join(name); std::path::absolute(&whole).ok() != Some(whole) }
}

/// The full path of a file from a zip, or None when it would land outside the folder or under another name.
pub fn inside(root: &Path, at: &str) -> Option<PathBuf> {
    let mut to = root.to_path_buf();
    for name in at.split('/') {
        if matches!(name, "" | "." | "..") || name.contains('\0') || is_odd(&to, name) { return None; }
        if cfg!(windows) && name.contains(|c: char| c < ' ' || matches!(c, '\\' | ':' | '"' | '<' | '>' | '|' | '*' | '?')) { return None; }
        to.push(name);
        if cfg!(windows) && name.contains('~') && is_alias(&to) { return None; }
    }
    Some(to)
}

/// All of a stream that is said to be so long. Such a number is not believed when it is huge.
pub(crate) fn take(mut from: impl Read, size: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::with_capacity(size.min(crate::savepoint::BIGGEST_FILE) as usize + 1);
    from.read_to_end(&mut data)?;
    Ok(data)
}
/// Also a file that is being written.
pub fn read(path: &Path) -> io::Result<Vec<u8>> { let f = File::open(path)?; let size = f.metadata()?.len(); take(f, size) }

/// The text of a file, with a mark for each byte that is none.
pub fn read_text(path: &Path) -> io::Result<String> {
    let text = String::from_utf8(read(path)?).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    Ok(match text.strip_prefix('\u{feff}') { Some(t) => t.to_string(), None => text })
}

/// Takes the room on the disk first, so a full disk does not leave half a file.
pub fn write(to: &Path, data: &[u8]) -> io::Result<()> {
    let is_new = !to.exists();
    let mut how = OpenOptions::new();
    how.write(true).create(true).truncate(false);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut how, 1); // Others may only read meanwhile.
    let mut f = how.open(to)?;
    let done = (|| {
        if data.len() as u64 > f.metadata()?.len() { f.set_len(data.len() as u64)?; }
        f.write_all(data)?;
        f.set_len(data.len() as u64)
    })();
    drop(f);
    if done.is_err() && is_new { let _ = fs::remove_file(to); }
    done
}

/// Deletes a file, but not one that is marked read-only.
pub fn delete(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.permissions().readonly() { return Err(io::ErrorKind::PermissionDenied.into()); }
    fs::remove_file(path)
}

/// Lets a read-only file be changed. Gives back how it was, when it was.
pub fn unlock(path: &Path) -> io::Result<Option<fs::Permissions>> {
    let was = fs::metadata(path)?.permissions();
    if !was.readonly() { return Ok(None); }
    let mut open = was.clone();
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; open.set_mode(was.mode() | 0o200); }
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)]
    open.set_readonly(false);
    fs::set_permissions(path, open)?;
    Ok(Some(was))
}

/// Takes away a folder that holds only empty folders, as a file needs its name. Fails when there is a file in it.
pub fn drop_empty(dir: &Path) -> io::Result<()> {
    for e in fs::read_dir(dir)? { let e = e?; if e.file_type()?.is_dir() { drop_empty(&e.path())?; } }
    fs::remove_dir(dir)
}

/// Names of files, where two names of one file count once.
#[derive(Debug, Default)]
pub struct Names(HashSet<String>);
impl Names {
    /// False when it was there already.
    pub fn add(&mut self, at: &str) -> bool { self.0.insert(fold(at)) }
    pub fn has(&self, at: &str) -> bool { self.0.contains(&fold(at)) }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
}
