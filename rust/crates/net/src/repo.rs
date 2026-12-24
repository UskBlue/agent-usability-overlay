//! Links to GitHub projects, and a project's files as GitHub packs them.
use crate::get::{get, GetError, Limits, Over, Transport};
use overlay_model::Trouble;
use std::time::Duration;

const MOST_BYTES: usize = 300 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo { pub owner: String, pub name: String, /// HEAD when the link names none.
    pub branch: String }

fn strip<'a>(s: &'a str, start: &str) -> Option<&'a str> { s.get(..start.len()).filter(|h| h.eq_ignore_ascii_case(start)).map(|_| &s[start.len()..]) }

impl Repo {
    /// Owner, project and branch out of a GitHub link; None when it is not one.
    pub fn parse(url: &str) -> Option<Repo> {
        let s = url.trim();
        let s = strip(s, "https://").or_else(|| strip(s, "http://")).unwrap_or(s);
        let s = strip(strip(s, "www.").unwrap_or(s), "github.com/")?;
        let s = &s[..s.find(['?', '#']).unwrap_or(s.len())];
        let s = s.strip_suffix('/').unwrap_or(s);
        let (owner, rest) = s.split_once('/')?;
        let (name, tree) = rest.split_once('/').map_or((rest, None), |(n, t)| (n, Some(t)));
        let name = match name.len().checked_sub(4) { Some(n) if n > 0 && name.get(n..).is_some_and(|e| e.eq_ignore_ascii_case(".git")) => &name[..n], _ => name };
        let branch = match tree { None => String::new(), Some(t) => {
            let b = strip(t, "tree/")?;
            if b.is_empty() || b.chars().count() > 200 || !b.chars().all(|c| c.is_alphanumeric() || "_./@+()%-".contains(c)) { return None; }
            unescape(b)
        } };
        let is_good = (1..=39).contains(&owner.len()) && owner.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            && (1..=100).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && !name.trim_matches('.').is_empty()
            && !branch.contains("..") && !branch.chars().any(|c| c < '!' || "\\?*:[~^".contains(c));
        is_good.then(|| Repo { owner: owner.into(), name: name.into(), branch: if branch.is_empty() { "HEAD".into() } else { branch } })
    }
    /// GitHub does not look at capitals.
    pub fn is_same(&self, other: &Repo) -> bool { self.is_same_project(other) && self.branch.eq_ignore_ascii_case(&other.branch) }
    pub fn is_same_project(&self, other: &Repo) -> bool { self.owner.eq_ignore_ascii_case(&other.owner) && self.name.eq_ignore_ascii_case(&other.name) }

    /// The whole project as a zip.
    pub fn download(&self, by: &dyn Transport) -> Result<Vec<u8>, Trouble> {
        let branch = if self.branch == "HEAD" { "HEAD".into() } else { format!("refs/heads/{}", self.branch.split('/').map(escape).collect::<Vec<_>>().join("/")) };
        let url = format!("https://codeload.github.com/{}/{}/zip/{branch}", self.owner, self.name);
        get(by, &url, Limits { most: MOST_BYTES, over: Over::Refuse, timeout: Duration::from_secs(20) }, false).map_err(|e| Trouble::new(match e {
            GetError::TooBig => "That project is over 300 MB, too big for the overlay",
            GetError::Status(404) => "GitHub can't find it. Is it private, or is the link wrong?",
            GetError::CutOff => "The download was cut off. Nothing was changed",
            _ => "Couldn't reach GitHub",
        }))
    }
}

fn escape(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn unescape(s: &str) -> String {
    let (b, mut to, mut at) = (s.as_bytes(), Vec::new(), 0);
    while at < b.len() {
        let two = (b[at] == b'%').then(|| b.get(at + 1..at + 3)).flatten().filter(|t| t.iter().all(u8::is_ascii_hexdigit)).and_then(|t| u8::from_str_radix(std::str::from_utf8(t).ok()?, 16).ok());
        match two { Some(v) => { to.push(v); at += 3; } None => { to.push(b[at]); at += 1; } }
    }
    String::from_utf8_lossy(&to).into_owned()
}
