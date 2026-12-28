//! Copies of a project: zip files in "Claude save points" in the person's own folder.
use crate::{failed, local::Local, paths::{self, *}, sha1, shrink::{self, Chain, Kept, Zip}, Paths, Trouble};
use overlay_model::time;
use std::{collections::{HashMap, HashSet}, fs::{self, File}, io::{self, BufWriter, Read, Seek, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering}, Mutex}, thread, time::{Duration, SystemTime}};
use zip::{read::ZipFile, write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MOST: usize = 8;
pub const BIGGEST_FILE: u64 = 100 * 1024 * 1024;
const BIGGEST_FOLDER: u64 = 1024 * 1024 * 1024;
/// Folders that are made again by tools, and Git's own store, which must not be put back in pieces.
const SKIPPED: [&str; 6] = [".git", "node_modules", ".venv", "venv", "__pycache__", ".next"];
const SYSTEM: &str = if cfg!(windows) { "Windows" } else { "The system" };
static ONE: Mutex<()> = Mutex::new(());

type Stamp = (u64, SystemTime);
fn stamp(path: &Path) -> io::Result<Stamp> { let m = fs::metadata(path)?; Ok((m.len(), m.modified()?)) }

#[derive(Debug, Clone)]
pub struct SavePoint {
    /// Its name. An older one can be a smaller ".changes" file beside it, see `shrink`.
    pub file: PathBuf,
    /// "", "before going back" or "before sync".
    pub label: String,
    pub at: Local,
    /// The files not in a copy just made: over 100 MB, in use, or with a name Windows can't open. Empty for one from the list.
    pub left: Vec<String>,
    /// The files in a copy just made, with their size and time then.
    held: HashMap<String, (String, Stamp)>,
}

struct Found { path: PathBuf, at: String, size: u64, modified: Option<SystemTime> }

impl SavePoint {
    /// Where the save points of a folder are.
    pub fn place(paths: &Paths, folder: &str) -> Option<PathBuf> { full(folder).map(|f| place_of(paths, &f)) }

    /// Whether this file, as it is now, is in the copy just made, so it can be written over.
    pub fn holds(&self, at: &str, path: &Path) -> bool { self.held.get(&fold(at)).is_some_and(|h| stamp(path).is_ok_and(|s| s == h.1)) }

    /// Copies the project's files into a new zip, and takes out of the older ones what is the same in it. Files left out are listed
    /// beside it. `keep` is a save point not to touch.
    pub fn save(paths: &Paths, folder: &str, label: &str, keep: Option<&Path>) -> Result<SavePoint, Trouble> {
        let root = paths.check(folder)?;
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let (mut files, mut left) = (Vec::new(), Vec::new());
        walk(&root, "", true, &mut files, &mut left).map_err(|e| if e.kind() == io::ErrorKind::PermissionDenied { Trouble::new(format!("{SYSTEM} doesn't let me read all of this folder")) } else { failed(e) })?;
        if files.iter().map(|f| f.size).filter(|s| *s <= BIGGEST_FILE).sum::<u64>() > BIGGEST_FOLDER { return Err(Trouble::new("This folder is over 1 GB, too big to save")); }
        let place = place_of(paths, &root);
        fs::create_dir_all(&place).map_err(failed)?;
        for half in fs::read_dir(&place).map_err(failed)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "tmp")) { let _ = delete(&half.path()); } // The overlay was closed while it saved.
        let mut at = Local::now();
        let named = |at: Local, end: &str| place.join(format!("{}{}{label}{end}", at.stamp(), if label.is_empty() { "" } else { " " }));
        while named(at, ".zip").exists() || named(at, ".changes").exists() { at.0 += 1; } // The clock can stand still for 16 ms.
        let (half, file) = (named(at, ".tmp"), named(at, ".zip"));
        let mut made = SavePoint { file, label: label.into(), at, left, held: HashMap::new() };
        let before = SavePoint::list(paths, folder);
        let last = before.iter().find_map(|s| shrink::whole(&s.file));
        let done = made.fill(&half, &files, last).and_then(|()| {
            if !made.left.is_empty() { let end = if cfg!(windows) { "\r\n" } else { "\n" }; fs::write(beside(&made.file), made.left.join(end) + end)?; }
            fs::rename(&half, &made.file)
        });
        if let Err(e) = done { let _ = delete(&half); let _ = delete(&beside(&made.file)); return Err(failed(e)); }
        let is_kept = |f: &Path| f == made.file || keep.is_some_and(|k| fold(&k.to_string_lossy()) == fold(&f.to_string_lossy()));
        for old in before.iter().filter(|s| !is_kept(&s.file)) { let _ = shrink::shrink(&old.file, &made.file); }
        clean(SavePoint::list(paths, folder), is_kept);
        Ok(made)
    }

    /// `last` is the newest whole save point: what is still the same is copied over from it, packed as it is.
    fn fill(&mut self, half: &Path, files: &[Found], mut last: Option<Zip>) -> io::Result<()> {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(half)?));
        ahead(files, |f, got| {
            let Some((stamp, data)) = got else { self.left.push(f.at.clone()); return Ok(()) };
            let time = zip_time(Local::of(time::of(stamp.1))).or_else(|| zip_time(Local::now())).unwrap_or_default();
            #[cfg(unix)]
            let mode = fs::metadata(&f.path).ok().map(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()));
            #[cfg(not(unix))]
            let mode = None;
            // Unpacked and compared, so a damaged one is never copied over.
            let same = last.as_mut().and_then(|z| {
                let i = z.index_for_name(&f.at)?;
                let mut e = z.by_index(i).ok()?;
                (e.size() == data.len() as u64 && bytes(&mut e).ok()? == data).then_some(i)
            });
            if let (Some(i), Some(z)) = (same, &mut last) { zip.raw_copy_file_touch(z.by_index_raw(i)?, time, mode)?; }
            else {
                let mut how = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).compression_level(Some(1)).last_modified_time(time);
                if let Some(mode) = mode { how = how.unix_permissions(mode); }
                zip.start_file(f.at.as_str(), how)?;
                zip.write_all(&data)?;
            }
            self.held.insert(fold(&f.at), (f.at.clone(), stamp));
            Ok(())
        })?;
        zip.set_comment(shrink::new_mark())?;
        // Really on the disk, as older ones are going to lean on it.
        zip.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()
    }

    /// The newest first.
    pub fn list(paths: &Paths, folder: &str) -> Vec<SavePoint> {
        let Some(all) = SavePoint::place(paths, folder).and_then(|p| fs::read_dir(p).ok()) else { return Vec::new() };
        let mut all: Vec<(Option<SystemTime>, SavePoint)> = all.flatten().filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let (name, file) = match name.strip_suffix(".changes") {
                Some(n) => (n, Some(e.path().with_extension("zip")).filter(|f| !f.exists())?), // With both there, it was cut off while it got smaller.
                None => (name.get(..name.len().checked_sub(4)?).filter(|n| name[n.len()..].eq_ignore_ascii_case(".zip"))?, e.path()),
            };
            let at = Local::parse(name.get(..23)?)?;
            Some((fs::metadata(e.path()).and_then(|m| m.modified()).ok(), SavePoint { file, at, label: name[23..].trim().into(), left: Vec::new(), held: HashMap::new() }))
        }).collect();
        // By when they were written: the clock on the wall goes back in autumn and on a journey.
        all.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.at.cmp(&a.1.at)));
        all.into_iter().map(|s| s.1).collect()
    }

    /// Makes the project's files as they were. What is there now is saved first. Returns how many files could not be put back.
    pub fn restore(paths: &Paths, folder: &str, file: &Path) -> Result<usize, Trouble> {
        let root = paths.check(folder)?;
        let now = SavePoint::save(paths, folder, "before going back", Some(file))?;
        let mut then_files = { let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); Chain::open(file).map_err(failed)? };
        let (mut lost, mut then) = (0, Names::default());
        for name in then_files.names() { then.add(name); }
        if let Ok(left) = read_text(&beside(file)) {
            let made = fs::metadata(shrink::real(file)).and_then(|m| m.modified()).map_err(failed)?;
            for at in left.lines() {
                then.add(at);
                // Not in the save point either: counted when it is gone, or was changed since.
                if let Some(to) = inside(&root, at) { if !to.is_file() || stamp(&to).is_ok_and(|s| s.1 > made) { lost += 1; } }
            }
        }
        lost += now.left.iter().filter(|at| !then.has(at) && inside(&root, at).is_some_and(|to| to.is_file())).count();
        // First, as an old file may need the name of a new folder. Files made since then go away, but only those that are in the copy just made.
        for (at, _) in now.held.values().filter(|h| !then.has(&h.0)) {
            let Some(to) = inside(&root, at).filter(|to| !has_link(&root, to)) else { lost += 1; continue };
            if !to.is_file() { continue; }
            if !now.holds(at, &to) || unlock(&to).and_then(|_| fs::remove_file(&to)).is_err() { lost += 1; }
        }
        for at in then_files.names().to_vec() { if !now.put_back(&root, then_files.get(&at)).unwrap_or(false) { lost += 1; } }
        Ok(lost)
    }

    fn put_back(&self, root: &Path, kept: Kept) -> io::Result<bool> {
        let Kept { at, data, time, mode } = kept;
        let Some(to) = inside(root, &at).filter(|to| !has_link(root, to)) else { return Ok(false) };
        let data = data?;
        let is_there = to.is_file();
        if is_there && fs::metadata(&to)?.len() == data.len() as u64 && paths::read(&to)? == data { return Ok(true); }
        // Not in the copy just made (over 100 MB, in use, or changed since): what is there is the only one.
        if is_there && !self.holds(&at, &to) { return Ok(false); }
        if let Some(dir) = to.parent() { fs::create_dir_all(dir)?; }
        if to.is_dir() { drop_empty(&to)?; }
        let was = if is_there { unlock(&to)? } else { None };
        let done = write(&to, &data).and_then(|()| match time.and_then(from_zip) {
            Some(at) => File::options().write(true).open(&to)?.set_modified(SystemTime::UNIX_EPOCH + Duration::from_millis(at.utc().max(0) as u64)),
            None => Ok(()),
        });
        #[cfg(unix)]
        if let (false, Some(mode)) = (is_there, mode) { let _ = fs::set_permissions(&to, std::os::unix::fs::PermissionsExt::from_mode(mode & 0o777)); }
        #[cfg(not(unix))]
        let _ = mode;
        if let Some(was) = was { fs::set_permissions(&to, was)?; }
        done.map(|()| true)
    }

    /// "Today 17:52" or "3 Dec 17:52", for the list.
    pub fn when(&self) -> String {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let p = self.at.parts();
        if self.at.day() == Local::now().day() { format!("Today {}", self.at.clock()) } else { format!("{} {} {}", p[2], MONTHS[(p[1] as usize).clamp(1, 12) - 1], self.at.clock()) }
    }
}

/// Keeps the newest 8, and those that they lean on (only when the clock went back can that be an older one).
fn clean(mut all: Vec<SavePoint>, is_kept: impl Fn(&Path) -> bool) {
    let mut n = all.len();
    while n > MOST {
        n -= 1;
        if is_kept(&all[n].file) { continue; }
        let mut needed = HashSet::new();
        for s in all.iter().filter(|s| s.file != all[n].file) {
            match shrink::base(&s.file) { Ok(b) => needed.extend(b), Err(_) => return } // It can't be told what this one needs.
        }
        if needed.contains(&all[n].file) { continue; }
        let old = all.remove(n);
        let (is_whole, small) = (old.file.exists(), shrink::changes(&old.file));
        if (!is_whole || delete(&old.file).is_ok()) && (!small.exists() || delete(&small).is_ok()) { let _ = delete(&beside(&old.file)); }
    }
}

/// The name has a sum of the whole path in it, so two folders with one name are kept apart.
fn place_of(paths: &Paths, whole: &Path) -> PathBuf {
    let text = whole.to_string_lossy();
    let name = whole.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    paths.saves.join(format!("{name} {}", sha1::short(&if cfg!(windows) { lower(&text) } else { text.into_owned() })))
}

/// Small letters just as .NET makes them, or the save points of the C# version would not be found.
fn lower(s: &str) -> String { s.chars().map(lower_char).collect() }
pub fn lower_char(c: char) -> char {
    if c.is_ascii() { return c.to_ascii_lowercase(); }
    // Letters Windows' own list does not have, compared with .NET one by one.
    if matches!(c as u32, 0x1C5 | 0x1C8 | 0x1CB | 0x1F2 | 0x37F | 0x3F4 | 0x524..=0x52F | 0x10C7 | 0x10CD | 0x13A0..=0x13F5 | 0x1C89..=0x1CBF | 0x1E9E | 0x2126 | 0x212B | 0x2C2F | 0x2C70 | 0x2C7E | 0x2C7F
        | 0x2CEB..=0x2CF2 | 0xA660 | 0xA698..=0xA69B | 0xA78D..=0xA7F5 | 0xAB6C | 0xAB6D | 0x10000..) { return c; }
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) { (Some(l), None) if !l.is_ascii() => l, _ => c }
}

fn beside(zip: &Path) -> PathBuf { zip.with_extension("left-out.txt") }

fn zip_time(at: Local) -> Option<zip::DateTime> {
    let p = at.parts();
    if !(1980..2100).contains(&p[0]) { return None; }
    zip::DateTime::from_date_and_time(p[0] as u16, p[1] as u8, p[2] as u8, p[3] as u8, p[4] as u8, p[5] as u8).ok()
}
fn from_zip(t: zip::DateTime) -> Option<Local> { Local::parse(&format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}.000", t.year(), t.month(), t.day(), t.hour(), t.minute(), t.second())) }

fn walk(dir: &Path, at: &str, is_top: bool, files: &mut Vec<Found>, odd: &mut Vec<String>) -> io::Result<()> {
    let mut turn = 0;
    let mut all = loop {
        match fs::read_dir(dir).and_then(|all| all.collect::<io::Result<Vec<_>>>()) {
            Ok(all) => break all,
            Err(e) if e.kind() == io::ErrorKind::NotFound && !is_top => return Ok(()), // Gone since its parent was read.
            Err(e) if e.kind() != io::ErrorKind::PermissionDenied || is_top || turn == 3 => return Err(e),
            Err(_) => { turn += 1; thread::sleep(Duration::from_millis(20)); } // As Windows also says of a folder that is just being deleted.
        }
    };
    all.sort_by_key(|e| e.file_name());
    let mut dirs = Vec::new();
    for e in all {
        let raw = e.file_name();
        let at = format!("{at}{}", raw.to_string_lossy());
        let Ok(kind) = e.file_type() else { continue };
        let Some(name) = raw.to_str().filter(|n| !is_odd(dir, n)) else { odd.push(at); continue };
        if kind.is_symlink() { continue; }
        if kind.is_dir() { if !SKIPPED.iter().any(|s| s.eq_ignore_ascii_case(name)) { dirs.push((e.path(), at + "/")); } continue; }
        if !kind.is_file() { odd.push(at); continue; } // A pipe or the like would be waited for forever.
        let Ok(m) = e.metadata() else { continue };
        files.push(Found { path: e.path(), at, size: m.len(), modified: m.modified().ok() });
    }
    for (dir, at) in dirs { walk(&dir, &at, false, files, odd)?; }
    Ok(())
}

/// The files in order, read a few at a time: the first look at a new file mostly waits, for the virus scanner. None for one that can't be read.
fn ahead(files: &[Found], mut each: impl FnMut(&Found, Option<(Stamp, Vec<u8>)>) -> io::Result<()>) -> io::Result<()> {
    let get = |f: &Found| -> Option<(Stamp, Vec<u8>)> {
        f.modified?;
        let s = stamp(&f.path).ok()?;
        if s.0 > BIGGEST_FILE { return None; }
        paths::read(&f.path).ok().map(|d| (s, d))
    };
    let mut from = 0;
    while from < files.len() {
        let (mut to, mut size) = (from + 1, files[from].size);
        while to < files.len() && to - from < 64 && size + files[to].size < 16 << 20 { size += files[to].size; to += 1; }
        let part = &files[from..to];
        let slots: Vec<Mutex<Option<(Stamp, Vec<u8>)>>> = part.iter().map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        let work = || loop { let i = next.fetch_add(1, Ordering::Relaxed); let Some(f) = part.get(i) else { break }; *slots[i].lock().unwrap() = get(f); };
        thread::scope(|s| { for _ in 1..part.len().min(4) { s.spawn(work); } work(); });
        for (f, slot) in part.iter().zip(slots) { each(f, slot.into_inner().unwrap())?; }
        from = to;
    }
    Ok(())
}

/// A file from a zip. Fails when it is damaged, or longer than the zip says it is.
pub fn bytes<R: Read>(e: &mut ZipFile<R>) -> io::Result<Vec<u8>> {
    let size = e.size();
    let data = take(e.take(size + 1), size)?;
    if data.len() as u64 != size { return Err(io::ErrorKind::InvalidData.into()); }
    Ok(data)
}

/// How much a zip says it holds, unpacked: a small one can hold a huge project.
pub fn unpacked<R: Read + Seek>(zip: &mut ZipArchive<R>) -> io::Result<u64> {
    (0..zip.len()).try_fold(0u64, |sum, i| Ok(sum.saturating_add(zip.by_index_raw(i)?.size())))
}
