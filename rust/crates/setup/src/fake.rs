//! A made-up PC for tests: it lives in one temporary folder, and refuses to change anything outside it.
use crate::system::{Places, Program, Ran, System, Tone, Turn};
use overlay_model::Trouble;
use std::{cell::{Cell, RefCell}, collections::{BTreeMap, VecDeque}, fs, io, path::{Path, PathBuf}, rc::Rc, time::Duration};

/// What becomes of a program that is started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then { Stays, Ends(i32), CannotStart }

pub struct Fake {
    pub root: PathBuf,
    pub is_supported: Cell<bool>,
    pub is_packaged: Cell<bool>,
    pub can_add_task: Cell<bool>,
    pub can_validate: Cell<bool>,
    pub can_connect: Cell<bool>,
    /// Claude has a marketplace of this name already, so adding one fails.
    pub has_marketplace: Cell<bool>,
    pub running: RefCell<Vec<Program>>,
    pub tasks: RefCell<BTreeMap<String, String>>,
    /// What becomes of the next programs that start; when empty they stay.
    pub next: RefCell<VecDeque<Then>>,
    ended: RefCell<BTreeMap<u32, i32>>,
    /// Everything done, in order.
    pub log: RefCell<Vec<String>>,
    pub said: RefCell<Vec<(Tone, String)>>,
    /// A file that can't be written, as if Windows holds it.
    pub locked: RefCell<Vec<PathBuf>>,
    turns: Rc<RefCell<Vec<String>>>,
    paused: Cell<Duration>,
    ids: Cell<u32>,
}
struct Held(String, Rc<RefCell<Vec<String>>>);
impl Drop for Held { fn drop(&mut self) { self.1.borrow_mut().retain(|n| *n != self.0); } }

/// The first bytes of a program for Windows, made with .NET or not, and some words to know it by.
pub fn program(is_dotnet: bool, words: &str) -> Vec<u8> {
    let mut b = vec![0u8; 0x200];
    b[..2].copy_from_slice(b"MZ"); b[0x3C] = 0x80;
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    let at = 0x80 + 24;
    b[at..at + 2].copy_from_slice(&[0x0B, 0x02]);
    b[at + 108] = 16;
    if is_dotnet { b[at + 112 + 14 * 8 + 1] = 0x20; }
    b.extend(words.as_bytes());
    b
}

impl Fake {
    /// `root`: an empty temporary folder.
    pub fn new(root: &Path) -> Fake {
        for n in ["home", "local", "roaming"] { fs::create_dir_all(root.join(n)).unwrap(); }
        Fake { root: root.into(), is_supported: Cell::new(true), is_packaged: Cell::new(true), can_add_task: Cell::new(true), can_validate: Cell::new(true), can_connect: Cell::new(true), has_marketplace: Cell::new(false), running: Default::default(), tasks: Default::default(),
            next: Default::default(), ended: Default::default(), log: Default::default(), said: Default::default(), locked: Default::default(), turns: Default::default(), paused: Default::default(), ids: Cell::new(1000) }
    }
    pub fn runs(&self, path: &Path) -> u32 { self.ids.set(self.ids.get() + 1); self.running.borrow_mut().push(Program { id: self.ids.get(), path: path.into() }); self.ids.get() }
    pub fn is_running(&self, path: &Path) -> bool { self.running.borrow().iter().any(|p| p.path == path) }
    pub fn paused(&self) -> Duration { self.paused.get() }
    pub fn words(&self) -> String { self.said.borrow().iter().map(|s| s.1.clone()).collect::<Vec<_>>().join("\n") }
    pub fn did(&self, what: &str) -> bool { self.log.borrow().iter().any(|l| l.contains(what)) }
    fn note(&self, what: String) { self.log.borrow_mut().push(what); }
    fn may(&self, at: &Path) -> io::Result<()> {
        assert!(at.starts_with(&self.root) && !at.components().any(|c| c.as_os_str() == ".."), "a test wants to change {}", at.display());
        if self.locked.borrow().iter().any(|l| l == at) { return Err(io::Error::from_raw_os_error(32)); }
        Ok(())
    }
}

impl System for Fake {
    fn places(&self) -> Places { Places { home: self.root.join("home"), local: self.root.join("local"), roaming: self.root.join("roaming"), path: vec![self.root.join("path")] } }
    fn say(&self, tone: Tone, words: &str) { self.said.borrow_mut().push((tone, words.into())); }
    fn is_supported(&self) -> bool { self.is_supported.get() }
    fn is_claude_packaged(&self) -> bool { self.is_packaged.get() }
    fn user(&self) -> String { "PC\\O'Brien & \u{416}".into() }
    fn local_time(&self) -> String { "2026-12-24T18:52:35".into() }
    fn programs(&self, name: &str) -> Vec<Program> {
        self.note(format!("looked for {name}"));
        self.running.borrow().iter().filter(|p| p.path.file_stem().is_some_and(|n| n.eq_ignore_ascii_case(name))).cloned().collect()
    }
    fn program(&self, id: u32) -> Option<PathBuf> { self.running.borrow().iter().find(|p| p.id == id).map(|p| p.path.clone()) }
    fn wait_for(&self, id: u32, _: Duration) -> Option<i32> { if self.program(id).is_some() { None } else { Some(self.ended.borrow().get(&id).copied().unwrap_or(0)) } }
    fn pause(&self, time: Duration) { self.paused.set(self.paused.get() + time); }
    fn task(&self, name: &str) -> Option<String> { self.tasks.borrow().get(name).cloned() }
    fn take_turn(&self, name: &str, _: Duration) -> Option<Turn> {
        if self.turns.borrow().iter().any(|n| n == name) { return None; }
        self.turns.borrow_mut().push(name.into());
        Some(Box::new(Held(name.into(), self.turns.clone())))
    }

    fn stop(&self, id: u32) { self.note(format!("stop {}", self.program(id).unwrap_or_default().display())); self.running.borrow_mut().retain(|p| p.id != id); }
    fn start(&self, program: &Path, args: &str, _: &Path) -> Result<u32, Trouble> {
        self.note(format!("start {} {args}", program.display()));
        let then = self.next.borrow_mut().pop_front().unwrap_or(Then::Stays);
        if then == Then::CannotStart || !program.is_file() { return Err(Trouble::new("It could not start")); }
        let id = self.runs(program);
        if let Then::Ends(code) = then { self.running.borrow_mut().retain(|p| p.id != id); self.ended.borrow_mut().insert(id, code); }
        Ok(id)
    }
    fn run(&self, program: &Path, args: &[&str]) -> Ran {
        if let ["--connect", app] = args { self.note(format!("connect {app} with {}", program.display())); return Ran { is_ok: self.can_connect.get() && program.is_file(), out: String::new() }; }
        self.note(format!("claude {}", args.join(" ")));
        let is_ok = match args { ["plugin", "validate", ..] => self.can_validate.get(), ["plugin", "marketplace", "add", ..] => !self.has_marketplace.get(), ["plugin", "marketplace", "remove", ..] => self.has_marketplace.replace(false), _ => true };
        let is_there = self.did(&format!("claude plugin install {}", crate::install::MOD));
        Ran { is_ok, out: if args == ["plugin", "list"] && is_there { format!("Installed plugins:\n  {}", crate::install::MOD) } else { String::new() } }
    }
    fn add_task(&self, name: &str, xml: &str) -> Result<(), Trouble> {
        self.note(format!("add task {name}"));
        if !self.can_add_task.get() { return Err(Trouble::new("No")); }
        self.tasks.borrow_mut().insert(name.into(), xml.into());
        Ok(())
    }
    fn remove_task(&self, name: &str) -> Result<(), Trouble> { self.note(format!("remove task {name}")); self.tasks.borrow_mut().remove(name); Ok(()) }
    fn save_link(&self, link: &Path, program: &Path, args: &str) -> Result<(), Trouble> {
        let put = || { self.make_folder(link.parent().unwrap())?; self.write(link, format!("{} {args}", program.display()).as_bytes()) };
        put().map_err(|e: io::Error| Trouble::new(e.to_string()))
    }
    fn make_folder(&self, folder: &Path) -> io::Result<()> { self.may(folder)?; fs::create_dir_all(folder) }
    fn write(&self, file: &Path, data: &[u8]) -> io::Result<()> { self.may(file)?; fs::write(file, data) }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> { self.may(from)?; self.may(to)?; fs::rename(from, to) }
    /// A program that runs can't be deleted, as on Windows.
    fn delete(&self, file: &Path) -> io::Result<()> {
        self.may(file)?;
        if self.is_running(file) { return Err(io::Error::from_raw_os_error(5)); }
        match fs::remove_file(file) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
    }
    fn delete_folder(&self, folder: &Path) -> io::Result<()> { self.may(folder)?; match fs::remove_dir_all(folder) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }
    fn delete_empty(&self, folder: &Path) -> io::Result<()> { self.may(folder)?; if fs::read_dir(folder).is_ok_and(|mut a| a.next().is_none()) { fs::remove_dir(folder) } else { Ok(()) } }
}
