//! The apps the overlay can sit on, as data.

/// Measures are for a screen at 100%.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    /// The program's file, as it is in Windows and in Linux, in any case of letters.
    pub program: String,
    /// The class of its main window; only that kind is followed.
    pub window_class: String,
    /// Parts of a path that make a program with the same name another one.
    pub not_in: Vec<String>,
    /// How far from the left the app's own menu and buttons reach: the left part starts there, and the others a little further on.
    pub left_from: f64,
    pub from: f64,
    /// The room at the right for minimize, maximize and close.
    pub right: f64,
    /// How far below the top of the window the middle of the title bar is.
    pub middle: f64,
}

impl Target {
    /// Windows' three buttons take 46 pixels each; the app's own reach about 300 in from the left.
    pub fn claude() -> Self {
        // Claude Code's own program has the same name and does not count.
        Target { program: "claude.exe".into(), window_class: "Chrome_WidgetWin_1".into(), not_in: ["claude-code", "ClaudeCode", "\\.local\\bin\\"].map(Into::into).into(),
            left_from: 286.0, from: 300.0, right: 3.0 * 46.0 + 6.0, middle: 22.0 }
    }
    /// It draws those three itself, 28 pixels each with 4 between them and 16 beside them. The same limits as in overlay-titlebar.
    pub fn antigravity() -> Self {
        Target { program: "Antigravity.exe".into(), window_class: "Chrome_WidgetWin_1".into(), not_in: Vec::new(), left_from: 197.0, from: 211.0, right: 104.0 + 6.0, middle: 25.0 }
    }
    /// Whether a program's whole path is the app's.
    pub fn is(&self, path: &str) -> bool {
        let path = path.to_lowercase();
        path.rsplit(['\\', '/']).next() == Some(&self.program.to_lowercase()) && !self.not_in.iter().any(|p| path.contains(&p.to_lowercase()))
    }
}

/// Which app the overlay sits on. `front`: the one in front, if it is one of them. `there`, for each: 0 without a window, 1 with one that is out of
/// sight, 2 with one that can be seen. While something else is in front it stays where it is, unless only another one can be seen.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn choose(now: usize, front: Option<usize>, there: &[u8]) -> usize {
    front.unwrap_or_else(|| (0..there.len()).max_by_key(|i| (there[*i], *i == now, std::cmp::Reverse(*i))).unwrap_or(now))
}

#[cfg(test)]
mod tests {
    use super::{choose, Target};
    #[test]
    fn which_app() {
        assert_eq!([choose(0, Some(1), &[2, 2]), choose(1, Some(0), &[2, 2])], [1, 0], "at once to the one in front");
        assert_eq!([choose(0, None, &[2, 2]), choose(1, None, &[2, 2])], [0, 1], "another program in front changes nothing");
        assert_eq!([choose(0, None, &[1, 2]), choose(1, None, &[2, 0]), choose(1, None, &[1, 0])], [1, 0, 0], "minimized or closed: to the other one");
        assert_eq!([choose(1, None, &[1, 1]), choose(1, None, &[0, 0]), choose(0, None, &[0])], [1, 1, 0], "none in sight: it waits where it was");
    }
    #[test]
    fn programs() {
        let (c, a) = (Target::claude(), Target::antigravity());
        assert!(c.is("C:\\Program Files\\WindowsApps\\Claude_1\\app\\Claude.exe") && a.is("C:\\Users\\x\\AppData\\Local\\Programs\\Antigravity\\Antigravity.exe"));
        for not in ["", "C:\\x\\claude-code\\2.1\\claude.exe", "C:\\Users\\x\\.local\\bin\\claude.exe", "C:\\x\\notclaude.exe", "C:\\claude.exe\\other.exe"] { assert!(!c.is(not), "{not}"); }
    }
}
