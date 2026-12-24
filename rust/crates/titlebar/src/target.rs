use crate::WindowId;
use overlay_model::App;

/// What tells the chat on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NameFrom {
    /// The window's own name and those of its panes, the window first, without these ends.
    Window { tails: &'static [&'static str] },
    /// Only a button in the title bar whose name starts like this. `project`: how the name of what tells the project starts.
    Button { chat: &'static str, project: &'static str },
}

/// How to read one app's title bar. Lengths are at 96 dpi.
#[derive(Debug, PartialEq)]
pub struct TargetApp {
    pub app: App,
    /// The window's class and its program.
    pub class: &'static str,
    pub exe: &'static str,
    /// How far down icons are looked for, and names.
    pub bar_height: f64,
    pub names_height: f64,
    /// What minimize, maximize and close take at the right end. The overlay stays 6 clear of it.
    pub caption: f64,
    /// Where the overlay may begin, and where Sync may: behind the app's buttons that are always there.
    pub from: f64,
    pub sync_from: f64,
    pub name: NameFrom,
    /// The only web site whose pages are the app's own; None if the app shows no others in its window.
    pub site: Option<&'static str>,
    /// Panes with this name hold messages.
    pub messages: &'static str,
}

pub static CLAUDE: TargetApp = TargetApp {
    app: App::Claude, class: "Chrome_WidgetWin_1", exe: "claude.exe", bar_height: 44.0, names_height: 90.0, caption: 138.0, from: 300.0, sync_from: 286.0,
    name: NameFrom::Window { tails: &[" \u{2014} Claude", " - Claude Code", " - Claude", " controls"] }, site: Some("claude.ai"), messages: "Chat messages",
};

pub static ANTIGRAVITY: TargetApp = TargetApp {
    app: App::Antigravity, class: "Chrome_WidgetWin_1", exe: "Antigravity.exe", bar_height: 44.0, names_height: 90.0, caption: 104.0, from: 211.0, sync_from: 197.0,
    name: NameFrom::Button { chat: "Conversation: ", project: "Project: " }, site: None, messages: "Chat messages",
};

impl TargetApp {
    pub fn of(app: App) -> &'static TargetApp { match app { App::Claude => &CLAUDE, App::Antigravity => &ANTIGRAVITY } }

    /// Whether a page with this address is the app's own.
    pub(crate) fn is_own(&self, address: &str) -> bool {
        let Some(site) = self.site else { return true };
        let address = address.trim().to_ascii_lowercase();
        if !address.starts_with("http") { return true; }
        let Some((_, rest)) = address.split_once("://") else { return false };
        let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
        let host = host.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
        host == site || host.strip_suffix(site).is_some_and(|h| h.ends_with('.'))
    }
}

/// A window to look at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target { pub window: WindowId, pub app: &'static TargetApp }
