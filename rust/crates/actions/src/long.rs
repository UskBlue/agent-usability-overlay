//! A prompt that is too long for the usage mod goes as a text file in the project's folder, and one line has Claude read it.
//! Shorter ones go as they are: reading a file is one more step for Claude, so it would only make them slower.
use crate::{courier::MOST_PROMPT, paths::{self, is_link}, sha1, Paths};
use std::{fs, path::{Path, PathBuf}, time::{Duration, SystemTime}};

/// In the project's folder, as Claude asks before it reads anything outside of it.
pub const PROMPTS: &str = "overlay-prompts";
/// In the person's own folder, for prompts to a project's main chat, which has no folder.
pub const ON_PC: &str = "Overlay prompts";
/// A chat can take a prompt long after it was sent, when it is busy. Past this it surely has.
const KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 3600);

/// What to send in place of `text`: the text itself when it is short enough. None when it is too long and there is no file for it.
pub fn fit(paths: &Paths, folder: Option<&str>, text: &str) -> Option<String> {
    if text.encode_utf16().count() <= MOST_PROMPT { return Some(text.into()); }
    let file = put(&paths.check(folder?).ok()?.join(PROMPTS), text)?;
    Some(format!("My prompt was too long to send, so it is in this file: \"{}\". Read all of it, and do what it says as if I had typed it here.", file.display()))
}

/// For a project's main chat, when it did not take the file itself. It can't read this PC, but it can start a thread that does. Always the same
/// folder, so the person allows it only once for each project. `pc` is this PC's name.
pub fn for_a_thread(paths: &Paths, pc: &str, text: &str) -> Option<String> {
    let file = put(&paths.home.join(ON_PC), text)?;
    let pc = if pc.is_empty() { String::new() } else { format!(" \"{pc}\"") };
    Some(format!("My prompt was too long to send, so it is in a file on my PC{pc}: \"{}\". Start a thread that reads all of it there and does what it says, as if I had typed it here. If that folder isn't allowed yet, ask me for access to it.", file.display()))
}

/// Writes it in this folder of the overlay's own.
fn put(dir: &Path, text: &str) -> Option<PathBuf> {
    if is_link(dir) { return None; }
    fs::create_dir_all(dir).ok()?;
    tidy(dir);
    // Keeps the prompts out of git, and so out of Sync.
    let ignore = dir.join(".gitignore");
    if !ignore.exists() { paths::write(&ignore, b"*\n").ok()?; }
    // The same prompt has the same name, so another one never takes the place of one that still waits.
    let name: String = sha1::sum(text.as_bytes())[..6].iter().map(|b| format!("{b:02x}")).collect();
    let file = dir.join(format!("{name}.md"));
    if is_link(&file) { return None; }
    paths::write(&file, text.as_bytes()).ok()?;
    Some(file)
}

/// Takes away the overlay's own old files, and no others.
fn tidy(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let is_ours = name.strip_suffix(".md").is_some_and(|n| n.len() == 12 && n.bytes().all(|b| b.is_ascii_hexdigit()));
        let is_old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d > KEPT_FOR));
        if is_ours && is_old { let _ = paths::delete(&e.path()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    #[test]
    fn only_long_ones_become_a_file() {
        let d = test_dir("long");
        let (paths, shop) = (Paths::below(&d), d.join("Shop å"));
        fs::create_dir(&shop).unwrap();
        let (folder, dir) = (shop.to_str(), shop.join(PROMPTS));
        let short = "å".repeat(MOST_PROMPT);
        assert_eq!(fit(&paths, folder, &short), Some(short.clone()));
        assert_eq!(fit(&paths, None, &short), Some(short), "needs no folder");
        assert!(!dir.exists());

        let long = format!("{}\nlast \"line\"", "å 😀".repeat(3000));
        let line = fit(&paths, folder, &long).unwrap();
        let file = Path::new(line.split('"').nth(1).unwrap()).to_path_buf();
        assert!(file.starts_with(&dir) && line.encode_utf16().count() < MOST_PROMPT && !line.contains('\n'), "{line}");
        assert_eq!((fs::read_to_string(&file).unwrap(), fs::read_to_string(dir.join(".gitignore")).unwrap()), (long.clone(), "*\n".into()));
        assert_eq!(fit(&paths, folder, &long), Some(line.clone()), "the same one again makes no second file");
        assert_ne!(fit(&paths, folder, &format!("{long}!")).unwrap(), line);
        assert_eq!(fs::read_to_string(&file).unwrap(), long, "the first may still be waiting");

        // Old ones go, the person's own files stay.
        fs::write(dir.join("notes.md"), "mine").unwrap();
        for f in [&file, &dir.join("notes.md")] { fs::File::options().write(true).open(f).unwrap().set_modified(SystemTime::now() - 2 * KEPT_FOR).unwrap(); }
        fit(&paths, folder, &format!("{long}?")).unwrap();
        assert!(!file.exists() && dir.join("notes.md").exists());
    }

    #[test]
    fn a_thread_reads_it_on_the_pc() {
        let paths = Paths::below(&test_dir("long-thread"));
        let line = for_a_thread(&paths, "MY-PC", "one\ntwo").unwrap();
        let said: Vec<&str> = line.split('"').collect();
        assert!(said[1] == "MY-PC" && Path::new(said[3]).starts_with(paths.home.join(ON_PC)) && !line.contains('\n'), "{line}");
        assert_eq!(fs::read_to_string(said[3]).unwrap(), "one\ntwo");
    }

    #[test]
    fn without_a_place_for_it() {
        let paths = Paths::below(&test_dir("long-nowhere"));
        fs::create_dir_all(&paths.home).unwrap();
        let long = "x".repeat(MOST_PROMPT + 1);
        for folder in [None, Some(""), Some("ssh://pc/shop"), paths.home.to_str()] { assert_eq!(fit(&paths, folder, &long), None, "{folder:?}"); }
        assert!(!paths.home.join(PROMPTS).exists());
    }
}
