//! Finds Claude Code's own program, and an overlay that is there already.
use crate::{files, system::System, task, Places};
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}, time::SystemTime};

/// Files that fit a path in which a part may be "*" or end with it.
fn fits(from: &Path, parts: &[&str]) -> Vec<PathBuf> {
    let Some((first, rest)) = parts.split_first() else { return if from.is_file() { vec![from.into()] } else { vec![] } };
    let Some(start) = first.strip_suffix('*') else { return fits(&from.join(first), rest) };
    let Ok(all) = fs::read_dir(from) else { return vec![] };
    all.flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(&start.to_lowercase())).flat_map(|e| fits(&e.path(), rest)).collect()
}

/// Claude Code's own program, which the Claude app downloads the first time its Code tab is used. The newest, or else the one in PATH.
pub fn claude_code(p: &Places) -> Option<PathBuf> {
    let mut found = Vec::new();
    for (from, parts) in [(&p.local, vec!["Claude-Data", "*"]), (&p.roaming, vec!["Claude"]), (&p.local, vec!["Packages", "Claude_*", "LocalCache", "Roaming", "Claude"])] {
        for end in [&["claude-code", "*", "*", "claude.exe"][..], &["claude-code", "*", "claude.exe"]] { found.extend(fits(from, &[&parts[..], end].concat())); }
    }
    let when = |f: &PathBuf| f.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    found.into_iter().max_by_key(when).or_else(|| p.path.iter().filter(|d| d.is_absolute()).flat_map(|d| ["claude.exe", "claude.cmd"].map(|n| d.join(n))).find(|f| f.is_file()))
}

pub fn antigravity(p: &Places) -> Option<PathBuf> { Some(p.local.join("Programs").join("antigravity").join("Antigravity.exe")).filter(|f| f.is_file()) }

/// The folder with the overlay in use: the one the Windows task starts, or else the usual one. None when there is none.
pub fn installed(s: &dyn System) -> Option<PathBuf> {
    let from_task = s.task(task::NAME).and_then(|x| task::program(&x)).filter(|e| e.file_name().is_some_and(|n| n.eq_ignore_ascii_case(files::EXE)));
    from_task.into_iter().chain([s.places().exe()]).find(|e| e.is_file()).and_then(|e| e.parent().map(Into::into))
}

/// The folder Claude Code reads the mod's marketplace from; None when it does not know it.
pub fn marketplace(p: &Places) -> Option<PathBuf> {
    let all: Value = serde_json::from_slice(&fs::read(p.claude().join("plugins").join("known_marketplaces.json")).ok()?).ok()?;
    all.get("usage-button")?.get("source")?.get("path")?.as_str().map(Into::into)
}

/// The same folder on Windows, however its name is written.
pub fn is_same(a: &Path, b: &Path) -> bool {
    let text = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    text(a) == text(b) || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}
