/// Something of a project that is taken or left out as a whole: a kind of thing for Claude, a top folder (its key ends with /), or the files beside them (no key).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Part {
    pub key: String,
    pub files: usize,
    pub is_taken: bool,
    /// The person has not chosen about it, though they have about others.
    pub is_new: bool,
    /// In order, without doubles.
    pub names: Vec<String>,
}
impl Part {
    pub fn name(&self) -> String { name_of(&self.key) }
    pub fn is_for_claude(&self) -> bool { FOR_CLAUDE.iter().any(|k| k.0 == self.key) }
}

/// What Claude acts on by itself, wherever in a project it lies.
pub(crate) const FOR_CLAUDE: [(&str, &str); 5] =
    [(".claude/skills", "Claude skills"), (".claude/agents", "Claude agents"), (".claude/commands", "Claude commands"), ("CLAUDE.md", "Instructions for Claude"), (".claude", "Other Claude files")];
/// Not taken unless the person turns them on.
pub(crate) const STARTS_OFF: [&str; 3] = [".claude/skills", ".claude/agents", ".claude/commands"];

pub fn name_of(key: &str) -> String {
    FOR_CLAUDE.iter().find(|k| k.0 == key).map_or_else(|| if key.is_empty() { "Files in the top folder" } else { key.trim_end_matches('/') }, |k| k.1).to_string()
}

/// In small letters, letter by letter, so it does not depend on the language of Windows.
fn low(s: &str) -> String { s.chars().map(|c| { let mut l = c.to_lowercase(); match (l.next(), l.next()) { (Some(one), None) => one, _ => c } }).collect() }

/// The key of the part a file belongs to, and its name in there.
pub fn part_of(at: &str) -> (String, String) {
    let small = low(at);
    let (as_is, seg): (Vec<&str>, Vec<&str>) = (at.split('/').collect(), small.split('/').collect());
    for i in 0..seg.len().saturating_sub(2) {
        if seg[i] == ".claude" && matches!(seg[i + 1], "skills" | "agents" | "commands") && !seg[i + 2].is_empty() {
            let name = as_is[i + 2];
            let cut = if seg[i + 2].ends_with(".md") { name.len() - 3 } else { name.len() };
            return (format!(".claude/{}", seg[i + 1]), name[..cut].to_string());
        }
    }
    let last = seg[seg.len() - 1];
    let key = if matches!(last, "claude.md" | "claude.local.md" | "agents.md" | "agents.override.md") || seg.windows(3).any(|w| w[0] == ".claude" && w[1] == "rules") { "CLAUDE.md" }
        else if seg.iter().any(|s| matches!(*s, ".claude" | ".claude-plugin")) { ".claude" }
        else { at.find('/').map_or("", |cut| &at[..=cut]) };
    (key.to_string(), at.to_string())
}

/// Settings that make Claude run or connect to things are not taken from a download, nor is Git's own store.
pub(crate) fn is_unsafe(at: &str) -> bool {
    let small = low(at);
    let seg: Vec<&str> = small.split('/').collect();
    let last = seg[seg.len() - 1];
    last == ".mcp.json" || seg.contains(&".git") || seg.windows(3).any(|w| w[0] == ".claude" && w[1] == "hooks")
        || seg.len() > 1 && seg[seg.len() - 2] == ".claude" && last.strip_prefix("settings").is_some_and(|r| r.ends_with(".json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_are_sorted_into_parts() {
        for (at, want) in [(".claude/skills/deploy/SKILL.md", ".claude/skills"), ("sub/.CLAUDE/Skills/x/a.py", ".claude/skills"), (".claude/agents/check.md", ".claude/agents"), (".claude/commands/go.md", ".claude/commands"), (".claude/skills/x/CLAUDE.md", ".claude/skills"),
            ("CLAUDE.md", "CLAUDE.md"), ("docs/agents.md", "CLAUDE.md"), (".claude/rules/a.md", "CLAUDE.md"), (".claude/output-styles/x.md", ".claude"), (".claude-plugin/plugin.json", ".claude"), ("src/a/b.js", "src/"), ("skills/x.md", "skills/"), ("index.html", ""), ("MYCLAUDE.md", "")] { assert_eq!(part_of(at).0, want, "{at}"); }
        assert_eq!(part_of(".claude/agents/check.md").1, "check");
        assert_eq!(part_of("a/.Claude/Agents/Check.MD").1, "Check");
    }
    #[test]
    fn what_is_never_taken() {
        for bad in [".claude/settings.json", ".claude/settings.local.json", "a/.CLAUDE/SETTINGS.json", ".claude/hooks/x.ps1", "a/.claude/hooks/b/c", ".mcp.json", "x/.MCP.json", ".git/config", "a/.GIT/x", "a/.git"] { assert!(is_unsafe(bad), "{bad}"); }
        for good in ["settings.json", ".claude/settings/a.json", ".claude/settings.json/x", ".claude/x/settings.json", "hooks/x", ".gitignore", "a.mcp.json", ".github/x"] { assert!(!is_unsafe(good), "{good}"); }
    }
}
