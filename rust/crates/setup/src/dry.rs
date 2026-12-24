//! Tells what would change, and changes nothing.
use crate::system::{Places, Program, Ran, System, Tone, Turn};
use overlay_model::Trouble;
use std::{io, path::{Path, PathBuf}, time::Duration};

pub struct Dry<'a>(pub &'a dyn System);
impl Dry<'_> { fn would(&self, words: String) { self.0.say(Tone::Plain, &format!("        would {words}")); } }

impl System for Dry<'_> {
    fn places(&self) -> Places { self.0.places() }
    fn say(&self, tone: Tone, words: &str) { self.0.say(tone, words) }
    fn is_supported(&self) -> bool { self.0.is_supported() }
    fn is_claude_packaged(&self) -> bool { self.0.is_claude_packaged() }
    fn user(&self) -> String { self.0.user() }
    fn local_time(&self) -> String { self.0.local_time() }
    fn programs(&self, name: &str) -> Vec<Program> { self.0.programs(name) }
    fn program(&self, id: u32) -> Option<PathBuf> { self.0.program(id) }
    /// 0 is the one it would have started: that stays up.
    fn wait_for(&self, id: u32, _: Duration) -> Option<i32> { (id != 0).then_some(0) }
    fn pause(&self, _: Duration) {}
    fn task(&self, name: &str) -> Option<String> { self.0.task(name) }
    fn take_turn(&self, _: &str, _: Duration) -> Option<Turn> { None }

    fn stop(&self, id: u32) { self.would(format!("end {}", self.0.program(id).unwrap_or_default().display())); }
    fn start(&self, program: &Path, args: &str, _: &Path) -> Result<u32, Trouble> { self.would(format!("start {} {args}", program.display())); Ok(0) }
    /// As if it went well.
    fn run(&self, program: &Path, args: &[&str]) -> Ran { self.would(format!("run {} {}", program.display(), args.join(" "))); Ran { is_ok: true, out: crate::install::MOD.into() } }
    fn add_task(&self, name: &str, _: &str) -> Result<(), Trouble> { self.would(format!("add the Windows task \"{name}\"")); Ok(()) }
    fn remove_task(&self, name: &str) -> Result<(), Trouble> { self.would(format!("remove the Windows task \"{name}\"")); Ok(()) }
    fn save_link(&self, link: &Path, _: &Path, _: &str) -> Result<(), Trouble> { self.would(format!("make the link {}", link.display())); Ok(()) }
    fn make_folder(&self, folder: &Path) -> io::Result<()> { if !folder.exists() { self.would(format!("make the folder {}", folder.display())); } Ok(()) }
    fn write(&self, file: &Path, data: &[u8]) -> io::Result<()> { self.would(format!("write {} ({} bytes)", file.display(), data.len())); Ok(()) }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> { self.would(format!("rename {} to {}", from.display(), to.display())); Ok(()) }
    fn delete(&self, file: &Path) -> io::Result<()> { if file.exists() { self.would(format!("delete {}", file.display())); } Ok(()) }
    fn delete_folder(&self, folder: &Path) -> io::Result<()> { if folder.exists() { self.would(format!("delete the folder {}", folder.display())); } Ok(()) }
    fn delete_empty(&self, folder: &Path) -> io::Result<()> { if folder.exists() { self.would(format!("delete {}, if nothing is left in it", folder.display())); } Ok(()) }
}
