//! Looks at the project's own files: the limits of PLAN.md that a reader could miss. Each has its reason beside it.
use std::{fs, path::{Path, PathBuf}};

fn home() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..") }
/// Each file of text in the project, by its place in it.
fn files() -> Vec<(String, String)> {
    fn walk(folder: &Path, home: &Path, all: &mut Vec<(String, String)>) {
        for e in fs::read_dir(folder).unwrap().flatten() {
            let (path, name) = (e.path(), e.file_name());
            if [".git", "target", "node_modules"].iter().any(|n| name == *n) || path.is_symlink() { continue; }
            if path.is_dir() { walk(&path, home, all); continue; }
            if let Ok(words) = fs::read_to_string(&path) { all.push((path.strip_prefix(home).unwrap().to_string_lossy().replace('\\', "/"), words)); }
        }
    }
    let (home, mut all) = (home(), vec![]);
    walk(&home, &home, &mut all);
    assert!(all.iter().any(|f| f.0 == "rust/crates/model/tests/rules.rs"));
    all
}
/// The places of lines that `is_bad`, for the message of a test.
fn bad(is_looked_at: impl Fn(&str) -> bool, is_bad: impl Fn(&str) -> bool) -> Vec<String> {
    files().iter().filter(|f| is_looked_at(&f.0)).flat_map(|(at, words)| words.lines().enumerate().filter(|l| is_bad(l.1)).map(|l| format!("{at}:{}", l.0 + 1)).collect::<Vec<_>>()).collect()
}
/// Whether an address of Tailscale's own range, 100.64.0.0 to 100.127.255.255, is in it.
fn has_tailscale(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_digit() && c != '.').any(|w| {
        let n: Vec<_> = w.trim_matches('.').split('.').map(str::parse::<u8>).collect();
        n.len() == 4 && n.iter().all(Result::is_ok) && n[0] == Ok(100) && matches!(n[1], Ok(64..=127))
    })
}
/// Whether something as long as a real token follows its first letters.
fn has_token(line: &str) -> bool {
    line.match_indices("sk-ant-").any(|(at, _)| line[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).count() > 80)
}

/// The project is public: the address of the maker's own PC stays out of it.
#[test]
fn no_address_of_a_real_pc() {
    assert!(has_tailscale("at 100.101.2.3:80") && !has_tailscale("100.128.0.1") && !has_tailscale("1.100.64.0.1") && !has_tailscale("100.64"));
    // Made-up PCs, all in 100.64.0.
    assert_eq!(bad(|at| !at.ends_with("rules.rs"), |l| has_tailscale(&l.replace("100.64.0.", ""))), Vec::<String>::new());
}

/// Whoever has one can start the person's tasks, or sign a version as the maker.
#[test]
fn no_token_or_secret_key() {
    assert!(has_token(&format!("\"sk-ant-oat01-{}\"", "a".repeat(90))) && !has_token("sk-ant-oat01-made-up"));
    assert_eq!(bad(|_| true, has_token), Vec::<String>::new());
    assert!(files().iter().all(|f| !f.0.ends_with(".key")));
}

/// The overlay takes no token of Claude, for no way of sending.
#[test]
fn asks_for_no_token_of_claude() {
    let is_code = |at: &str| at.starts_with("rust/crates/") && at.contains("/src/") && at.ends_with(".rs");
    assert_eq!(bad(is_code, |l| ["sk-ant-", "api.anthropic.com", "claude_code/routines"].iter().any(|w| l.contains(w))), Vec::<String>::new());
}

/// One crate reaches the network, so its list of allowed addresses holds for the whole overlay.
#[test]
fn only_net_reaches_the_network() {
    let is_other = |at: &str| at.starts_with("rust/crates/") && at.contains("/src/") && at.ends_with(".rs") && !at.starts_with("rust/crates/net/");
    let ways = ["TcpStream", "TcpListener", "UdpSocket", "WinHttp", "WinINet", "InternetOpen", "reqwest", "ureq"];
    assert_eq!(bad(is_other, |l| ways.iter().any(|w| l.contains(w))), Vec::<String>::new());
}

/// Old settings, old PCs and an old install are real. Elsewhere, how the C# version did something is no reason to do it so.
#[test]
fn the_first_version_binds_only_where_it_is_met() {
    let met = ["net/src/js.rs", "net/src/link.rs", "actions/src/sha1.rs", "actions/src/savepoint.rs", "actions/tests/savepoints.rs", "sync/src/record.rs", "sync/src/link.rs", "sync/src/paths.rs", "sync/tests/extra.rs", "model/tests/rules.rs"];
    let is_other = |at: &str| at.starts_with("rust/crates/") && at.ends_with(".rs") && !at.starts_with("rust/crates/setup/") && !met.iter().any(|m| at.ends_with(m));
    assert_eq!(bad(is_other, |l| l.contains("C#") || l.contains(".NET")), Vec::<String>::new());
}
