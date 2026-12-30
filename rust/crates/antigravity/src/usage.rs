//! Asks Antigravity's own command line program for the limits: `agy usage --json`, which Google made for scripts and overlays.
//! It calls no model and starts no chat. The program signs in by itself; the overlay never sees a key of it.
use serde_json::Value;
use std::{env, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, sync::mpsc::channel, thread, time::{Duration, Instant}};

const MOST: u64 = 256 * 1024;
/// It takes about 3 seconds, and longer on a slow line.
pub const LONGEST: Duration = Duration::from_secs(30);

/// Where Google's installer puts it, and then the folders of PATH.
pub fn find() -> Option<PathBuf> {
    let name = if cfg!(windows) { "agy.exe" } else { "agy" };
    let own = if cfg!(windows) { env::var_os("LOCALAPPDATA").map(|l| Path::new(&l).join("agy").join("bin")) } else { env::var_os("HOME").map(|h| Path::new(&h).join(".local").join("bin")) };
    let path = env::var_os("PATH").unwrap_or_default();
    own.into_iter().chain(env::split_paths(&path)).filter(|d| d.is_absolute()).map(|d| d.join(name)).find(|p| p.is_file())
}

/// None when it did not end in time or well, as when nobody is signed in, or when what it said can't be read.
pub fn ask(program: &Path, folder: &Path, longest: Duration) -> Option<Value> {
    let mut command = Command::new(program);
    command.args(["usage", "--json"]).env("AGY_CLI_DISABLE_AUTO_UPDATE", "true").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    if folder.is_dir() { command.current_dir(folder); }
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; command.creation_flags(0x0800_0000); } // No window.
    let until = Instant::now() + longest;
    let mut child = command.spawn().ok()?;
    let from = child.stdout.take()?;
    let (tell, said) = channel();
    // On a thread of its own, as something it started can hold the pipe open.
    let _ = thread::Builder::new().name("agy".into()).spawn(move || { let mut all = Vec::new(); let is_read = from.take(MOST).read_to_end(&mut all).is_ok(); let _ = tell.send(is_read.then_some(all)); });
    let said = said.recv_timeout(longest).ok().flatten();
    let is_well = said.is_some() && loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(20)),
            _ => break false,
        }
    };
    if !is_well { let _ = child.kill(); let _ = child.wait(); return None; }
    serde_json::from_slice(&said?).ok()
}
