//! release/tests.ps1, on a small made-up project with a cargo that only counts.
#![cfg(windows)]
use std::{fs, path::{Path, PathBuf}, process::Command};

struct Place(PathBuf);
impl Drop for Place { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

impl Place {
    fn new() -> Place {
        let p = Place(std::env::temp_dir().join(format!("overlay-publish-test-{}", std::process::id())));
        let _ = fs::remove_dir_all(&p.0);
        for folder in ["project/rust", "bin"] { fs::create_dir_all(p.0.join(folder)).unwrap(); }
        p.put("project/.gitignore", "target-*/\n");
        p.put("project/VERSION", "26\n");
        p.put("project/rust/code.rs", "one\n");
        p.put("bin/rustc.cmd", "@type \"%~dp0rust.txt\"\r\n");
        p.put("bin/rust.txt", "rustc 1\r\n");
        // Each run adds a line. With change.txt there, a file changes while the tests run. With fail.txt there, a test fails.
        p.put("bin/cargo.cmd", "@echo off\r\necho %*>>\"%~dp0runs.txt\"\r\nif exist \"%~dp0change.txt\" echo two>\"%~dp0..\\project\\rust\\code.rs\"\r\nif exist \"%~dp0fail.txt\" exit /b 1\r\nexit /b 0\r\n");
        for args in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-q", "-m", "First"]] {
            assert!(p.command("git").arg("-C").arg(p.0.join("project")).args(args).status().unwrap().success());
        }
        p
    }
    fn put(&self, at: &str, words: &str) { fs::write(self.0.join(at), words).unwrap(); }
    fn remove(&self, at: &str) { fs::remove_file(self.0.join(at)).unwrap(); }
    /// Without this PC's own settings for git, and with the made-up cargo and rustc first.
    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        let path = std::env::var_os("PATH").unwrap_or_default();
        c.env("PATH", std::env::join_paths(std::iter::once(self.0.join("bin")).chain(std::env::split_paths(&path))).unwrap());
        c.env("GIT_CONFIG_GLOBAL", "NUL").env("GIT_CONFIG_NOSYSTEM", "1");
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] { c.env_remove(name); }
        c
    }
    /// Whether it went well, and whether the tests ran.
    fn run(&self) -> (bool, bool) {
        let count = || fs::read_to_string(self.0.join("bin/runs.txt")).unwrap_or_default().lines().count();
        let before = count();
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("release/tests.ps1");
        let said = self.command("powershell").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).arg("-Project").arg(self.0.join("project")).output().unwrap();
        let is_left_out = String::from_utf8_lossy(&said.stdout).contains("not run again");
        let ran = count() - before;
        assert_eq!(ran, usize::from(!is_left_out), "{said:?}");
        (said.status.success(), ran == 1)
    }
}

const RAN: (bool, bool) = (true, true);
const LEFT_OUT: (bool, bool) = (true, false);
const FAILED: (bool, bool) = (false, true);

#[test]
fn tests_are_left_out_only_when_nothing_changed() {
    let p = Place::new();
    assert_eq!([p.run(), p.run()], [RAN, LEFT_OUT]);
    let runs = fs::read_to_string(p.0.join("bin/runs.txt")).unwrap();
    assert!(runs.starts_with("test --locked --workspace "), "all of them: {runs}");

    p.put("project/VERSION", "27\n");
    assert_eq!([p.run(), p.run()], [RAN, LEFT_OUT], "another version");
    p.put("project/rust/new.rs", "new\n");
    assert_eq!([p.run(), p.run()], [RAN, LEFT_OUT], "a new file that git doesn't know yet");
    p.remove("project/rust/new.rs");
    assert_eq!(p.run(), RAN, "a file that is gone");
    p.put("bin/rust.txt", "rustc 2\r\n");
    assert_eq!([p.run(), p.run()], [RAN, LEFT_OUT], "another Rust");

    // Tests that failed count for nothing, and neither do the ones that passed before them.
    p.put("bin/fail.txt", "");
    p.put("project/rust/code.rs", "wrong\n");
    assert_eq!([p.run(), p.run()], [FAILED, FAILED]);
    p.remove("bin/fail.txt");
    assert_eq!([p.run(), p.run()], [RAN, LEFT_OUT]);

    p.put("project/rust/code.rs", "three\n");
    p.put("bin/change.txt", "");
    assert_eq!(p.run(), RAN, "a file changes while they run");
    p.remove("bin/change.txt");
    assert_eq!([p.run(), p.run()], [RAN, LEFT_OUT]);

    let git = p.command("git").arg("-C").arg(p.0.join("project")).args(["diff", "--cached", "--name-only"]).output().unwrap();
    assert!(git.status.success() && git.stdout.is_empty(), "the project's own index stays as it was");
}
