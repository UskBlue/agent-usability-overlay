//! Smaller save points. The newest one is a whole zip. An older one keeps only the files that are not the same in the next one,
//! in a ".changes" file with a list of the rest. So an older one leans on a newer one, never the other way around.
//! They find each other by an id in the zip's comment, so one that was given another name by hand is still found.
//! Whole zips without the mark are from before this, and are never changed.
use crate::paths::delete;
use serde_json::{json, Value};
use std::{collections::HashMap, fs::{self, File}, io::{self, BufReader, BufWriter, Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}, time::SystemTime};
use zip::{write::SimpleFileOptions, DateTime, ZipArchive, ZipWriter};

pub(crate) type Zip = ZipArchive<BufReader<File>>;
const MARK: &str = "Agent Usability Overlay save point ";
/// No file of a project can have this name: theirs never begin with "/".
const LIST: &str = "/same as in the next save point";

/// A file of a save point, as it is put back.
pub(crate) struct Kept { pub at: String, pub data: io::Result<Vec<u8>>, pub time: Option<DateTime>, pub mode: Option<u32> }

struct Same { size: u64, crc: u32, time: Option<DateTime>, mode: Option<u32> }
struct Part { zip: Zip, base: Option<PathBuf>, same: HashMap<String, Same> }

/// Where a save point really is: "x.zip" is its name also when only "x.changes" is there.
pub(crate) fn changes(file: &Path) -> PathBuf { file.with_extension("changes") }
pub(crate) fn real(file: &Path) -> PathBuf { let small = changes(file); if !file.exists() && small.exists() { small } else { file.into() } }

pub(crate) fn open(file: &Path) -> io::Result<Zip> { Ok(ZipArchive::new(BufReader::new(File::open(file)?))?) }
/// The zip of a whole save point that this version made.
pub(crate) fn whole(file: &Path) -> Option<Zip> { open(file).ok().filter(|z| id(z).is_some()) }

/// The comment of a new save point. The time in it is of the moment, so no two are the same.
pub(crate) fn new_mark() -> String {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{MARK}{now:x}-{:x}-{:x}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed))
}
static COUNT: AtomicU32 = AtomicU32::new(0);
fn id(zip: &Zip) -> Option<String> { std::str::from_utf8(zip.comment()).ok()?.strip_prefix(MARK).map(String::from) }

/// The save point with this id: mostly under the name it had, else any in the folder.
fn find(dir: &Path, name: &str, want: &str) -> Option<PathBuf> {
    let is = |f: &Path| open(&real(f)).ok().and_then(|z| id(&z)).is_some_and(|i| i == want);
    // Only a name: the next save point is in the same folder.
    if !name.contains(['/', '\\']) { let file = dir.join(name); if is(&file) { return Some(file); } }
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip") || x == "changes"))
        .map(|f| if f.extension().is_some_and(|x| x == "changes") { f.with_extension("zip") } else { f }).find(|f| is(f))
}

fn bad() -> io::Error { io::ErrorKind::InvalidData.into() }

fn part(file: &Path) -> io::Result<Part> {
    let file = real(file);
    let mut zip = open(&file)?;
    if file.extension().is_none_or(|x| x != "changes") { return Ok(Part { zip, base: None, same: HashMap::new() }); }
    let mut text = Vec::new();
    zip.by_name(LIST)?.read_to_end(&mut text)?;
    let list: Value = serde_json::from_slice(&text)?;
    let base = find(file.parent().ok_or_else(bad)?, list["next"].as_str().ok_or_else(bad)?, list["id"].as_str().ok_or_else(bad)?);
    let mut same = HashMap::new();
    for f in list["files"].as_array().ok_or_else(bad)? {
        let n = |i: usize| f[i].as_u64();
        let time = n(3).and_then(|t| DateTime::try_from_msdos((t >> 16) as u16, t as u16).ok());
        same.insert(f[0].as_str().ok_or_else(bad)?.to_string(), Same { size: n(1).ok_or_else(bad)?, crc: n(2).ok_or_else(bad)? as u32, time, mode: n(4).map(|m| m as u32) });
    }
    Ok(Part { zip, base, same })
}

/// The save point this one leans on.
pub(crate) fn base(file: &Path) -> io::Result<Option<PathBuf>> {
    if file.exists() { return Ok(None); }
    Ok(part(file)?.base)
}

/// A save point with those it leans on, all open, so that none can go away meanwhile.
pub(crate) struct Chain { parts: Vec<Part>, names: Vec<String> }
impl Chain {
    pub fn open(file: &Path) -> io::Result<Chain> {
        let mut parts = vec![part(file)?];
        let mut seen = vec![file.to_path_buf()];
        while let Some(next) = parts[parts.len() - 1].base.clone() {
            if seen.contains(&next) { break; }
            let Ok(p) = part(&next) else { break }; // Its files are counted as not put back. The others still are.
            parts.push(p);
            seen.push(next);
        }
        let first = &parts[0];
        let names = first.zip.file_names().filter(|n| *n != LIST).chain(first.same.keys().map(String::as_str)).map(String::from).collect();
        Ok(Chain { parts, names })
    }

    pub fn names(&self) -> &[String] { &self.names }

    pub fn get(&mut self, at: &str) -> Kept {
        let mut kept = Kept { at: at.into(), data: Err(io::ErrorKind::NotFound.into()), time: None, mode: None };
        let same = self.parts[0].same.get(at).map(|s| (s.size, s.crc));
        if let Some(s) = self.parts[0].same.get(at) { (kept.time, kept.mode) = (s.time, s.mode); }
        for p in &mut self.parts {
            if p.same.contains_key(at) { continue; }
            kept.data = p.zip.by_name(at).map_err(io::Error::from).and_then(|mut e| {
                match same { None => (kept.time, kept.mode) = (e.last_modified(), e.unix_mode()), Some(s) => if s != (e.size(), e.crc32()) { return Err(bad()); } }
                crate::savepoint::bytes(&mut e)
            });
            break;
        }
        kept
    }
}

/// Whether two files in zips are packed into the very same bytes. As unchanged files are copied over packed, they are.
fn is_same(a: &mut Zip, i: usize, b: &mut Zip, j: usize) -> io::Result<bool> {
    let (mut a, mut b) = (a.by_index_raw(i)?, b.by_index_raw(j)?);
    if (a.size(), a.crc32(), a.compressed_size(), a.compression()) != (b.size(), b.crc32(), b.compressed_size(), b.compression()) { return Ok(false); }
    let (mut left, mut x, mut y) = (a.compressed_size(), vec![0; 1 << 16], vec![0; 1 << 16]);
    while left > 0 {
        let n = left.min(1 << 16) as usize;
        a.read_exact(&mut x[..n])?;
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] { return Ok(false); }
        left -= n as u64;
    }
    Ok(true)
}

/// Takes the files out of a whole save point that are the same in a newer whole one, which must be safely on the disk.
/// When anything goes wrong it stays whole.
pub(crate) fn shrink(old: &Path, new: &Path) -> io::Result<()> {
    let (Some(mut a), Some(mut b)) = (whole(old), whole(new)) else { return Ok(()) };
    let next = id(&b).ok_or_else(bad)?;
    let (mut keep, mut files) = (Vec::new(), Vec::new());
    for i in 0..a.len() {
        let name = a.by_index_raw(i)?.name().to_string();
        let is = match b.index_for_name(&name) { Some(j) => is_same(&mut a, i, &mut b, j)?, None => false };
        if !is { keep.push(i); continue; }
        let e = a.by_index_raw(i)?;
        files.push(json!([name, e.size(), e.crc32(), e.last_modified().map(|t| (t.datepart() as u32) << 16 | t.timepart() as u32), e.unix_mode()]));
    }
    drop(b);
    if files.is_empty() { return Ok(()); }
    let (small, half) = (changes(old), old.with_extension("changes.tmp"));
    let done = (|| {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(&half)?));
        for i in &keep { zip.raw_copy_file(a.by_index_raw(*i)?)?; }
        zip.start_file(LIST, SimpleFileOptions::default().compression_level(Some(1)))?;
        zip.write_all(json!({ "next": new.file_name().and_then(|n| n.to_str()).ok_or_else(bad)?, "id": next, "files": files }).to_string().as_bytes())?;
        zip.set_raw_comment(a.comment().into())?;
        let f = zip.finish()?.into_inner().map_err(|e| e.into_error())?;
        f.set_modified(fs::metadata(old)?.modified()?)?; // The list goes by it.
        f.sync_all()?;
        drop(f);
        // Read again before the whole one goes.
        let mut made = open(&half)?;
        if made.len() != keep.len() + 1 { return Err(bad()); }
        for (j, i) in keep.iter().enumerate() { if !is_same(&mut a, *i, &mut made, j)? { return Err(bad()); } }
        drop(made);
        fs::rename(&half, &small)
    })();
    drop(a);
    if done.is_err() { let _ = delete(&half); return done; }
    // While both are there, the whole one counts.
    delete(old).inspect_err(|_| { let _ = delete(&small); })
}
