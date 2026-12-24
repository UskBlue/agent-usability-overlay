//! The file with the links. The same as the C# version writes, so links carry over.
use crate::names::Names;
use serde_json::{Map, Value};
use std::{fs, io::ErrorKind, path::{Path, PathBuf}, thread::sleep, time::Duration};

#[derive(Clone)]
pub struct Link {
    /// Another one for each project, so a sync that ends late does not write in the record of the next link.
    pub id: u64,
    pub url: String,
    /// What was taken from GitHub, and its sum then.
    pub files: Names<String>,
    /// What the person chose to take or leave out; None when they were not asked yet.
    pub parts: Option<Names<bool>>,
}
impl Link { pub fn new(id: u64, url: &str) -> Link { Link { id, url: url.into(), files: Names::of_files(), parts: None } } }

fn beside(file: &Path, end: &str) -> PathBuf { let mut p = file.as_os_str().to_owned(); p.push(end); p.into() }

/// The file as last written, or else the version before it.
fn read_map(file: &Path) -> Option<Map<String, Value>> {
    for (each, turns) in [(file.to_path_buf(), 30), (beside(file, ".old"), 5)] { // Waits rather long for the first: the one before it would lose what was changed last.
        for _ in 0..turns {
            match fs::read(&each) {
                Ok(text) => match serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text)) { Ok(Value::Object(map)) => return Some(map), _ => break }, // Not whole.
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::PermissionDenied | ErrorKind::InvalidInput) => break,
                Err(_) => sleep(Duration::from_millis(100)), // In use for a moment, as by a virus scanner.
            }
        }
    }
    None
}

pub fn read(file: &Path) -> Names<Link> {
    let mut links = Names::of_files();
    if file.as_os_str().is_empty() { return links; }
    for (n, (folder, v)) in read_map(file).unwrap_or_default().iter().enumerate() {
        let mut link = Link::new(n as u64, overlay_model::json::str(v, "url"));
        for (at, sum) in v.get("files").and_then(Value::as_object).into_iter().flatten() { link.files.set(at, sum.as_str().unwrap_or("").to_string()); }
        if let Some(all) = v.get("parts").and_then(Value::as_object) {
            let mut parts = Names::of_parts();
            for (key, is_taken) in all { if let Some(is_taken) = is_taken.as_bool() { parts.set(key, is_taken); } }
            link.parts = Some(parts);
        }
        links.set(folder, link);
    }
    links
}

/// Written beside it first, then swapped in, so the file is never half there.
pub fn write(file: &Path, links: &Names<Link>) {
    if file.as_os_str().is_empty() { return; }
    let map: Map<String, Value> = links.iter().map(|(folder, link)| {
        let mut m = Map::new();
        m.insert("url".into(), link.url.clone().into());
        m.insert("files".into(), Value::Object(link.files.iter().map(|(k, v)| (k.to_string(), v.clone().into())).collect()));
        if let Some(parts) = &link.parts { m.insert("parts".into(), Value::Object(parts.iter().map(|(k, v)| (k.to_string(), (*v).into())).collect())); }
        (folder.to_string(), Value::Object(m))
    }).collect();
    // The C# version writes these signs this way. They only occur in names and links.
    let text: String = Value::Object(map).to_string().chars().map(|c| if matches!(c, '\'' | '<' | '>' | '&' | '\u{85}' | '\u{2028}' | '\u{2029}') { format!("\\u{:04x}", c as u32) } else { c.to_string() }).collect();
    let (new, old) = (beside(file, ".new"), beside(file, ".old"));
    let swap = || { fs::write(&new, &text)?; if file.exists() { fs::copy(file, &old)?; } fs::rename(&new, file) };
    for _ in 0..3 {
        match swap() { Ok(()) => return, Err(e) if e.kind() == ErrorKind::PermissionDenied => return, Err(_) => sleep(Duration::from_millis(50)) }
    }
}
