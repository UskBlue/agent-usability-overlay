//! The buttons in the title bar, in three rows: Logistics and usage at the right, GalleryWalk, Continue with New, New project, Progress report, Save point and the person's own in the middle, Sync and the three dots at the left.
use crate::{el::*, paint::*};
use overlay_model::{App, Chat, Snapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Menu { Logistics, Usage, Walk, New, Saves, Mine, Sync, Settings, Project, Report }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row { Right, Middle, Left }
#[derive(Debug, Clone, PartialEq)]
pub enum BarAction { Turn(Menu), StartWalk, StartNew, StartProject, StartReport, StartSave, StartSync, PressOwn(usize), /** From the menu of the right mouse button. */ ShowPcs, Quit }

/// The buttons that show. False when the person hid one, or the app has no such thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown { pub sync: bool, pub walk: bool, pub new: bool, pub project: bool, pub report: bool, pub save: bool, pub own: bool, pub logistics: bool, pub usage: bool }
impl Default for Shown { fn default() -> Self { Shown { sync: true, walk: true, new: true, project: true, report: true, save: true, own: true, logistics: true, usage: true } } }

/// What a button says for a moment in place of its name; empty: its name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Says { pub walk: String, pub new: String, pub project: String, pub report: String, pub save: String, pub own: String, pub sync: String }

/// All that the bar shows.
#[derive(Debug, Clone, Default)]
pub struct Bar {
    pub shot: Snapshot,
    /// The chat on screen in the app. None is better than a guess, as words are sent to it.
    pub here: Option<Chat>,
    pub shown: Shown,
    /// The person wants no names on the buttons. What one says for a moment, such as "Saved", still shows.
    pub is_icons: bool,
    pub says: Says,
    /// How many ideas a walk asks for.
    pub ideas: String,
    /// Names and icons of the first two of the person's own buttons.
    pub own: Vec<(String, String)>,
    /// There is a newer version of the overlay.
    pub has_new: bool,
    /// The chat's project has a GitHub link of its own.
    pub has_link: bool,
    /// The chat on screen is asked for a report again and again: "every 30 minutes". Empty when it is not.
    pub asks: String,
    pub open: Option<Menu>,
}

/// The ids of the buttons a menu hangs under, for `View::rect_of`.
pub fn anchor(m: Menu) -> Id {
    Id(match m { Menu::Logistics => "bar logistics", Menu::Usage => "bar usage", Menu::Walk => "bar walk", Menu::New => "bar new", Menu::Project => "bar project", Menu::Report => "bar report", Menu::Saves => "bar save", Menu::Mine => "bar more", Menu::Sync => "bar sync", Menu::Settings => "bar dots" }, 0)
}
/// The row a menu hangs under. With its own button hidden that is the left one, under the three dots.
pub fn row_of(m: Menu, shown: Shown) -> (Row, Id) {
    let s = shown;
    match m {
        Menu::Logistics if s.logistics => (Row::Right, anchor(m)), Menu::Usage if s.usage => (Row::Right, anchor(m)), Menu::Walk if s.walk => (Row::Middle, anchor(m)), Menu::New if s.new => (Row::Middle, anchor(m)), Menu::Project if s.project => (Row::Middle, anchor(m)), Menu::Report if s.report => (Row::Middle, anchor(m)),
        Menu::Saves if s.save => (Row::Middle, anchor(m)), Menu::Mine if s.own => (Row::Middle, anchor(m)), Menu::Sync if s.sync => (Row::Left, anchor(m)), _ => (Row::Left, anchor(Menu::Settings)),
    }
}

pub(crate) fn percent_text(percent: Option<i32>) -> String { percent.map_or("-".into(), |p| format!("~{p}%")) }

impl Bar {
    /// One row. `is_tight`: without words, for where there is no room for them; at the right only Logistics loses its word.
    pub fn row(&self, row: Row, is_tight: bool, theme: &Theme) -> El<BarAction> {
        let is = |m| self.open == Some(m);
        let words = |says: &str, name: &str| if is_tight || says.is_empty() && self.is_icons { String::new() } else if says.is_empty() { name.to_string() } else { says.to_string() };
        // A button without its name tells it when it is pointed at.
        let named = |name: &str, tip: String| if !self.is_icons { tip } else if tip.is_empty() { name.to_string() } else { format!("{name}. {tip}") };
        let t = theme.text;
        let first = if self.shot.app == App::Claude { "Open a Code chat first" } else { "Open a chat first" };
        let mut all = vec![];
        let mut add = |gap: f32, e: El<BarAction>, id: Id, tip: String, action: BarAction| all.push(e.margin(gap, 0.0, 0.0, 0.0).id(id).tip(tip).on(action));
        match row {
            Row::Right => {
                let shared = self.shot.files.iter().filter(|f| f.chats.len() > 1).count();
                let tip = |m, tip: String| if is(m) { String::new() } else { tip };
                if self.shown.logistics { add(0.0, logistics_pill(shared, theme, is(Menu::Logistics), is_tight || self.is_icons), anchor(Menu::Logistics), tip(Menu::Logistics, named("Logistics", match shared { 0 => "Files your chats made".into(), 1 => "1 file changed by more than one chat".into(), n => format!("{n} files changed by more than one chat") })), BarAction::Turn(Menu::Logistics)); }
                let top = if self.shot.waiting() > 0 { self.shot.chats.iter().find(|c| c.is_waiting) } else { self.shot.open() };
                if self.shown.usage { add(6.0, pill(&self.shot, theme, is(Menu::Usage), self.is_icons), anchor(Menu::Usage), tip(Menu::Usage, named("Usage", usage_tip(&self.shot, top.map_or("", |c| &c.title), self.is_icons))), BarAction::Turn(Menu::Usage)); }
            }
            Row::Middle => {
                let here = self.here.as_ref();
                if self.shown.walk {
                    add(0.0, main_part(icon(Icon::Frames, t), &words(&self.says.walk, "GalleryWalk"), theme), anchor(Menu::Walk), format!("GalleryWalk: {} ideas. {}", self.ideas, match here { Some(c) if c.can_take_prompts => format!("Sends to: {}", c.title), None if self.shot.app == App::Claude => "Sends to the project on screen".into(), _ => "Opens a new chat".into() }), BarAction::StartWalk);
                    add(0.0, arrow_part(theme, is(Menu::Walk)), "bar walk arrow".into(), String::new(), BarAction::Turn(Menu::Walk));
                }
                if self.shown.new {
                    add(8.0, main_part(icon(Icon::Baton, t), &words(&self.says.new, "Continue with New"), theme), anchor(Menu::New), named("Continue with New", here.map_or(first.into(), |c| format!("Continue \"{}\" in a new chat", c.title))), BarAction::StartNew);
                    add(0.0, arrow_part(theme, is(Menu::New)), "bar new arrow".into(), String::new(), BarAction::Turn(Menu::New));
                }
                if self.shown.project {
                    add(8.0, main_part(icon(Icon::Folder, t), &words(&self.says.project, "New project"), theme), anchor(Menu::Project), "Start a new project, with its work sorted from day one".into(), BarAction::StartProject);
                    add(0.0, arrow_part(theme, is(Menu::Project)), "bar project arrow".into(), String::new(), BarAction::Turn(Menu::Project));
                }
                if self.shown.report {
                    let tip = here.map_or_else(|| named("Progress", "Open a Code chat or a project first".into()), |c| format!("Ask for a progress report. Sends to: {}{}", c.title, if self.asks.is_empty() { String::new() } else { format!(". Also asks by itself, {}", self.asks) }));
                    add(8.0, main_part(dot(icon(Icon::Report, t), (!self.asks.is_empty()).then_some(BLUE)), &words(&self.says.report, "Progress"), theme), anchor(Menu::Report), tip, BarAction::StartReport);
                    add(0.0, arrow_part(theme, is(Menu::Report)), "bar report arrow".into(), String::new(), BarAction::Turn(Menu::Report));
                }
                if self.shown.save {
                    let tip = if here.is_none() { first.into() } else if is_tight && !self.says.save.is_empty() { self.says.save.clone() } else { "Save a copy of this project".into() };
                    add(8.0, main_part(icon(Icon::Disk, t), &words(&self.says.save, "Save point"), theme), anchor(Menu::Saves), named("Save point", tip), BarAction::StartSave);
                    add(0.0, arrow_part(theme, is(Menu::Saves)), "bar save arrow".into(), String::new(), BarAction::Turn(Menu::Saves));
                }
                if self.shown.own {
                    for (i, (name, glyph)) in self.own.iter().take(2).enumerate() {
                        add(8.0, whole(sign(glyph, t, 14.0), &words(if glyph.is_empty() { name } else { "" }, name), theme, false), ("bar own", i).into(), here.map_or(name.clone(), |c| format!("{name}. Sends to: {}", c.title)), BarAction::PressOwn(i));
                    }
                    add(8.0, whole(icon(Icon::Plus, t), &words(&self.says.own, ""), theme, is(Menu::Mine)), anchor(Menu::Mine), if is(Menu::Mine) { String::new() } else { "My overlay buttons and keys".into() }, BarAction::Turn(Menu::Mine));
                }
            }
            Row::Left => {
                if self.shown.sync {
                    let tip = if self.has_link { "Get the newest version of this project from GitHub" } else if self.has_new { "The latest version of the overlay is ready. Click to update" } else { "Get the latest version of the overlay" };
                    add(0.0, main_part(dotted(icon(Icon::Arrows, t), self.has_new), &words(&self.says.sync, ""), theme), anchor(Menu::Sync), tip.into(), BarAction::StartSync);
                    add(0.0, arrow_part(theme, is(Menu::Sync)), "bar sync arrow".into(), String::new(), BarAction::Turn(Menu::Sync));
                }
                let says = self.dots_say();
                let tip = if is(Menu::Settings) { "" } else if is_tight && !says.is_empty() { says } else { "Overlay settings" };
                add(6.0, whole(dotted(three_dots(t), self.has_new && !self.shown.sync), &words(says, ""), theme, is(Menu::Settings)), anchor(Menu::Settings), tip.into(), BarAction::Turn(Menu::Settings));
            }
        }
        crate::el::row(all)
    }

    /// A hidden button can still be used by its key: what it says then shows at the dots.
    pub fn dots_say(&self) -> &str {
        let (s, w) = (&self.shown, &self.says);
        [(s.walk, &w.walk), (s.new, &w.new), (s.project, &w.project), (s.report, &w.report), (s.save, &w.save), (s.own, &w.own), (s.sync, &w.sync)].into_iter().find(|(shows, says)| !shows && !says.is_empty()).map_or("", |s| s.1)
    }
}

/// Without its words, the usage button tells here what they were.
fn usage_tip(shot: &Snapshot, title: &str, is_icons: bool) -> String {
    let state = if !is_icons { String::new() } else { match shot.waiting() { 0 if shot.is_fresh() => "Fresh 5 hours".into(), 0 => String::new(), 1 => "1 chat waits for you".into(), n => format!("{n} chats wait for you") } };
    [state.as_str(), title].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(". ")
}
/// The usage button: how the 5-hour limit goes for the chat on screen, or how many chats wait. `is_icons`: only its numbers, no words.
pub fn pill<A>(shot: &Snapshot, theme: &Theme, is_open: bool, is_icons: bool) -> El<A> {
    let open = shot.open();
    let color = open.map_or(BLUE, |c| Color::hex(&c.color));
    let mut words = open.filter(|c| c.percent.is_some()).map_or(if is_icons { "" } else { "Usage" }.into(), |c| percent_text(c.percent));
    let (mut back, mut over) = (if is_open { theme.raised } else { NEARLY_CLEAR }, theme.raised);
    let waiting = shot.waiting();
    let dial = if waiting > 0 {
        words = if is_icons { waiting.to_string() } else { format!("{waiting} waiting") };
        over = AMBER.with(0.42);
        back = if is_open { over } else { AMBER.with(0.28) };
        vec![ring(100.0, Color::rgb(0xE9B949), 14.0)]
    } else if shot.is_fresh() {
        words = if is_icons { "" } else { "Fresh 5 hours" }.into();
        vec![shape(Shape::Unwinding { color: GREEN }, 14.0, 14.0)]
    } else {
        let mut all = vec![];
        // A faint, still light behind the ring while a chat is at work. It never moves, so it costs nothing to keep there.
        if shot.is_busy() { all.push(shape(Shape::Glow { color }, 22.0, 22.0).margin(-4.0, -4.0, -4.0, -4.0).across(Align::Middle)); }
        all.push(ring(open.and_then(|c| c.percent).unwrap_or(0) as f32, color, 14.0));
        all
    };
    let says = if waiting > 0 { strong(words, theme.text, 12.0) } else { text(words, theme.text, 12.0) };
    whole_pill(vec![layers(dial).down(Align::Middle), says.margin(6.0, 0.0, 7.0, 0.0), dots(theme), arrow(is_open, theme)], back, over, theme)
}
fn whole_pill<A>(row: Vec<El<A>>, back: Color, over: Color, theme: &Theme) -> El<A> {
    boxed(crate::el::row(row).down(Align::Middle), Skin { back, over: Some(over), line: theme.line, edge: Edges::all(1.0), round: [7.0; 4], pad: Edges::new(9.0, 0.0, 8.0, 0.0), ..Skin::default() }).high(26.0)
}
/// `shared`: how many files were changed by more than one chat; a red dot tells of them.
pub fn logistics_pill<A>(shared: usize, theme: &Theme, is_open: bool, is_tight: bool) -> El<A> {
    let mut road = vec![icon(Icon::Road, theme.text)];
    if shared > 0 { road.push(shape(Shape::Disc { color: RED }, 6.0, 6.0).across(Align::End).down(Align::Start).margin(0.0, 2.0, -4.0, 0.0)); }
    // The icon's box is as high as the row, so its dot stands higher than the icon.
    whole_pill(vec![layers(road), text(if is_tight { "" } else { "Logistics" }, theme.text, 12.0).margin(7.0, 0.0, 6.0, 0.0), dots(theme), arrow(is_open, theme)], if is_open { theme.raised } else { NEARLY_CLEAR }, theme.raised, theme)
}

/// The small menu of the right mouse button on the left and right row.
pub fn context_menu(theme: &Theme, has_pcs: bool) -> El<BarAction> {
    let item = |words: &str, action| boxed(text(words, theme.text, 12.0), Skin { over: Some(theme.raised), down: Some(theme.line), round: [5.0; 4], pad: Edges::new(10.0, 5.0, 24.0, 6.0), ..Skin::default() }).on(action);
    let mut all = vec![];
    if has_pcs { all.push(item("My PCs", BarAction::ShowPcs)); }
    all.push(item("Close the overlay", BarAction::Quit));
    boxed(column(all), Skin { back: theme.back, line: theme.line, edge: Edges::all(1.0), round: [8.0; 4], pad: Edges::all(4.0), ..Skin::default() })
}
