//! Everything setup changes on the PC, or asks Windows about, goes through here, so the tests can use a made-up PC.
//! Files are only read directly, always below `Places`; every change to one goes through here too.
use overlay_model::Trouble;
use std::{any::Any, fs, io::{self, Write}, path::{Path, PathBuf}, time::Duration};

/// The person's own folders.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// %USERPROFILE%
    pub home: PathBuf,
    /// %LOCALAPPDATA%
    pub local: PathBuf,
    /// %APPDATA%
    pub roaming: PathBuf,
    /// The folders in PATH.
    pub path: Vec<PathBuf>,
}
impl Places {
    /// Where Install puts everything.
    pub fn target(&self) -> PathBuf { self.home.join("UsageButton") }
    pub fn app(&self) -> PathBuf { self.target().join("app") }
    pub fn exe(&self) -> PathBuf { self.app().join(crate::files::EXE) }
    pub fn mod_folder(&self) -> PathBuf { self.target().join("mod") }
    fn menu(&self) -> PathBuf { self.roaming.join("Microsoft").join("Windows").join("Start Menu").join("Programs") }
    pub fn menu_link(&self) -> PathBuf { self.menu().join("Agent Usability Overlay.lnk") }
    /// An earlier version could start with Windows.
    pub fn start_link(&self) -> PathBuf { self.menu().join("Startup").join("Claude Usability Overlay.lnk") }
    /// Waits for Antigravity, for those who asked for it.
    pub fn wait_link(&self) -> PathBuf { self.menu().join("Startup").join("Agent Usability Overlay for Antigravity.lnk") }
    /// The Start menu link under the project's name from before.
    pub fn menu_link_before(&self) -> PathBuf { self.menu().join("Claude Usability Overlay.lnk") }
    /// From earlier versions, under their old names.
    pub fn old_links(&self) -> [PathBuf; 4] { [self.menu_link_before(), self.menu().join("Startup").join("Claude Usability Overlay for Antigravity.lnk"), self.menu().join("Usage button for Claude.lnk"), self.menu().join("Startup").join("Usage button for Claude.lnk")] }
    /// Claude Code's own folder.
    pub fn claude(&self) -> PathBuf { self.home.join(".claude") }
    /// The overlay's plugin in Antigravity. The same folder as in overlay-antigravity.
    pub fn antigravity_plugin(&self) -> PathBuf { self.home.join(".gemini").join("config").join("plugins").join("usability-overlay") }
    pub fn save_points(&self) -> PathBuf { self.home.join("Claude save points") }
}

/// How a line looks: Title is cyan, Good is green, Warning is yellow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone { Plain, Title, Good, Warning }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program { pub id: u32, pub path: PathBuf }
#[derive(Debug, Clone, Default)]
pub struct Ran { pub is_ok: bool, pub out: String }
/// Kept while this is the one overlay that runs.
pub type Turn = Box<dyn Any>;

pub trait System {
    fn places(&self) -> Places;
    fn say(&self, tone: Tone, words: &str);

    // Only looks.
    /// 64-bit Windows 10 or 11.
    fn is_supported(&self) -> bool;
    /// Windows only writes down the start of the Claude app when it is installed as a Windows app package, as it is now.
    fn is_claude_packaged(&self) -> bool;
    /// DOMAIN\name of who runs this.
    fn user(&self) -> String;
    /// 2026-12-24T18:52:35, in the PC's own time.
    fn local_time(&self) -> String;
    /// The programs that run now under this name, without ".exe".
    fn programs(&self, name: &str) -> Vec<Program>;
    /// Where a running program is; None when it has ended.
    fn program(&self, id: u32) -> Option<PathBuf>;
    /// None when it still runs after that time; else what it ended with, 0 when that is not known.
    fn wait_for(&self, id: u32, most: Duration) -> Option<i32>;
    fn pause(&self, time: Duration);
    /// The definition of a Windows task of this person; None when there is none.
    fn task(&self, name: &str) -> Option<String>;
    /// None when another program still has this name after that time.
    fn take_turn(&self, name: &str, most: Duration) -> Option<Turn>;

    // Changes something.
    fn stop(&self, id: u32);
    /// Through the shell: a program started directly can inherit this one's open ports, and My PCs could then never listen again. Returns its id.
    fn start(&self, program: &Path, args: &str, folder: &Path) -> Result<u32, Trouble>;
    /// Runs a program without a window, waits for it and reads what it wrote.
    fn run(&self, program: &Path, args: &[&str]) -> Ran;
    fn add_task(&self, name: &str, xml: &str) -> Result<(), Trouble>;
    fn remove_task(&self, name: &str) -> Result<(), Trouble>;
    fn save_link(&self, link: &Path, program: &Path, args: &str) -> Result<(), Trouble>;

    fn make_folder(&self, folder: &Path) -> io::Result<()> { fs::create_dir_all(folder) }
    /// On the disk in full when it returns. Only the bytes: a mark from the internet on a copied file does not come along.
    fn write(&self, file: &Path, data: &[u8]) -> io::Result<()> { let mut f = fs::File::create(file)?; f.write_all(data)?; f.sync_all() }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> { fs::rename(from, to) }
    /// Fine when it is not there.
    fn delete(&self, file: &Path) -> io::Result<()> { fine(fs::remove_file(file)) }
    /// With everything in it. Fine when it is not there.
    fn delete_folder(&self, folder: &Path) -> io::Result<()> { fine(fs::remove_dir_all(folder)) }
    /// Only when it is empty. Fine when it is not there.
    fn delete_empty(&self, folder: &Path) -> io::Result<()> {
        if fs::read_dir(folder).is_ok_and(|mut all| all.next().is_none()) { fs::remove_dir(folder) } else { Ok(()) }
    }
}
fn fine(r: io::Result<()>) -> io::Result<()> { match r { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }
