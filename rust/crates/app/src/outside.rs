//! All that the overlay reaches outside of itself. Tests give their own.
use crate::together::Together;
use overlay_actions::{menu::Page, Paths};
use overlay_model::{App, Provider, Trouble};
use overlay_net::{fire::{Fired, Token}, Link, Pcs};
use overlay_claude::walks::{Found, Walks};
use overlay_titlebar::{chat::Asked, project::{Made, NewProject}, Look};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}};

pub type Read<T> = Arc<dyn Fn() -> Result<T, Trouble> + Send + Sync>;
pub type Download = Arc<dyn Fn(&overlay_sync::Repo) -> Result<Vec<u8>, Trouble> + Send + Sync>;
/// What the title bar's reader is told: which window, or that something may have changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Watching { At(App, Option<u64>), Soon }
/// Fills in the app's own form for a new project, in this window. Takes a while.
pub type MakeProject = Arc<dyn Fn(u64, &NewProject) -> Made + Send + Sync>;
/// Sends a line to the main chat of the project that this window shows; with an id, only when it is that project. Gives the project's id too. Takes a while.
pub type AskProject = Arc<dyn Fn(u64, &str, Option<&str>) -> (Asked, String) + Send + Sync>;
/// The id of the project that this window shows, without doing anything there.
pub type ProjectHere = Arc<dyn Fn(u64) -> Option<String> + Send + Sync>;
/// Starts a scheduled task with these words, once.
pub type Fire = Arc<dyn Fn(&str, &Token, &str) -> Fired + Send + Sync>;
/// Encrypts and decrypts for this person on this PC only.
#[derive(Clone, Copy)]
pub struct Vault { pub seal: fn(&[u8]) -> Option<Vec<u8>>, pub open: fn(&[u8]) -> Option<Vec<u8>> }
pub type StartWatch = Box<dyn FnOnce(Box<dyn FnMut(Look) + Send>) -> Box<dyn Fn(Watching)>>;

/// For the overlay of one app.
pub struct Outside {
    /// The app this overlay is for, and what reads its chats.
    pub app: App,
    pub reader: Box<dyn Provider>,
    /// The same one for the overlays of all apps.
    pub together: Together,
    pub paths: Paths,
    /// Puts the overlay's plugin in Antigravity, or takes it away. Only when the person asks for it.
    pub plugin: Arc<dyn Fn(bool) -> Result<(), Trouble> + Send + Sync>,
    /// Opens a link, or shows a file in its folder. False when that failed.
    pub open: Box<dyn Fn(&Page) -> bool>,
    pub title: Box<dyn Fn(u64) -> String>,
    /// Whether the app's window, or one of this overlay's own, is in front.
    pub is_in_front: Box<dyn Fn(Option<u64>) -> bool>,
    /// Whether Shift is held down, for marking text with a click.
    pub is_shift: Box<dyn Fn() -> bool>,
    pub watch: StartWatch,
    pub make_project: MakeProject,
    pub ask_project: AskProject,
    pub project_here: ProjectHere,
    pub fire: Fire,
    pub vault: Vault,
    pub download: Download,
    /// The text on GitHub that tells the newest version.
    pub published: Read<String>,
    pub update: Read<bool>,
    /// False when the program was made without a key to check updates with: then nothing is tried without being asked.
    pub can_update: bool,
    /// A version that kept falling over here. It is not fetched again by itself.
    pub bad_version: u32,
    /// Starts the new version. Words when that failed.
    pub hand_over: Box<dyn Fn() -> Option<&'static str>>,
    /// Told after 20 seconds: this version works.
    pub stands: Box<dyn Fn()>,
    pub pcs: Option<(Arc<Pcs>, Arc<Link>)>,
    /// What earlier walks took, and how long this saved chat is. Slow.
    pub walked: Arc<dyn Fn(Option<PathBuf>) -> Found + Send + Sync>,
    /// Right after an update.
    pub is_updated: bool,
    /// Opens each menu by itself, one after the other.
    pub tries: bool,
}

/// The file with the number of a version that did not work here.
pub const BAD: &str = "bad-version.txt";

/// The real things, for the overlay of one app.
pub fn real(app: App, paths: Paths, together: Together) -> Outside {
    use overlay_net::{get::system, repo::Repo, update};
    let folder = paths.data.clone();
    let (walks, home) = (Mutex::new(Walks::default()), paths.home.clone());
    let reader: Box<dyn Provider> = match app {
        App::Claude => Box::new(overlay_claude::ClaudeReader::new(&paths.home, &paths.app_data, std::env::var_os("APPDATA").unwrap_or_default(), &folder)),
        // What it may read, and how: see docs/ANTIGRAVITY.md.
        App::Antigravity => Box::new(overlay_antigravity::AntigravityReader::new(overlay_antigravity::default_home(), folder.join(overlay_setup::files::NOTES), overlay_antigravity::usage::find).remember_in(folder.join("antigravity-limits.json"))),
    };
    let pcs = (app == App::Claude).then(|| {
        let name = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "This PC".into());
        (Arc::new(Pcs::new(folder.join("pcs.json"), &name)), Link::new(overlay_net::Net::from_tailscale, Link::PORT, folder.join(overlay_setup::files::LINKING_OFF)))
    });
    let bad_version = std::fs::read_to_string(folder.join(BAD)).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let to = folder.clone();
    Outside {
        app, reader, together, paths, plugin: Arc::new(|_| Err(Trouble::new(overlay_actions::DIDNT_WORK))), open: Box::new(open), title: Box::new(title), is_in_front: Box::new(is_in_front), is_shift: Box::new(is_shift), watch: Box::new(watch), make_project: Arc::new(make_project), ask_project: Arc::new(ask_project), project_here: Arc::new(project_here),
        fire: Arc::new(|task, token, words| overlay_net::fire::fire(&system(), task, token, words)), vault: Vault { seal: overlay_net::vault::seal, open: overlay_net::vault::open },
        download: Arc::new(|r| Repo { owner: r.owner.clone(), name: r.name.clone(), branch: r.branch.clone() }.download(&system())),
        published: Arc::new(|| update::read_published(&system())),
        update: Arc::new(move || update::run_if_newer(&to, &system())),
        can_update: !update::KEYS.is_empty(), bad_version, hand_over: Box::new(|| Some("Didn't work")), stands: Box::new(|| ()), walked: Arc::new(move |open| walks.lock().map(|mut w| w.find(&home, open.as_deref(), overlay_model::time::now())).unwrap_or_default()), pcs, is_updated: false, tries: false,
    }
}

#[cfg(windows)]
fn make_project(window: u64, new: &NewProject) -> Made { overlay_titlebar::Buttons::new(window as isize, &overlay_titlebar::CLAUDE).map_or(Made::No, |b| overlay_titlebar::project::make(&b, new)) }
#[cfg(not(windows))]
fn make_project(_: u64, _: &NewProject) -> Made { Made::No }

#[cfg(windows)]
fn ask_project(window: u64, line: &str, only: Option<&str>) -> (Asked, String) { overlay_titlebar::Buttons::new(window as isize, &overlay_titlebar::CLAUDE).map_or((Asked::Elsewhere, String::new()), |b| overlay_titlebar::chat::ask(&b, line, only)) }
#[cfg(not(windows))]
fn ask_project(_: u64, _: &str, _: Option<&str>) -> (Asked, String) { (Asked::Elsewhere, String::new()) }

#[cfg(windows)]
fn project_here(window: u64) -> Option<String> { overlay_titlebar::chat::project(&overlay_titlebar::Buttons::new(window as isize, &overlay_titlebar::CLAUDE).ok()?) }
#[cfg(not(windows))]
fn project_here(_: u64) -> Option<String> { None }

#[cfg(windows)]
fn watch(on_look: Box<dyn FnMut(Look) + Send>) -> Box<dyn Fn(Watching)> {
    use overlay_titlebar::*;
    let Ok(watch) = Watch::start(|| Uia::new().ok(), on_look) else { return Box::new(|_| ()) };
    Box::new(move |w| match w {
        Watching::At(app, id) => watch.set_target(id.map(|id| Target { window: id as isize, app: TargetApp::of(app) })),
        Watching::Soon => watch.soon(),
    })
}
#[cfg(not(windows))]
fn watch(_: Box<dyn FnMut(Look) + Send>) -> Box<dyn Fn(Watching)> { Box::new(|_| ()) }

/// Links of claude.ai and the Claude app, and the page for ideas about the overlay. No other, whoever asks.
pub(crate) fn may_open(link: &str) -> bool { link.starts_with("https://claude.ai/") || link.starts_with("claude://") || link == overlay_model::ISSUES }

#[cfg(windows)]
mod system {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::HWND, System::Threading::GetCurrentThreadId, UI::{Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT}, Shell::ShellExecuteW, WindowsAndMessaging::*}};

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    /// Only links that `may_open` lets through, and only folders: a file is never opened itself.
    pub fn open(page: &Page) -> bool {
        let (what, args) = match page {
            Page::Web(link) if may_open(link) => (wide(link), None),
            Page::Web(_) => return false,
            Page::Reveal(path) => {
                let path = path.to_string_lossy();
                // Two marks begin the name of another PC, which would be told who is asking.
                if path.contains('"') || path.starts_with("\\\\") || path.starts_with("//") || !Path::new(&*path).exists() { return false; }
                (wide(&format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))), Some(wide(&format!("/select,\"{path}\""))))
            }
        };
        unsafe { ShellExecuteW(null_mut(), null(), what.as_ptr(), args.as_ref().map_or(null(), |a| a.as_ptr()), null(), SW_SHOWNORMAL) as usize > 32 }
    }
    pub fn title(window: u64) -> String {
        let mut words = [0u16; 512];
        let n = unsafe { GetWindowTextW(window as usize as HWND, words.as_mut_ptr(), words.len() as i32) }.max(0) as usize;
        String::from_utf16_lossy(&words[..n])
    }
    pub fn is_shift() -> bool { unsafe { GetKeyState(VK_SHIFT as i32) < 0 } }
    pub fn is_in_front(window: Option<u64>) -> bool {
        unsafe {
            let front = GetForegroundWindow();
            !front.is_null() && (window == Some(front as usize as u64) || GetWindowThreadProcessId(front, null_mut()) == GetCurrentThreadId())
        }
    }
}
#[cfg(not(windows))]
mod system {
    use super::*;
    pub fn open(page: &Page) -> bool {
        let what = match page {
            Page::Web(link) if may_open(link) => link.clone(),
            Page::Web(_) => return false,
            Page::Reveal(path) => match path.parent() { Some(folder) => folder.to_string_lossy().into_owned(), None => return false },
        };
        std::process::Command::new("xdg-open").arg(what).spawn().is_ok()
    }
    pub fn title(_: u64) -> String { String::new() }
    pub fn is_in_front(_: Option<u64>) -> bool { false }
    pub fn is_shift() -> bool { false }
    #[allow(dead_code)]
    fn unused(_: &Path) {}
}
pub use system::open;
use system::{is_in_front, is_shift, title};
