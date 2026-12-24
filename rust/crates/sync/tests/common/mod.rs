#![allow(dead_code)]
use overlay_model::Trouble;
use overlay_sync::*;
use std::{cell::RefCell, collections::HashMap, fs, io::{Cursor, Write}, path::{Path, PathBuf}, rc::Rc, time::SystemTime};

/// A folder of the test's own, which goes away at the end.
pub struct Play { pub dir: PathBuf, pub saves: Saves }
pub type Copy = HashMap<String, Vec<u8>>;
/// The save points made: label, and what is in them.
pub type Saves = Rc<RefCell<Vec<(String, Copy)>>>;

impl Play {
    pub fn new(name: &str) -> Play {
        let dir = std::env::temp_dir().join(format!("overlay-sync-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("home")).unwrap();
        Play { dir, saves: Default::default() }
    }
    pub fn places(&self) -> Places { Places { big: vec![self.dir.join("home").join("me")], saves: self.dir.join("saves") } }
    pub fn folder(&self, name: &str) -> String { let p = self.dir.join(name); fs::create_dir_all(&p).unwrap(); p.to_str().unwrap().to_string() + std::path::MAIN_SEPARATOR_STR }
    pub fn sync(&self, record: &str) -> GitSync { GitSync::new(self.dir.join(record), self.places()) }
    /// A folder with a link.
    pub fn linked(&self, name: &str) -> (String, GitSync) { let (p, s) = (self.folder(name), self.sync(&format!("{name}.json"))); s.set_url(&p, "https://github.com/me/shop"); (p, s) }
    pub fn save(&self) -> impl FnMut(&str, &str) -> Result<Holds, Trouble> + use<> { saver(self.saves.clone(), || {}) }
    pub fn run(&self, s: &GitSync, p: &str, take_all: bool, zip: &[u8]) -> Result<Outcome, Trouble> { s.run(p, take_all, false, &|_| Ok(zip.to_vec()), &mut self.save()) }
    pub fn ask(&self, s: &GitSync, p: &str, zip: &[u8]) -> Outcome { s.run(p, false, true, &|_| Ok(zip.to_vec()), &mut self.save()).unwrap() }
}
impl Drop for Play { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }

fn stamp(p: &Path) -> Option<(u64, SystemTime)> { let m = fs::metadata(p).ok()?; Some((m.len(), m.modified().ok()?)) }

/// Like the real save points: files over 100 MB, in use, or in node_modules are not in it. `then` runs once it is made.
pub fn saver(saves: Saves, then: impl Fn()) -> impl FnMut(&str, &str) -> Result<Holds, Trouble> {
    move |folder, label| {
        let (mut copy, mut held) = (Copy::new(), HashMap::new());
        let mut dirs = vec![PathBuf::from(folder)];
        while let Some(d) = dirs.pop() {
            for e in fs::read_dir(d).unwrap().flatten() {
                let (kind, path) = (e.file_type().unwrap(), e.path());
                if kind.is_dir() { if e.file_name() != "node_modules" { dirs.push(path); } }
                else if kind.is_file() && e.metadata().unwrap().len() <= 100 << 20 {
                    let at = path.strip_prefix(folder).unwrap().to_str().unwrap().replace('\\', "/");
                    let Ok(data) = fs::read(&path) else { continue };
                    held.insert(at.clone(), stamp(&path));
                    copy.insert(at, data);
                }
            }
        }
        saves.borrow_mut().push((label.into(), copy));
        then();
        Ok(Box::new(move |at: &str, p: &Path| held.get(at).is_some_and(|s| *s == stamp(p))))
    }
}

/// A zip as GitHub makes them, from places and texts.
pub fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (at, text) in files { z.start_file(format!("shop-main/{at}"), zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(text.as_bytes()).unwrap(); }
    z.finish().unwrap().into_inner()
}
pub fn w(p: &str, at: &str, text: &str) { let f = Path::new(p).join(at); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, text).unwrap(); }
pub fn r(p: &str, at: &str) -> Option<String> { fs::read_to_string(Path::new(p).join(at)).ok() }
/// All files in a folder.
pub fn all(p: &str) -> Vec<String> {
    let (mut out, mut dirs) = (Vec::new(), vec![PathBuf::from(p)]);
    while let Some(d) = dirs.pop() { for e in fs::read_dir(d).unwrap().flatten() { if e.path().is_dir() { dirs.push(e.path()); } else { out.push(e.path().strip_prefix(p).unwrap().to_str().unwrap().replace('\\', "/")); } } }
    out.sort();
    out
}
#[cfg(windows)]
pub fn link(link: &str, to: &str) { assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &link.replace('/', "\\"), &to.trim_end_matches('\\').replace('/', "\\")]).stdout(std::process::Stdio::null()).status().unwrap().success()); }
#[cfg(not(windows))]
pub fn link(link: &str, to: &str) { std::os::unix::fs::symlink(to, link).unwrap(); }
/// Open so that no other program can use it.
#[cfg(windows)]
pub fn lock(p: &str, at: &str) -> fs::File { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).write(true).share_mode(0).open(Path::new(p).join(at)).unwrap() }
