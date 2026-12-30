//! The program itself. It is given a folder with nothing in it, so it stops before it changes anything.
#![cfg(windows)]
use std::{fs, process::{Command, Stdio}, thread, time::{Duration, Instant}};

/// As Install.cmd and get.ps1 run it. A window would keep it waiting.
#[test]
fn install_asks_nothing_by_itself() {
    let empty = std::env::temp_dir().join(format!("overlay-setup-empty-{}", std::process::id()));
    fs::create_dir_all(&empty).unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_overlay-setup")).arg("install").arg("--from").arg(&empty).stdout(Stdio::piped()).spawn().unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    while p.try_wait().unwrap().is_none() {
        if Instant::now() > until { let _ = p.kill(); let _ = fs::remove_dir_all(&empty); panic!("it waits for an answer"); }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = fs::remove_dir_all(&empty);
    let out = p.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains(overlay_setup::install::MISSING));
}
