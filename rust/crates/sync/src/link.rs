use crate::names::fold;

/// The overlay's own project.
pub use overlay_model::HOME;

/// What a GitHub link points to. The branch is HEAD when the link names none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo { pub owner: String, pub name: String, pub branch: String }

/// Without this start, in capitals or not.
fn after<'a>(s: &'a str, start: &str) -> Option<&'a str> { s.get(..start.len()).filter(|h| h.eq_ignore_ascii_case(start)).map(|_| &s[start.len()..]) }

/// %23 becomes #. What is no text that way stays as it is.
fn unescape(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), String::new(), 0);
    let hex = |i: usize| Some(((*b.get(i + 1)? as char).to_digit(16)? * 16 + (*b.get(i + 2)? as char).to_digit(16)?) as u8);
    while i < b.len() {
        let mut run = Vec::new();
        while b.get(i) == Some(&b'%') { let Some(n) = hex(i) else { break }; run.push(n); i += 3; }
        for part in run.utf8_chunks() { out += part.valid(); for n in part.invalid() { out += &format!("%{n:02X}"); } }
        if let Some(c) = s[i..].chars().next().filter(|_| i < b.len() && (b[i] != b'%' || hex(i).is_none())) { out.push(c); i += c.len_utf8(); }
    }
    out
}

impl Repo {
    /// None when it is not a link to a GitHub project.
    pub fn parse(url: &str) -> Option<Repo> {
        let url = url.trim();
        let s = after(url, "https://").or_else(|| after(url, "http://")).unwrap_or(url);
        let s = after(after(s, "www.").unwrap_or(s), "github.com/")?;
        let s = match s.find(['?', '#']) { Some(cut) if s[cut..].contains('\n') => return None, Some(cut) => &s[..cut], None => s };
        let (owner, rest) = s.split_once('/')?;
        let (name, rest) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let bare = name.len().checked_sub(4).filter(|n| *n > 0 && name.get(*n..).is_some_and(|e| e.eq_ignore_ascii_case(".git"))).map_or(name, |n| &name[..n]);
        let branch = match after(rest, "/tree/") { Some(b) if b.len() > 1 => b.strip_suffix('/').unwrap_or(b), Some("") => return None, Some(b) => b, None if rest.is_empty() || rest == "/" => "", None => return None };
        let is_plain = |s: &str, most: usize, more: &str| (1..=most).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
        // Letters of any language, also with a loose accent.
        let is_branch = branch.encode_utf16().count() <= 200 && branch.chars().all(|c| c.is_alphanumeric() || "_./@+()%-".contains(c) || ('\u{300}'..='\u{36F}').contains(&c));
        if !is_plain(owner, 39, "-") || !is_plain(bare, 100, "._-") || bare.trim_matches('.').is_empty() || !is_branch { return None; }
        let branch = unescape(branch);
        if branch.contains("..") || branch.chars().any(|c| c <= ' ' || "\\?*:[~^".contains(c)) { return None; }
        Some(Repo { owner: owner.into(), name: bare.into(), branch: if branch.is_empty() { "HEAD".into() } else { branch } })
    }

    /// Where GitHub has it as a zip.
    pub fn zip_url(&self) -> String {
        let branch = if self.branch == "HEAD" { "HEAD".into() } else {
            "refs/heads/".to_string() + &self.branch.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()
        };
        format!("https://codeload.github.com/{}/{}/zip/{branch}", self.owner, self.name)
    }

    pub(crate) fn is(&self, other: &Repo) -> bool { self.is_project(other) && fold(&self.branch) == fold(&other.branch) }
    fn is_project(&self, other: &Repo) -> bool { self.owner.eq_ignore_ascii_case(&other.owner) && self.name.eq_ignore_ascii_case(&other.name) }
}

/// True for the link of the overlay itself, which never lands in a chat's folder.
pub fn is_home(url: &str) -> bool { Repo::parse(url).is_some_and(|r| homes().any(|h| r.is(&h))) }
/// True for any branch of the overlay's own project.
pub fn is_ours(url: &str) -> bool { Repo::parse(url).is_some_and(|r| homes().any(|h| r.is_project(&h))) }
fn homes() -> impl Iterator<Item = Repo> { std::iter::once(&HOME).chain(overlay_model::HOMES_BEFORE).filter_map(|u| Repo::parse(u)) }

#[cfg(test)]
mod tests {
    use super::*;
    fn is(url: &str) -> Option<String> { Repo::parse(url).map(|r| [r.owner, r.name, r.branch].join("/")) }
    #[test]
    fn links_are_understood() {
        for (url, want) in [("https://github.com/me/shop", "me/shop/HEAD"), ("github.com/me/shop.git", "me/shop/HEAD"), ("https://www.github.com/me/my.shop/", "me/my.shop/HEAD"), (" https://github.com/me/shop/tree/dev/new ", "me/shop/dev/new"),
            ("https://github.com/me/shop?tab=readme#x", "me/shop/HEAD"), ("https://GITHUB.COM/me/shop", "me/shop/HEAD"),
            // What the C# version gives for these.
            ("github.com/me/x.git.git", "me/x.git/HEAD"), ("github.com/me/.git", "me/.git/HEAD"), ("github.com/me/shop.GIT/", "me/shop/HEAD"), ("github.com/me/shop/tree/dev/", "me/shop/dev"), ("github.com/me/shop/tree/dev//", "me/shop/dev/"), ("github.com/me/shop/tree//", "me/shop//"),
            ("HTTP://WWW.GitHub.com/me/shop#a/b?c", "me/shop/HEAD"), ("github.com/me/shop.git/tree/a", "me/shop/a"), ("github.com/me/shop/TREE/a", "me/shop/a"), ("github.com/me/shop/tree/%zz%41%ff%C3", "me/shop/%zzA%FF%C3"), ("github.com/me/shop/tree/café", "me/shop/café"),
            ("github.com/-/a", "-/a/HEAD"), ("github.com/me/shop/tree/a%2Fb", "me/shop/a/b"), ("github.com/me/shop/tree/e\u{301}", "me/shop/e\u{301}")] { assert_eq!(is(url).as_deref(), Some(want), "{url}"); }
        assert_eq!(is(&format!("github.com/a/{}.git", "b".repeat(100))), Some(format!("a/{}/HEAD", "b".repeat(100))));
    }
    #[test]
    fn other_links_are_not() {
        for bad in ["", "hello", "https://evil.com/github.com/me/shop", "https://github.com.evil.com/me/shop", "https://github.com/me", "https://github.com/me/..", "https://github.com/me/shop/tree/../../x", "https://github.com/me/shop/issues/4",
            "github.com/me/shop/tree/", "github.com/me/shop/tree", "github.com/me/shop//", "github.com/me/shop?x\ny", "github.com/me/s hop", "github.com/me/shop/tree/%20", "github.com/me/...", "github.com/m\u{212a}/shop", "github.com/me/shop/tree/a%7Eb", "é", "https://gïthub.com/a/b"] { assert_eq!(is(bad), None, "{bad}"); }
        assert_eq!(is(&format!("github.com/{}/x", "a".repeat(40))), None);
        assert_eq!(is(&format!("github.com/a/{}", "b".repeat(101))), None);
    }
    #[test]
    fn branch_names_with_other_signs() {
        let b = |u: &str| Repo::parse(&format!("https://github.com/me/shop/tree/{u}")).map(|r| r.branch);
        for (u, want) in [("feature/%2312-x", Some("feature/#12-x")), ("fix+more", Some("fix+more")), ("npm/@types/node-1", Some("npm/@types/node-1")), ("caf%C3%A9", Some("café")), ("%2e%2e/x", None), ("a%5Cb", None)] { assert_eq!(b(u).as_deref(), want, "{u}"); }
        let url = |u: &str| Repo::parse(u).unwrap().zip_url();
        assert_eq!(url("github.com/me/shop"), "https://codeload.github.com/me/shop/zip/HEAD");
        assert_eq!(url("github.com/me/shop/tree/feature/%2312-x+%C3%A9"), "https://codeload.github.com/me/shop/zip/refs/heads/feature/%2312-x%2B%C3%A9");
    }
    #[test]
    fn only_the_overlays_own_project_is_ours() {
        assert!(is_ours(HOME) && is_ours(&format!("{HOME}/tree/dev")) && !is_ours("https://github.com/someone/claude-usability-overlay") && !is_ours("x"));
        assert!(overlay_model::HOMES_BEFORE.iter().all(|h| is_home(h) && is_ours(h)));
        assert!(is_home(HOME) && is_home("github.com/uskblue/Claude-usability-overlay.git/") && !is_home(&format!("{HOME}/tree/dev")));
    }
}
