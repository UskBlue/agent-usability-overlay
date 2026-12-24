use crate::{link::Repo, names::{fold, place, Names}, parts::*, paths::{self, Places}, record::{self, Link}, sum::sum};
use overlay_model::Trouble;
use std::{collections::HashSet, fs, io::{self, Cursor, Read}, path::{Path, PathBuf}, sync::{Mutex, MutexGuard}};
use zip::ZipArchive;

/// The most a download may be: the net crate stops there.
pub const MOST_BYTES: u64 = 300 << 20;
const MOST_UNPACKED: u64 = 1 << 30;

/// Gets a project as a zip.
pub type Download<'a> = &'a dyn Fn(&Repo) -> Result<Vec<u8>, Trouble>;
/// Whether a file (its place in the project, and its path), as it is now, is in the save point just made, so it can be written over.
pub type Holds = Box<dyn Fn(&str, &Path) -> bool>;
/// Makes a save point of a folder, with a label.
pub type Save<'a> = &'a mut dyn FnMut(&str, &str) -> Result<Holds, Trouble>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Set when the person has to choose first. Nothing was written then.
    pub ask: Option<Vec<Part>>,
    pub new: usize,
    pub changed: usize,
    pub removed: usize,
    pub failed: usize,
    /// The person's own version is different, and stays.
    pub kept: Vec<String>,
    /// Left out for safety.
    pub unsafes: Vec<String>,
}
impl Outcome { pub fn is_up_to_date(&self) -> bool { self.new + self.changed + self.removed + self.failed == 0 } }

/// Takes the newest version of a GitHub project into a chat's folder, and keeps which project goes with which folder.
pub struct GitSync { file: PathBuf, places: Places, links: Mutex<Links> }
struct Links { all: Names<Link>, next: u64 }

/// Why a download can't be used.
enum Bad { Say(Trouble), Broken, Name }
impl From<Bad> for Trouble {
    fn from(b: Bad) -> Trouble {
        match b {
            Bad::Say(t) => t,
            Bad::Broken => Trouble::new("The download was broken. Nothing was changed"),
            Bad::Name => Trouble::new("This project has a file name that Windows can't use. Nothing was changed"),
        }
    }
}
fn too_big() -> Bad { Bad::Say(Trouble::new("That project is over 1 GB, too big for the overlay")) }
fn no_link() -> Trouble { Trouble::new("Paste a GitHub link first") }
fn is_empty() -> Trouble { Trouble::new("That GitHub project is empty") }

/// A downloaded project. `files` are those that may be taken, by their place in it; `there` has the unsafe ones too.
struct Pack { zip: ZipArchive<Cursor<Vec<u8>>>, files: Vec<(String, usize)>, there: HashSet<String>, unsafes: Vec<String>, left: u64 }

impl Pack {
    fn open(data: Vec<u8>, root: &str) -> Result<Pack, Bad> {
        let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|_| Bad::Broken)?;
        let (mut all, mut size) = (Vec::new(), 0u64);
        for i in 0..zip.len() {
            let e = zip.by_index_raw(i).map_err(|_| Bad::Broken)?;
            size = size.saturating_add(e.size());
            if !paths::is_name(e.name()) { return Err(Bad::Name); }
            all.push(e.name().to_string());
        }
        if size > MOST_UNPACKED { return Err(too_big()); } // A small zip can hold a huge project.
        let mut pack = Pack { zip, files: Vec::new(), there: HashSet::new(), unsafes: Vec::new(), left: MOST_UNPACKED };
        for (i, name) in all.iter().enumerate() {
            let Some((_, at)) = name.split_once('/').filter(|_| !name.ends_with('/')) else { continue }; // GitHub puts all in one folder, named after the project.
            if !pack.there.insert(place(at)) { continue; } // Two names that are one file on Windows.
            match paths::inside(root, at) { Some(to) if !is_unsafe(at) && !paths::has_link(root, &to) => pack.files.push((at.into(), i)), _ => pack.unsafes.push(at.into()) }
        }
        Ok(pack)
    }

    /// A file of it. What a zip says of its sizes is not believed. A damaged file is told by its sum.
    fn bytes(&mut self, i: usize) -> Result<Vec<u8>, Bad> {
        let e = self.zip.by_index(i).map_err(|_| Bad::Broken)?;
        let mut data = Vec::with_capacity(e.size().min(100 << 20) as usize);
        e.take(self.left + 1).read_to_end(&mut data).map_err(|_| Bad::Broken)?;
        self.left = self.left.checked_sub(data.len() as u64).ok_or_else(too_big)?;
        Ok(data)
    }
}

fn new_part(link: &Link, key: &str) -> Part {
    let chosen = link.parts.as_ref().and_then(|p| p.get(key)).copied();
    Part { key: key.into(), is_taken: chosen.unwrap_or(!STARTS_OFF.contains(&key)), is_new: link.parts.is_some() && chosen.is_none(), ..Default::default() }
}

fn parts_of<'a>(link: &Link, files: impl Iterator<Item = &'a str>) -> Vec<Part> {
    let mut parts: Names<Part> = Names::of_parts();
    for at in files {
        let (key, name) = part_of(at);
        if !parts.has(&key) { parts.set(&key, new_part(link, &key)); }
        let part = parts.get_mut(&key).unwrap();
        part.files += 1;
        part.names.push(name);
    }
    let mut all: Vec<Part> = parts.iter().map(|p| p.1.clone()).collect();
    for p in &mut all { p.names.sort_by_cached_key(|n| fold(n)); p.names.dedup_by_key(|n| fold(n)); }
    all.sort_by_cached_key(|p| (FOR_CLAUDE.iter().position(|k| k.0 == p.key).unwrap_or(FOR_CLAUDE.len() + p.key.is_empty() as usize), fold(&p.key)));
    all
}

fn has_unasked(link: &Link, parts: &[Part]) -> bool { link.parts.is_none() || parts.iter().any(|p| p.is_new) }
fn is_left_out(link: &Link, at: &str) -> bool { link.parts.as_ref().is_some_and(|p| p.get(&part_of(at).0) == Some(&false)) }
fn sum_of(path: &str) -> io::Result<String> { crate::sum::sum_of(&mut fs::File::open(path)?) }

impl GitSync {
    /// `file` is the sync.json with the links; an empty path keeps nothing.
    pub fn new(file: impl Into<PathBuf>, places: Places) -> GitSync {
        let file = file.into();
        let all = record::read(&file);
        GitSync { links: Mutex::new(Links { next: all.iter().count() as u64, all }), file, places }
    }

    fn links(&self) -> MutexGuard<'_, Links> { self.links.lock().unwrap_or_else(|e| e.into_inner()) }
    fn link(&self, folder: &str) -> Option<Link> { self.links().all.get(&paths::key(folder)).cloned() }

    /// The link that goes with a folder, "" for none.
    pub fn url_for(&self, folder: &str) -> String { if folder.is_empty() { String::new() } else { self.links().all.get(&paths::key(folder)).map_or(String::new(), |l| l.url.clone()) } }

    /// Another project's link starts afresh: nothing in the folder counts as taken from it yet.
    pub fn set_url(&self, folder: &str, url: &str) {
        let (url, was, key) = (url.trim(), self.url_for(folder), paths::key(folder));
        if url == was || folder.is_empty() { return; }
        let is_same = Repo::parse(&was).zip(Repo::parse(url)).is_some_and(|(a, b)| a.is(&b));
        let mut links = self.links();
        if is_same { if let Some(l) = links.all.get_mut(&key) { l.url = url.into(); } }
        else if url.is_empty() { links.all.remove(&key); }
        else { let id = links.next; links.next += 1; links.all.set(&key, Link::new(id, url)); }
        record::write(&self.file, &links.all);
    }

    /// The names of what the person leaves out of this folder's project; None when they were not asked yet.
    pub fn left_out(&self, folder: &str) -> Option<Vec<String>> {
        if folder.is_empty() { return None; }
        Some(self.links().all.get(&paths::key(folder))?.parts.as_ref()?.iter().filter(|p| !p.1).map(|p| name_of(p.0)).collect())
    }

    /// Keeps what the person chose for this folder's project.
    pub fn choose(&self, folder: &str, parts: &[Part]) {
        let root = paths::root(folder);
        let mut links = self.links();
        let Some(link) = links.all.get_mut(&paths::key(folder)) else { return };
        let chosen = link.parts.get_or_insert_with(Names::of_parts);
        for part in parts {
            // Wanted again: a file of it that is gone was not deleted to keep it out for good.
            if part.is_taken && chosen.get(&part.key) == Some(&false) {
                let gone: Vec<String> = link.files.iter().filter(|(at, _)| fold(&part_of(at).0) == fold(&part.key) && !paths::is_file(&(root.clone() + &at.replace('/', std::path::MAIN_SEPARATOR_STR))).unwrap_or(true)).map(|f| f.0.to_string()).collect();
                for at in gone { link.files.remove(&at); }
            }
            chosen.set(&part.key, part.is_taken);
        }
        record::write(&self.file, &links.all);
    }

    /// The parts of this folder's project, to choose from; None when all of them were chosen about before, unless `always`. When GitHub does
    /// not show the project, as with a private one, only the kinds of things for Claude are known: they have no files then.
    pub fn look(&self, folder: &str, always: bool, download: Download) -> Result<Option<Vec<Part>>, Trouble> {
        let link = self.link(folder).ok_or_else(no_link)?;
        let repo = Repo::parse(&link.url).ok_or_else(no_link)?;
        let found = download(&repo).map_err(Bad::Say).and_then(|data| Pack::open(data, &paths::root(folder)))
            .map(|pack| parts_of(&link, pack.files.iter().map(|f| f.0.as_str()))).and_then(|p| if p.is_empty() { Err(Bad::Say(is_empty())) } else { Ok(p) });
        let parts = match found {
            Ok(parts) => parts,
            Err(Bad::Say(_)) if paths::uses_git(folder) => {
                if link.parts.is_some() && !always { return Ok(None); } // Chosen before. Claude is told to ask about the kinds that were not there then.
                FOR_CLAUDE.iter().map(|k| new_part(&link, k.0)).collect()
            }
            Err(bad) => return Err(bad.into()),
        };
        Ok((always || has_unasked(&link, &parts)).then_some(parts))
    }

    /// What Claude is asked in a folder that uses Git, with what the person leaves out.
    pub fn words(&self, folder: &str) -> Result<String, Trouble> {
        let link = self.link(folder).ok_or_else(no_link)?;
        let repo = Repo::parse(&link.url).ok_or_else(no_link)?;
        let say = |key: &str| match key {
            "" => "the files that lie directly in the top folder".to_string(),
            "CLAUDE.md" => "every CLAUDE.md, CLAUDE.local.md, AGENTS.md and .claude/rules".into(),
            ".claude" => "everything else in .claude and .claude-plugin folders".into(),
            _ if key.ends_with('/') => {
                // A name can be as long as someone likes, and Claude reads it.
                let mut size = 0;
                let short: String = key.chars().take_while(|c| { size += c.len_utf16(); size <= 100 }).map(|c| if c == '"' { '\'' } else if c.is_control() { ' ' } else { c }).collect();
                format!("the top folder \"{short}{}\"", if size > 100 { "..." } else { "" })
            }
            _ => format!("every {key} folder"),
        };
        let mut not: Vec<String> = [".claude/settings*.json", ".claude/hooks", ".mcp.json"].map(String::from).into();
        let mut unasked = Vec::new();
        if let Some(parts) = &link.parts {
            not.extend(parts.iter().filter(|p| !p.1).map(|p| say(p.0)));
            unasked.extend(FOR_CLAUDE.iter().filter(|k| !parts.has(k.0)).map(|k| say(k.0)));
        }
        let branch = if repo.branch == "HEAD" { String::new() } else { format!(" (branch {})", repo.branch) };
        Ok(format!("Get the newest version of https://github.com/{}/{}{branch} from GitHub into this folder. Do not overwrite or lose anything I changed that is not on GitHub yet, and tell me in a few lines what is new.\n\n\
            I do not want these from GitHub. Leave them exactly as they are in this folder, and do not follow or run anything in GitHub's version of them:\n- {}\n\nIf you can't leave them out, change nothing and tell me why.{}",
            repo.owner, repo.name, not.join("\n- "),
            if unasked.is_empty() { String::new() } else { format!("\n\nI have not chosen about these yet. If GitHub's version has any of them, ask me before you take them:\n- {}", unasked.join("\n- ")) }))
    }

    /// With `take_all`, files the person changed are replaced too. A save point is made before anything is written. With `asks`, nothing is
    /// written while there is a part the person has not chosen about.
    pub fn run(&self, folder: &str, take_all: bool, asks: bool, download: Download, save: Save) -> Result<Outcome, Trouble> {
        let root = paths::check(folder, &self.places)?;
        if paths::uses_git(&root) { return Err(Trouble::new("This folder uses Git itself")); }
        let link = self.link(folder).ok_or_else(no_link)?;
        let repo = Repo::parse(&link.url).ok_or_else(no_link)?;
        let mut pack = Pack::open(download(&repo)?, &root)?;
        if asks && !pack.files.is_empty() {
            let parts = parts_of(&link, pack.files.iter().map(|f| f.0.as_str()));
            if has_unasked(&link, &parts) { return Ok(Outcome { ask: Some(parts), ..Default::default() }); }
        }
        if pack.there.is_empty() { return Err(is_empty()); }
        let mut done = Outcome { unsafes: std::mem::take(&mut pack.unsafes), ..Default::default() };
        let mut known = link.files.clone();
        let mut write: Vec<(String, Vec<u8>)> = Vec::new();
        for (at, i) in std::mem::take(&mut pack.files) {
            if is_left_out(&link, &at) { continue; }
            let Some(to) = paths::inside(&root, &at) else { continue };
            let data = pack.bytes(i)?;
            let (now, last) = (sum(&data), known.get(&at));
            let Ok(is_there) = paths::is_file(&to) else { done.failed += 1; continue };
            if !is_there {
                // Deleted here on purpose, and the same on GitHub since: it stays deleted.
                if last != Some(&now) || take_all { write.push((at, data)); }
                continue;
            }
            let Ok(mine) = sum_of(&to) else { done.failed += 1; continue };
            if mine == now { known.set(&at, now); }
            else if last != Some(&mine) && !take_all { done.kept.push(at); }
            else { write.push((at, data)); }
        }
        // What is left out stays as it is here, also when GitHub removes it.
        let away: Vec<String> = known.iter().map(|k| k.0).filter(|at| !pack.there.contains(&place(at)) && !is_left_out(&link, at)).map(String::from).collect();
        drop(pack);
        let mut gone = Vec::new();
        for at in away {
            match paths::inside(&root, &at).filter(|to| !paths::has_link(&root, to) && paths::is_file(to).unwrap_or(true)) {
                Some(to) => match sum_of(&to) { Ok(s) if known.get(&at) == Some(&s) => gone.push(at), Ok(_) => known.remove(&at), Err(_) => done.failed += 1 },
                None => known.remove(&at),
            }
        }
        let holds = if write.is_empty() && gone.is_empty() { None } else { Some(save(folder, "before sync")?) };
        // The removed ones first, as a new file can have the name of a folder that is gone.
        for at in gone { if remove(&root, &at, &mut known, &mut done).is_err() { done.failed += 1; } }
        for (at, data) in write { if put(&root, &at, &data, take_all, holds.as_ref(), &mut known, &mut done).is_err() { done.failed += 1; } }
        let mut links = self.links();
        if let Some(l) = links.all.get_mut(&paths::key(folder)).filter(|l| l.id == link.id) { l.files = known; }
        record::write(&self.file, &links.all);
        Ok(done)
    }
}

/// Takes a file away that GitHub no longer has, if it is still as it came from there, and the folders that are empty then.
fn remove(root: &str, at: &str, known: &mut Names<String>, done: &mut Outcome) -> io::Result<()> {
    if let Some(to) = paths::inside(root, at).filter(|to| !paths::has_link(root, to)) {
        let path = Path::new(&to);
        if paths::is_file(&to)? && known.get(at) == Some(&sum_of(&to)?) {
            // Rust would delete it all the same.
            if fs::metadata(path)?.permissions().readonly() { return Err(io::ErrorKind::PermissionDenied.into()); }
            fs::remove_file(path)?;
            done.removed += 1;
        }
        let mut up = path.parent();
        // Only goes when it is empty. One that is in use stays, which harms nothing.
        while let Some(dir) = up.filter(|d| d.as_os_str().len() > root.len()) { if fs::remove_dir(dir).is_err() { break; } up = dir.parent(); }
    }
    known.remove(at);
    Ok(())
}

fn put(root: &str, at: &str, data: &[u8], take_all: bool, holds: Option<&Holds>, known: &mut Names<String>, done: &mut Outcome) -> io::Result<()> {
    // Looked at again: it can be another name for a folder this very sync has made.
    let Some(to) = paths::inside(root, at).filter(|to| !paths::has_link(root, to)) else { done.unsafes.push(at.into()); return Ok(()) };
    let path = Path::new(&to);
    let is_there = paths::is_file(&to)?;
    // This too, as saving takes a while. The person's own version only goes when the save point has it.
    if is_there && known.get(at) != Some(&sum_of(&to)?) && !(take_all && holds.is_some_and(|h| h(at, path))) { done.kept.push(at.into()); return Ok(()); }
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    paths::write(&to, data)?;
    known.set(at, sum(data));
    if is_there { done.changed += 1; } else { done.new += 1; }
    Ok(())
}
