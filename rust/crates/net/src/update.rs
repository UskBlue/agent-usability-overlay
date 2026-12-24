//! Gets the newest version of these buttons from their own GitHub project, when the person presses Sync.
//! The C# version builds itself on the PC. This one takes finished files: a signed list of them, the manifest, tells how big each is and its SHA-256.
use crate::{get::{get, GetError, Limits, Over, Transport}, repo::Repo};
use overlay_model::Trouble;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs, io::{self, Write}, path::Path, process, sync::atomic::{AtomicBool, Ordering::SeqCst}, time::Duration};

/// Raised by one with each version put on GitHub, also in the VERSION file at the top of the project. Only a higher number replaces what is installed.
pub const VERSION: u32 = 27;
pub use overlay_model::HOME;
/// The manifest beside the files of a release, and the signature over its bytes.
pub const MANIFEST: &str = "overlay-release.json";
pub const SIGNATURE: &str = "overlay-release.json.sig";
#[cfg(windows)]
mod names { pub const EXE: &str = "ClaudeUsage.exe"; pub const OLD: &str = "ClaudeUsage.old.exe"; pub const FRESH: &str = "ClaudeUsage.new.exe"; }
#[cfg(not(windows))]
mod names { pub const EXE: &str = "claude-usage"; pub const OLD: &str = "claude-usage.old"; pub const FRESH: &str = "claude-usage.new"; }
use names::*;
const MOST_TEXT: usize = 200 * 1024;
const MOST_BYTES: u64 = 300 * 1024 * 1024;
const BROKEN: &str = "The download was broken. Nothing was changed";

/// The kind of PC this program is made for, such as windows-x86_64.
pub fn platform() -> String { format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH) }

fn home() -> Repo { Repo::parse(HOME).expect("a good link") }
/// True for the link of the buttons themselves, which never lands in a chat's folder.
pub fn is_home(url: &str) -> bool { Repo::parse(url).is_some_and(|r| homes().any(|h| r.is_same(&h))) }
/// True for any branch of the overlay's own project.
pub fn is_ours(url: &str) -> bool { Repo::parse(url).is_some_and(|r| homes().any(|h| r.is_same_project(&h))) }
fn homes() -> impl Iterator<Item = Repo> { std::iter::once(&HOME).chain(overlay_model::HOMES_BEFORE).filter_map(|u| Repo::parse(u)) }

/// The version in the project's VERSION file: only a number of at most 6 digits; 0 for anything else.
pub(crate) fn number(source: &str) -> u32 {
    let n = source.trim();
    if (1..=6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()) { n.parse().unwrap_or(0) } else { 0 }
}

static HAS_ANSWER: AtomicBool = AtomicBool::new(false);
/// Whether GitHub has answered since the start.
pub fn has_answer() -> bool { HAS_ANSWER.load(SeqCst) }

/// True when the text read has a higher version than this one. No answer means nothing newer.
pub fn is_newer(read: impl FnOnce() -> Result<String, Trouble>) -> bool {
    let Ok(source) = read() else { return false };
    HAS_ANSWER.store(true, SeqCst);
    source.encode_utf16().count() <= MOST_TEXT && number(&source) > VERSION
}

/// The VERSION file that is on GitHub now, without the rest of the project.
pub fn read_published(by: &dyn Transport) -> Result<String, Trouble> {
    let r = home();
    let url = format!("https://raw.githubusercontent.com/{}/{}/HEAD/VERSION", r.owner, r.name);
    let text = get(by, &url, Limits { most: MOST_TEXT, over: Over::Cut, timeout: Duration::from_secs(15) }, true).map_err(|e| Trouble::new(if e == GetError::CutOff { "The download was cut off" } else { "Couldn't reach GitHub" }))?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Tells whether the maker of the overlay signed these very bytes.
pub trait Signature { fn is_good(&self, manifest: &[u8], signature: &[u8]) -> bool; }
/// The public halves of the keys that updates may be signed with (Ed25519). The secret half is only on the maker's own PCs. See NET.md.
pub const KEYS: &[[u8; 32]] = &[[0xe8, 0x0d, 0x2c, 0xdc, 0xd1, 0x43, 0xb2, 0xa0, 0x01, 0x6f, 0x04, 0x99, 0x02, 0x62, 0x17, 0x73, 0xc7, 0x7b, 0x16, 0x6b, 0x9f, 0xd4, 0xc2, 0x7b, 0xa4, 0xc2, 0x4a, 0x76, 0xd8, 0x08, 0x8a, 0xea]];
pub struct Keys(pub &'static [[u8; 32]]);
impl Signature for Keys {
    fn is_good(&self, manifest: &[u8], signature: &[u8]) -> bool {
        use ed25519_dalek::{Signature, VerifyingKey};
        let Ok(signature) = Signature::from_slice(signature) else { return false };
        self.0.iter().any(|k| VerifyingKey::from_bytes(k).is_ok_and(|k| k.verify_strict(manifest, &signature).is_ok()))
    }
}

/// Looks at the number first, so nothing is fetched when there is nothing newer.
pub fn run_if_newer(app_folder: &Path, by: &dyn Transport) -> Result<bool, Trouble> {
    if number(&read_published(by)?) <= VERSION { return Ok(false); }
    run(app_folder, &|w| read_release(by, w), &Keys(KEYS))
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Manifest { pub version: u32, pub files: Vec<File> }
/// `platform`: as in platform(), or "any". `at`: app/ and a name, or mod/ and a path. `asset`: its name in the release.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct File { pub platform: String, pub at: String, pub asset: String, pub size: u64, pub sha256: String }

/// What is asked of a release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Want<'a> { Manifest, Signature, File(u32, &'a File) }

/// Reads from the releases of the overlay's own project. The links are made here, so a manifest can't send this anywhere else.
pub fn read_release(by: &dyn Transport, want: Want) -> Result<Vec<u8>, Trouble> {
    let (at, most) = match want {
        Want::Manifest => (format!("latest/download/{MANIFEST}"), MOST_TEXT),
        Want::Signature => (format!("latest/download/{SIGNATURE}"), 4096),
        Want::File(version, f) => (format!("download/v{version}/{}", f.asset), f.size as usize),
    };
    get(by, &format!("{HOME}/releases/{at}"), Limits { most, over: Over::Refuse, timeout: Duration::from_secs(20) }, true).map_err(|e| Trouble::new(match e {
        GetError::CutOff => "The download was cut off. Nothing was changed", GetError::TooBig => BROKEN, _ => "Couldn't reach GitHub" }))
}

/// Puts a newer version in place. False when this one is the newest. Everything is read and checked before anything is written.
pub fn run(app_folder: &Path, read: &dyn Fn(Want) -> Result<Vec<u8>, Trouble>, check: &dyn Signature) -> Result<bool, Trouble> {
    let broken = || Trouble::new(BROKEN);
    let text = read(Want::Manifest)?;
    if !check.is_good(&text, &read(Want::Signature)?) { return Err(Trouble::new("I can't tell who made the new version. Nothing was changed")); }
    let all: Manifest = serde_json::from_slice(&text).map_err(|_| broken())?;
    if all.version <= VERSION { return Ok(false); }

    let mine = platform();
    let files: Vec<&File> = all.files.iter().filter(|f| f.platform == mine || f.platform == "any").collect();
    let mut seen = HashSet::new();
    if !files.iter().all(|f| is_safe(&f.at) && is_name(&f.asset) && seen.insert(f.at.to_lowercase())) || files.iter().try_fold(0u64, |sum, f| sum.checked_add(f.size)).is_none_or(|sum| sum > MOST_BYTES) { return Err(broken()); }
    if !files.iter().any(|f| f.at.strip_prefix("app/") == Some(EXE) && f.size > 0) { return Err(Trouble::new("The new version isn't there for this kind of PC. Nothing was changed")); }
    let mod_folder = app_folder.parent().map(|p| p.join("mod")).filter(|m| m.join("usage-button-feed").is_dir());
    let (mut app, mut others) = (Vec::new(), Vec::new());
    for f in files {
        // Where Install put the mod too, it moves along with the buttons.
        let Some((is_app, at)) = f.at.strip_prefix("app/").map(|at| (true, at)).or_else(|| f.at.strip_prefix("mod/").map(|at| (false, at))) else { return Err(broken()) };
        if !is_app && mod_folder.is_none() { continue; }
        let data = read(Want::File(all.version, f))?;
        let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        if data.len() as u64 != f.size || !sum.eq_ignore_ascii_case(&f.sha256) { return Err(broken()); }
        if is_app { app.push((at, data)); } else { others.push((at, data)); }
    }
    let put = || -> io::Result<()> {
        for (at, data) in &others {
            let to = mod_folder.as_ref().expect("looked at above").join(at);
            fs::create_dir_all(to.parent().unwrap_or(app_folder))?;
            fs::write(to, data)?;
        }
        replace(&app, app_folder) // Last: if anything before it fails, the next try does it all again.
    };
    put().map_err(|e| Trouble::new(if e.kind() == io::ErrorKind::PermissionDenied && !matches!(e.raw_os_error(), Some(32 | 33)) { "Windows didn't let me replace the overlay" } else { "Some files were in use. Try again" }))?;
    Ok(true)
}

/// A plain file name, on every system: no way to another folder, and none that Windows reads as another one.
fn is_name(n: &str) -> bool {
    let first = n.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let is_device = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || first.len() == 4 && (first.starts_with("COM") || first.starts_with("LPT")) && first.as_bytes()[3].is_ascii_digit();
    (1..=100).contains(&n.len()) && !n.ends_with(['.', ' ']) && !n.starts_with('.') && !is_device && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b))
}
fn is_safe(at: &str) -> bool {
    match at.split_once('/') { Some(("app", name)) => is_name(name) && !name.eq_ignore_ascii_case(OLD) && !name.eq_ignore_ascii_case(FRESH), Some(("mod", path)) => path.split('/').all(|n| n == ".claude-plugin" || is_name(n)), _ => false }
}

fn delete(file: &Path) -> io::Result<()> { match fs::remove_file(file) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }

/// A running program can be renamed but not overwritten, so the old one steps aside until the new one starts.
fn replace(files: &[(&str, Vec<u8>)], to: &Path) -> io::Result<()> {
    let (exe, old, fresh) = (to.join(EXE), to.join(OLD), to.join(FRESH));
    for (name, data) in files.iter().filter(|f| f.0 != EXE) { fs::write(to.join(name), data)?; }
    // On the disk in full first, so a power cut or a full disk can't leave half a program under the real name.
    let mut f = fs::File::create(&fresh)?;
    for (_, data) in files.iter().filter(|f| f.0 == EXE) { f.write_all(data)?; }
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; f.set_permissions(fs::Permissions::from_mode(0o755))?; }
    f.sync_all()?;
    drop(f);
    // The old one still runs under its other name when the last new one could not start.
    if delete(&old).is_err() { delete(&exe)?; } else if exe.exists() { fs::rename(&exe, &old)?; }
    fs::rename(&fresh, &exe).inspect_err(|_| if old.exists() && !exe.exists() { let _ = fs::rename(&old, &exe); })
}

/// Puts the old program back when the new one can't start. False when that did not work either.
pub fn put_back(app_folder: &Path) -> bool {
    let (exe, old) = (app_folder.join(EXE), app_folder.join(OLD));
    old.exists() && delete(&exe).is_ok() && fs::rename(&old, &exe).is_ok()
}

/// Through the shell, as a program started directly can inherit this one's open ports, and My PCs could then never listen again.
#[cfg(windows)]
pub fn start_new(app_folder: &Path) -> io::Result<()> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let [exe, args, folder] = [app_folder.join(EXE).into_os_string(), format!("--after {}", process::id()).into(), app_folder.into()].map(crate::get::wide);
    let done = unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), exe.as_ptr(), args.as_ptr(), folder.as_ptr(), SW_SHOWNORMAL) } as usize;
    if done > 32 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
#[cfg(not(windows))]
pub fn start_new(app_folder: &Path) -> io::Result<()> { process::Command::new(app_folder.join(EXE)).args(["--after", &process::id().to_string()]).current_dir(app_folder).spawn().map(drop) }

/// The new version waits here for the old one to end, then clears it away.
pub fn after(id: &str, app_folder: &Path) {
    if let Ok(n) = id.parse::<u32>() { wait_for(n, Duration::from_secs(15)); }
    let _ = delete(&app_folder.join(OLD));
}
#[cfg(windows)]
fn wait_for(id: u32, most: Duration) {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE}};
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
        if p.is_null() { return; } // Ended already.
        WaitForSingleObject(p, most.as_millis() as u32);
        CloseHandle(p);
    }
}
#[cfg(not(windows))]
fn wait_for(id: u32, most: Duration) {
    let (end, at) = (std::time::Instant::now() + most, format!("/proc/{id}"));
    while id != 0 && Path::new(&at).exists() && std::time::Instant::now() < end { std::thread::sleep(Duration::from_millis(100)); }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
