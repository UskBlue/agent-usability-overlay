//! The checks of tests/GuardTest.cs and ExtraTests.cs that are about save points. All in a folder of their own.
use overlay_actions::{paths::{self, *}, Paths, SavePoint};
use std::{collections::{BTreeMap, HashSet}, fs::{self, File}, io::{Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}, thread, time::{Duration, Instant, SystemTime}};

struct Shop { paths: Paths, dir: PathBuf, root: PathBuf }
impl Shop {
    fn new(name: &str) -> Shop {
        let dir = std::env::temp_dir().join("overlay-actions-tests").join(format!("{}-sp-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); // This test's own folder.
        let root = dir.join("Shop");
        fs::create_dir_all(&root).unwrap();
        Shop { paths: Paths::below(&dir), root: full(root.to_str().unwrap()).unwrap(), dir }
    }
    fn folder(&self) -> &str { self.root.to_str().unwrap() }
    fn w(&self, at: &str, s: &str) { let p = self.root.join(at); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); }
    fn r(&self, at: &str) -> Option<String> { fs::read_to_string(self.root.join(at)).ok() }
    fn rm(&self, at: &str) { fs::remove_file(self.root.join(at)).unwrap(); }
    fn save(&self) -> SavePoint { SavePoint::save(&self.paths, self.folder(), "", None).unwrap() }
    fn restore(&self, file: &Path) -> usize { SavePoint::restore(&self.paths, self.folder(), file).unwrap() }
    fn list(&self) -> Vec<SavePoint> { SavePoint::list(&self.paths, self.folder()) }
    /// The text of a file in the newest save point.
    fn saved(&self, at: &str) -> Option<String> {
        let mut zip = zip::ZipArchive::new(File::open(&self.list()[0].file).unwrap()).unwrap();
        let mut e = zip.by_name(at).ok()?;
        let mut s = String::new(); e.read_to_string(&mut s).unwrap(); Some(s)
    }
    fn big(&self, at: &str, size: u64, first: u8) { let mut f = File::create(self.root.join(at)).unwrap(); f.write_all(&[first]).unwrap(); f.set_len(size).unwrap(); }
    fn first(&self, at: &str) -> u8 { let mut b = [0]; File::open(self.root.join(at)).unwrap().read_exact(&mut b).unwrap(); b[0] }
    fn beside(&self, name: &str) -> PathBuf { let p = self.dir.join(name); fs::create_dir_all(&p).unwrap(); p }
    fn lock_attr(&self, at: &str) { let p = self.root.join(at); let mut m = fs::metadata(&p).unwrap().permissions(); m.set_readonly(true); fs::set_permissions(p, m).unwrap(); }
}
impl Drop for Shop { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }

/// An older save point is a smaller ".changes" file, under the same name.
fn on_disk(file: &Path) -> PathBuf { if file.exists() { file.into() } else { file.with_extension("changes") } }
fn size(p: &SavePoint) -> u64 { fs::metadata(on_disk(&p.file)).unwrap().len() }
/// Bytes that can't be packed.
fn noise(size: usize, mut n: u64) -> Vec<u8> { (0..size / 8).flat_map(|_| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; n.to_le_bytes() }).collect() }

#[cfg(windows)]
fn link(at: &Path, to: &Path) { assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success()); }
#[cfg(unix)]
fn link(at: &Path, to: &Path) { std::os::unix::fs::symlink(to, at).unwrap(); }
#[cfg(windows)]
fn hold(at: &Path, share: u32) -> File { use std::os::windows::fs::OpenOptionsExt; let mut o = File::options(); o.read(true).share_mode(share); if share == 0 { o.write(true); } o.open(at).unwrap() }

#[test]
fn changed_deleted_and_new_files() {
    let s = Shop::new("back");
    s.w("a.txt", "one"); s.w("css/å ö.css", "blue"); s.w("node_modules/x.js", "big");
    let first = s.save();
    s.w("a.txt", "two"); s.w("new.txt", "made later"); s.rm("css/å ö.css"); s.w("node_modules/x.js", "bigger");
    assert_eq!(s.restore(&first.file), 0);
    assert!(s.r("a.txt").unwrap() == "one" && s.r("css/å ö.css").unwrap() == "blue" && s.r("new.txt").is_none() && s.r("node_modules/x.js").unwrap() == "bigger");
    let list = s.list();
    assert!(list.len() == 2 && list[0].label == "before going back" && list[1].file == first.file && list[1].label.is_empty() && list[1].when().starts_with("Today "), "how it was is saved first");
    assert_eq!(s.restore(&list[0].file), 0);
    assert!(s.r("a.txt").unwrap() == "two" && s.r("new.txt").unwrap() == "made later" && s.r("css/å ö.css").is_none(), "and going back can be undone");
    for _ in 0..9 { s.save(); }
    assert_eq!(s.list().len(), 8, "keeps the last 8");
    let oldest = s.list().pop().unwrap().file;
    assert!(s.restore(&oldest) == 0 && s.list().iter().any(|p| p.file == oldest), "the oldest can be put back without being cleaned away");
}

/// As the C# version names it: the sum of the whole path in small letters.
#[cfg(windows)]
#[test]
fn the_old_ones_are_found() {
    let paths = Paths::below(Path::new("C:\\x"));
    assert_eq!(SavePoint::place(&paths, "c:/Claude/sub/../Å Shop/").unwrap(), Path::new("C:\\x\\saves\\Å Shop 0de0dff1"));
}

#[test]
fn quick_saves_get_their_own_names() { let s = Shop::new("quick"); s.w("a", "1"); assert_eq!((0..8).map(|_| s.save().file).collect::<HashSet<_>>().len(), 8); }

#[test]
fn times_are_put_back() {
    let s = Shop::new("times"); s.w("a", "1");
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000);
    File::options().write(true).open(s.root.join("a")).unwrap().set_modified(at).unwrap();
    let p = s.save(); s.w("a", "2"); s.restore(&p.file);
    assert_eq!(fs::metadata(s.root.join("a")).unwrap().modified().unwrap(), at);
}

#[test]
fn read_only_files() {
    let s = Shop::new("attr"); s.w("r", "1"); s.w("h", "1");
    let p = s.save(); s.w("r", "2"); s.w("h", "2"); s.w("n", "new"); s.lock_attr("r"); s.lock_attr("n");
    #[cfg(windows)]
    assert!(std::process::Command::new("attrib").arg("+h").arg(s.root.join("h")).status().unwrap().success());
    assert_eq!(s.restore(&p.file), 0);
    assert!(s.r("r").unwrap() == "1" && s.r("h").unwrap() == "1" && s.r("n").is_none() && fs::metadata(s.root.join("r")).unwrap().permissions().readonly());
    paths::unlock(&s.root.join("r")).unwrap();
}

#[test]
fn a_file_too_big_to_save_is_not_written_over() { let s = Shop::new("grown"); s.big("b.bin", 1000, 1); let p = s.save(); s.big("b.bin", 101 << 20, 2); assert_eq!((s.restore(&p.file), s.first("b.bin")), (1, 2)); }

#[test]
fn over_1_gb_is_refused() {
    let s = Shop::new("huge"); for i in 0..11 { s.big(&i.to_string(), 99 << 20, 1); }
    assert!(SavePoint::save(&s.paths, s.folder(), "", None).unwrap_err().0.contains("over 1 GB") && s.list().is_empty());
}

#[test]
fn links_are_never_followed() {
    let s = Shop::new("links"); s.w("lib/x", "old"); s.w("lib/y", "old");
    let p = s.save();
    fs::remove_dir_all(s.root.join("lib")).unwrap();
    let o = s.beside("Shared"); fs::write(o.join("x"), "precious").unwrap();
    link(&s.root.join("lib"), &o); s.w("a", "n"); link(&s.root.join("self"), &s.root);
    assert_eq!(s.restore(&p.file), 2);
    assert!(fs::read_to_string(o.join("x")).unwrap() == "precious" && !o.join("y").exists() && s.r("a").is_none());
    s.w("a", "1"); s.save();
    assert!(s.saved("a").is_some() && s.saved("lib/x").is_none() && s.saved("self/a").is_none());
    link(&s.dir.join("to-home"), &{ fs::create_dir_all(&s.paths.home).unwrap(); s.paths.home.clone() });
    assert!(s.paths.check(s.dir.join("to-home").to_str().unwrap()).is_err(), "a link to the whole home is no project");
}

#[test]
fn the_clock_went_back() {
    let s = Shop::new("clock"); s.w("a", "1"); for _ in 0..8 { s.save(); }
    for p in s.list() { let file = on_disk(&p.file); let name = file.file_name().unwrap().to_str().unwrap(); let y: i32 = name[..4].parse().unwrap(); fs::rename(&file, file.with_file_name(format!("{}{}", y + 1, &name[4..]))).unwrap(); }
    s.w("a", "2"); let n = s.save(); s.w("a", "3"); let m = s.save();
    assert!(n.file.exists() && m.file.exists() && s.list()[0].file == m.file && s.list().len() == 8);
    s.w("a", "work");
    assert_eq!(s.restore(&s.list()[3].file), 0);
    assert_eq!((s.r("a").unwrap().as_str(), s.saved("a").unwrap().as_str()), ("1", "work"));
}

#[cfg(windows)]
#[test]
fn files_in_use() {
    let s = Shop::new("use"); s.w("a", "1"); s.w("b", "1");
    let p = s.save(); s.w("a", "2"); s.w("b", "2");
    let f = { let _held = hold(&s.root.join("a"), 1); s.restore(&p.file) };
    assert!(f == 1 && s.r("a").unwrap() == "2" && s.r("b").unwrap() == "1", "the rest is put back");
    let p = { let _held = hold(&s.root.join("a"), 0); s.save() };
    assert_eq!((p.left.as_slice(), fs::read_to_string(p.file.with_extension("left-out.txt")).unwrap().as_str()), (&["a".to_string()][..], "a\r\n"));
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str()), (0, "2"), "not deleted when that one is put back");
    s.w("a", "3"); File::options().write(true).open(s.root.join("a")).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str()), (1, "3"), "counted when it was changed since");
    while s.list().len() < 8 { s.save(); }
    let _held = hold(&on_disk(&s.list()[7].file), 1); s.save();
    assert_eq!(s.list().len(), 9, "an old save point that is open elsewhere does not stop saving");
}

#[test]
fn half_made_ones_are_cleared() {
    let s = Shop::new("half"); s.w("a", "1"); s.save();
    let place = SavePoint::place(&s.paths, s.folder()).unwrap();
    fs::write(place.join("2026-01-01 10.00.00.000.tmp"), "junk").unwrap(); s.save();
    assert!(!fs::read_dir(place).unwrap().flatten().any(|e| e.path().extension().unwrap() == "tmp"));
}

#[test]
fn damaged_save_points() {
    let s = Shop::new("broken"); s.w("a", "1"); let p = s.save(); s.w("a", "2"); fs::write(&p.file, "not a zip").unwrap();
    assert!(SavePoint::restore(&s.paths, s.folder(), &p.file).is_err() && s.r("a").unwrap() == "2");
    s.w("a", "qqqqq 0f8fad5b-d9cb-469f-a165-70867728950e"); let p = s.save();
    let mut z = fs::read(&p.file).unwrap(); z[30 + 1 + 20] ^= 4; fs::write(&p.file, z).unwrap(); s.w("a", "now");
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str()), (1, "now"), "one damaged byte: left as it is, and counted");
}

#[test]
fn a_zip_that_lies_about_its_size() {
    let s = Shop::new("lies"); s.w("a", &"x".repeat(5000)); let p = s.save();
    let mut z = fs::read(&p.file).unwrap();
    let at = z.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap(); z[at + 24..at + 28].copy_from_slice(&10u32.to_le_bytes()); fs::write(&p.file, z).unwrap();
    s.w("a", "now"); assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str()), (1, "now"));
}

#[test]
fn names_of_all_kinds() {
    let s = Shop::new("names 日本");
    let names = ["日本語.txt", "العز.txt", "\u{1F600} x.txt", "e\u{301}.txt", "\u{e9}.txt", "a b/c d.txt"];
    for n in names { s.w(n, n); } s.w("empty", "");
    let p = s.save(); for n in names { s.rm(n); } s.rm("empty");
    assert_eq!(s.restore(&p.file), 0);
    assert!(names.iter().all(|n| s.r(n).as_deref() == Some(n)) && s.r("empty").unwrap().is_empty());
    let deep = (0..5).fold(String::new(), |d, _| d + &"d".repeat(60) + "/") + "f.txt";
    s.w(&deep, "1"); let p = s.save(); s.rm(&deep);
    assert!(s.restore(&p.file) == 0 && s.r(&deep).unwrap() == "1", "a path over 260 letters");
}

#[cfg(windows)]
#[test]
fn odd_names_stop_nothing_and_are_told() {
    let s = Shop::new("odd"); s.w("a", "123456");
    let raw = PathBuf::from(format!("\\\\?\\{}", s.folder()));
    for n in ["nul", "a."] { fs::write(raw.join(n), "x").unwrap(); } fs::create_dir(raw.join("...")).unwrap();
    let p = s.save();
    assert_eq!((p.left.len(), s.saved("a").unwrap().as_str(), s.saved("a.")), (3, "123456", None));
    assert_eq!(s.restore(&p.file), 0);
    for n in ["nul", "a."] { assert!(raw.join(n).exists()); fs::remove_file(raw.join(n)).unwrap(); } fs::remove_dir(raw.join("...")).unwrap();
}

#[test]
fn folders_and_files_that_swapped() {
    let s = Shop::new("swap"); s.w("util", "1"); s.w("lib/one", "1"); let p = s.save();
    s.rm("util"); s.w("util/in/x", "2"); fs::remove_dir_all(s.root.join("lib")).unwrap(); s.w("lib", "2");
    assert_eq!(s.restore(&p.file), 0);
    assert!(s.r("util").unwrap() == "1" && s.r("lib/one").unwrap() == "1");
}

#[test]
fn folders_that_come_and_go() {
    let s = Shop::new("churn"); s.w("a", "1"); for i in 0..40 { fs::create_dir(s.root.join(format!("k{i}"))).unwrap(); }
    let stop = AtomicBool::new(false); let tmp = s.root.join("tmp");
    thread::scope(|t| {
        t.spawn(|| while !stop.load(Ordering::Relaxed) { let _ = fs::create_dir(&tmp); let _ = fs::remove_dir(&tmp); });
        let all: Vec<_> = (0..25).map(|_| SavePoint::save(&s.paths, s.folder(), "", None)).collect();
        stop.store(true, Ordering::Relaxed);
        for one in all { one.unwrap(); }
    });
}

#[test]
fn folders_that_are_no_project() {
    let mut s = Shop::new("check"); s.w("a", "1");
    let sys = s.beside("sys"); s.paths.system.push(sys.join("Windows")); fs::create_dir_all(s.paths.saves.join("x")).unwrap(); fs::create_dir_all(&s.paths.home).unwrap();
    let drive = if cfg!(windows) { "C:\\" } else { "/" };
    for f in [PathBuf::from(drive), s.dir.clone(), s.paths.home.clone(), sys, s.paths.saves.clone(), s.paths.saves.join("x")] { assert!(s.paths.check(f.to_str().unwrap()).unwrap_err().0.contains("not a project"), "{f:?}"); }
    if cfg!(windows) { assert!(s.paths.check("\\\\localhost\\C$\\").is_err()); assert!(s.paths.check(&s.folder().to_uppercase()).is_ok()); }
    assert!(s.paths.check("").is_err() && s.paths.check(s.dir.join("gone").to_str().unwrap()).unwrap_err().0.contains("gone"));
    let real = Paths::real();
    for f in [real.home.clone(), real.home.parent().unwrap().into(), real.system[0].clone()] { assert!(real.check(f.to_str().unwrap()).is_err(), "{f:?}"); }
    for f in ["/home/me/shop-that-is-not", "ssh://pc/shop", "C:\\a|b", &format!("C:\\{}", "x".repeat(300)), ""] { assert!(SavePoint::list(&s.paths, f).is_empty()); }
    let (a, b) = (s.beside("A/Shop"), s.beside("B/Shop")); fs::write(a.join("a"), "1").unwrap();
    SavePoint::save(&s.paths, a.to_str().unwrap(), "", None).unwrap();
    assert_eq!((SavePoint::list(&s.paths, a.to_str().unwrap()).len(), SavePoint::list(&s.paths, b.to_str().unwrap()).len()), (1, 0), "one name in two places");
}

#[test]
fn nothing_lands_outside() {
    let s = Shop::new("inside"); s.w("Program Files Long/x", "1");
    for bad in ["../x", "/x", "a/../../Shopping/x", "", "a//b", "a/", "./a", "a/..", "a\0b"] { assert_eq!(inside(&s.root, bad), None, "{bad:?}"); }
    assert_eq!(inside(&s.root, "a/b"), Some(s.root.join("a").join("b")));
    if cfg!(windows) {
        for bad in ["C:/x", "a:b", ".claude./settings.json", ".claude /settings.json", ".claude\\x", "a.", "..\\..\\x", "nul", "a/NUL", "b\"c", "a*", "a?", "a|b", "a\nb", "PROGRA~1/x"] { if bad.contains('~') && !s.root.join("PROGRA~1").exists() { continue; } assert_eq!(inside(&s.root, bad), None, "{bad:?}"); }
        assert!(inside(&s.root, "a~1/x").is_some() && inside(&s.root, "null.txt").is_some());
    }
}

#[test]
fn many_files_and_a_big_one() {
    let s = Shop::new("many"); for i in 0..3000 { s.w(&format!("{}/{i}", i / 100), &i.to_string()); }
    let mut n = 88172645463325252u64;
    let noise: Vec<u8> = (0..(90 << 20) / 8).flat_map(|_| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; n.to_le_bytes() }).collect();
    fs::write(s.root.join("b"), &noise).unwrap();
    let t = Instant::now(); let p = s.save(); println!("save {:?}", t.elapsed());
    s.w("b", "less"); s.w("3/305", "x");
    let t = Instant::now(); assert_eq!(s.restore(&p.file), 0); println!("put back {:?}", t.elapsed());
    assert!(fs::read(s.root.join("b")).unwrap() == noise && s.r("3/305").unwrap() == "305");
}

#[test]
fn changed_after_saving_does_not_count_as_held() {
    let s = Shop::new("holds"); s.w("A.txt", "1"); let p = s.save(); let f = s.root.join("A.txt");
    assert!(p.holds("A.txt", &f) && p.holds("a.TXT", &f) == cfg!(windows));
    s.w("A.txt", "typed just now"); assert!(!p.holds("A.txt", &f));
}

/// A file marked the way cloud drives mark theirs: a reparse point that is not a link.
#[cfg(windows)]
#[test]
fn cloud_files_are_not_silently_skipped() {
    use std::{ffi::c_void, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, ptr::null_mut};
    #[link(name = "kernel32")]
    extern "system" { fn DeviceIoControl(h: *mut c_void, code: u32, data: *const u8, size: u32, out: *mut u8, most: u32, got: *mut u32, x: *mut c_void) -> i32; }
    let s = Shop::new("cloud"); s.w("c.txt", "1");
    let f = File::options().write(true).custom_flags(0x0220_0000).open(s.root.join("c.txt")).unwrap();
    let mut b = [7u8; 28]; b[..8].copy_from_slice(&[0x23, 1, 0, 0, 4, 0, 0, 0]);
    let mut got = 0;
    // SAFETY: the buffer and its size belong together, and the handle is open.
    assert!(unsafe { DeviceIoControl(f.as_raw_handle(), 0x900A4, b.as_ptr(), 28, null_mut(), 0, &mut got, null_mut()) } != 0);
    drop(f);
    assert_eq!(s.save().left, ["c.txt"]);
}

// ---- Smaller save points ----

/// Every file of the project, to compare the whole of it.
fn all_of(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut all = BTreeMap::new();
    for e in fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() { all.extend(all_of(&e.path())); } else {
            // A zip keeps every second second.
            let secs = e.metadata().unwrap().modified().unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() / 2 * 2;
            all.insert(e.path(), (fs::read(e.path()).unwrap(), SystemTime::UNIX_EPOCH + Duration::from_secs(secs)));
        }
    }
    all
}

#[test]
fn eight_take_little_more_room_than_one() {
    let s = Shop::new("small"); fs::write(s.root.join("photo.jpg"), noise(1 << 20, 7)).unwrap();
    for i in 0..10 { s.w("a.txt", &format!("version {i}")); s.save(); }
    let list = s.list();
    assert_eq!(list.len(), 8);
    assert!(list[0].file.exists() && list[1..].iter().all(|p| !p.file.exists() && size(p) < 5000), "only the newest is whole");
    assert!(size(&list[0]) > 1 << 20 && list[1..].iter().map(size).sum::<u64>() < 20_000);
    assert!(s.saved("photo.jpg.txt").is_none() && zip::ZipArchive::new(File::open(&list[0].file).unwrap()).unwrap().file_names().count() == 2, "the newest is a plain zip of the project");
}

/// Many random changes; then every save point must give exactly what was there, whatever was cleaned away.
#[test]
fn each_gives_back_all_of_the_project() {
    for seed in 1..=6u64 {
        let s = Shop::new(&format!("all{seed}"));
        let mut n = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = |most: u64| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; n % most };
        let mut then = Vec::new();
        s.w("always", "here");
        for step in 0..14 {
            for _ in 0..roll(6) {
                let at = format!("d{}/f{}", roll(3), roll(5));
                match roll(4) { 0 => { let _ = fs::remove_file(s.root.join(&at)); } 1 => s.w(&at, "one of a few"), _ => s.w(&at, &format!("{step} {}", roll(1000)).repeat(1 + roll(200) as usize)) }
                // The time goes with the words: a file that is the same already is left alone, also when only its time is another.
                if let Ok(f) = File::options().write(true).open(s.root.join(&at)) { f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + 2 * fs::read(s.root.join(&at)).unwrap().iter().fold(7, |a, b| (a * 31 + *b as u64) % 9_000_000))).unwrap(); }
            }
            then.push((s.save().file, all_of(&s.root)));
            // Now and then one is put back, which makes a save point too and must not harm the others.
            if roll(4) == 0 {
                let (file, was) = &then[then.len() - 1 - roll(4.min(then.len() as u64)) as usize];
                if s.list().iter().any(|p| p.file == *file) { assert_eq!(s.restore(file), 0); assert!(all_of(&s.root) == *was, "seed {seed}, step {step}"); }
            }
        }
        let mut n = 0;
        for (file, was) in &then {
            if !s.list().iter().any(|p| p.file == *file) { continue; }
            assert_eq!(s.restore(file), 0, "seed {seed}"); assert!(all_of(&s.root) == *was, "seed {seed}, {file:?}"); n += 1;
        }
        assert!(n >= 3, "seed {seed}: {n}");
    }
}

/// Those of the versions before: whole zips without a mark. They are never changed, and count among the 8.
#[test]
fn the_ones_from_before_stay_as_they_are() {
    let s = Shop::new("before"); s.w("a", "now"); s.w("same", "same");
    let place = SavePoint::place(&s.paths, s.folder()).unwrap(); fs::create_dir_all(&place).unwrap();
    let mut old = Vec::new();
    for i in 0..5 {
        let file = place.join(format!("2026-01-0{} 10.00.00.000{}.zip", i + 1, if i == 2 { " before sync" } else { "" }));
        let mut z = zip::ZipWriter::new(File::create(&file).unwrap());
        for (at, text) in [("a", format!("old {i}")), ("same", "same".into())] { z.start_file(at, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(text.as_bytes()).unwrap(); }
        z.finish().unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_760_000_000 + i)).unwrap();
        old.push((fs::read(&file).unwrap(), file));
    }
    s.save(); s.save();
    assert_eq!(s.list().len(), 7);
    for (bytes, file) in &old { assert!(fs::read(file).unwrap() == *bytes); }
    assert_eq!((s.restore(&old[2].1), s.r("a").unwrap().as_str(), s.r("same").unwrap().as_str()), (0, "old 2", "same"));
    for (bytes, file) in &old { assert!(fs::read(file).unwrap() == *bytes); }
    s.save();
    assert!(s.list().len() == 8 && !old[0].1.exists() && old[1].1.exists(), "the oldest goes first");
}

#[test]
fn cut_off_while_getting_smaller() {
    let s = Shop::new("cut"); s.w("a", "1"); s.w("b", "1"); let p = s.save();
    let whole = fs::read(&p.file).unwrap();
    s.w("a", "2"); s.save();
    assert!(!p.file.exists());
    fs::write(&p.file, whole).unwrap(); // As if the overlay was closed right before it took the whole one away.
    assert_eq!(s.list().len(), 2, "listed once");
    s.w("a", "3"); s.save();
    assert!(s.list().len() == 3 && !p.file.exists(), "and done again the next time");
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str(), s.r("b").unwrap().as_str()), (0, "1", "1"));
}

#[test]
fn a_newer_one_that_is_gone_or_has_another_name() {
    let s = Shop::new("gone"); s.w("a", "1"); s.w("b", "1"); let p = s.save(); s.w("a", "2"); let q = s.save();
    let named = q.file.with_file_name(format!("{} my good one.zip", q.file.file_stem().unwrap().to_str().unwrap()));
    fs::rename(&q.file, &named).unwrap();
    s.w("b", "2");
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str(), s.r("b").unwrap().as_str()), (0, "1", "1"), "found under its new name");
    for p in s.list().iter().filter(|o| o.file != p.file) { fs::remove_file(on_disk(&p.file)).unwrap(); }
    s.w("a", "3"); s.w("b", "3");
    let lost = s.restore(&p.file);
    assert_eq!((lost, s.r("a").unwrap().as_str(), s.r("b").unwrap().as_str()), (1, "1", "3"), "what is not there is counted, and the file stays as it is");
}

/// The clock of the PC went back, so a new one that others lean on looks like the oldest.
#[test]
fn one_that_is_needed_is_not_cleaned_away() {
    let s = Shop::new("needed"); s.w("a", "1"); s.w("b", "1"); let p = s.save(); s.w("a", "2"); let q = s.save();
    File::options().write(true).open(&q.file).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
    for i in 0..7 { s.w("a", &format!("n{i}")); s.w("b", &format!("n{i}")); s.save(); }
    assert!(s.list().iter().any(|o| o.file == q.file) && s.list().len() == 9);
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str(), s.r("b").unwrap().as_str()), (0, "1", "1"));
}

#[test]
fn one_that_can_not_be_replaced_stays_whole() {
    let s = Shop::new("stays"); s.w("a", "1"); s.w("b", "1"); let p = s.save();
    let was = fs::metadata(&p.file).unwrap().permissions(); let mut no = was.clone(); no.set_readonly(true); fs::set_permissions(&p.file, no).unwrap();
    s.w("a", "2"); s.save();
    assert!(p.file.exists() && !p.file.with_extension("changes").exists() && s.list().len() == 2);
    fs::set_permissions(&p.file, was).unwrap(); s.w("a", "3"); s.save();
    assert!(!p.file.exists(), "it is done later");
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str(), s.r("b").unwrap().as_str()), (0, "1", "1"));
}

#[cfg(windows)]
#[test]
fn one_that_is_open_elsewhere_stays_whole() {
    let s = Shop::new("open"); s.w("a", "1"); s.w("b", "1"); let p = s.save(); s.w("a", "2");
    { let _held = hold(&p.file, 1); s.save(); }
    assert!(p.file.exists() && !p.file.with_extension("changes").exists() && s.list().len() == 2);
    assert_eq!((s.restore(&p.file), s.r("a").unwrap().as_str()), (0, "1"));
}

#[test]
fn a_damaged_file_is_not_copied_on() {
    let s = Shop::new("rot"); s.w("a", "qqqqq 0f8fad5b-d9cb-469f-a165-70867728950e"); let p = s.save();
    let mut z = fs::read(&p.file).unwrap(); z[30 + 1 + 20] ^= 4; fs::write(&p.file, z).unwrap();
    let q = s.save(); s.w("a", "now");
    assert_eq!((s.restore(&q.file), s.r("a").unwrap().as_str()), (0, "qqqqq 0f8fad5b-d9cb-469f-a165-70867728950e"));
}

/// How long it takes and how much room, in a middling project.
#[test]
fn room_and_time() {
    let s = Shop::new("room"); for i in 0..1500 { s.w(&format!("{}/{i}.txt", i / 100), &format!("line {i} of a text\n").repeat(200)); }
    fs::write(s.root.join("big"), noise(20 << 20, 3)).unwrap();
    for i in 0..4 { s.w("0/1.txt", &format!("{i}")); let t = Instant::now(); let p = s.save(); println!("save {i} {:?}, {} bytes", t.elapsed(), size(&p)); }
    println!("older: {:?}", s.list()[1..].iter().map(size).collect::<Vec<_>>());
    let last = s.list().pop().unwrap(); let t = Instant::now(); assert_eq!(s.restore(&last.file), 0); println!("put back {:?}", t.elapsed());
    assert_eq!(s.r("0/1.txt").unwrap(), "0");
}
