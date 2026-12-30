//! The buttons in the title bar, in three rows. At first: Logistics and usage at the right, GalleryWalk, Continue with New, New project, Progress report, Save point and the person's own in the middle, Sync at the left.
//! The person can drag each of them to any place in any row. Only the three dots stay where they are, at the end of the left one.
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

/// A button that can be dragged to another place. The person's own ones go together, with their plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item { Sync, Walk, New, Project, Report, Save, Own, Logistics, Usage }
impl Item {
    pub const ALL: [Item; 9] = [Item::Sync, Item::Walk, Item::New, Item::Project, Item::Report, Item::Save, Item::Own, Item::Logistics, Item::Usage];
    /// As it is kept in the settings: the same names as for hiding them.
    pub fn name(self) -> &'static str { match self { Item::Sync => "Sync", Item::Walk => "GalleryWalk", Item::New => "Continue with New", Item::Project => "New project", Item::Report => "Progress report", Item::Save => "Save point", Item::Own => "My overlay buttons", Item::Logistics => "Logistics", Item::Usage => "Usage" } }
    /// All of the button, for `View::rect_of`.
    pub fn id(self) -> Id { Id("bar item", self as u32) }
    fn is_in(self, s: &Shown) -> bool { match self { Item::Sync => s.sync, Item::Walk => s.walk, Item::New => s.new, Item::Project => s.project, Item::Report => s.report, Item::Save => s.save, Item::Own => s.own, Item::Logistics => s.logistics, Item::Usage => s.usage } }
}
/// A place between the buttons: before one of them, or with None at the end of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap { pub row: Row, pub before: Option<Item> }

/// Which buttons are in which row, from left to right. Hidden ones keep their place, too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order { left: Vec<Item>, middle: Vec<Item>, right: Vec<Item> }
impl Default for Order { fn default() -> Self { use Item::*; Order { left: vec![Sync], middle: vec![Walk, New, Project, Report, Save, Own], right: vec![Logistics, Usage] } } }
impl Order {
    /// Between two rows in the kept list.
    const NEXT: &'static str = "|";
    /// From the names as they are kept. What is unknown or there twice is skipped, and a button that is not named, as one of a newer version, comes after the one it follows at first.
    pub fn of(names: &[String]) -> Order {
        if names.is_empty() { return Order::default(); }
        let (mut o, mut at) = (Order { left: vec![], middle: vec![], right: vec![] }, 0);
        for name in names {
            if name == Self::NEXT { at += 1; continue; }
            let Some(item) = Item::ALL.into_iter().find(|i| i.name() == name).filter(|i| !o.has(*i)) else { continue };
            o.row_mut([Row::Left, Row::Middle, Row::Right][at.min(2)]).push(item);
        }
        let first = Order::default();
        for row in [Row::Left, Row::Middle, Row::Right] {
            for (i, item) in first.row(row).iter().enumerate() {
                if o.has(*item) { continue; }
                let after = i.checked_sub(1).map(|i| first.row(row)[i]);
                let (to, at) = after.and_then(|a| { let r = o.row_of(a); o.row(r).iter().position(|x| *x == a).map(|at| (r, at + 1)) }).unwrap_or((row, 0));
                o.row_mut(to).insert(at, *item);
            }
        }
        o
    }
    /// The names to keep; none for the order it has at first, so that a newer version can still change that one.
    pub fn names(&self) -> Vec<String> {
        if *self == Order::default() { return vec![]; }
        let names = |all: &[Item]| all.iter().map(|i| i.name().to_string()).collect::<Vec<_>>();
        [names(&self.left), names(&self.middle), names(&self.right)].join(&Self::NEXT.to_string())
    }
    pub fn row(&self, row: Row) -> &[Item] { match row { Row::Left => &self.left, Row::Middle => &self.middle, Row::Right => &self.right } }
    fn row_mut(&mut self, row: Row) -> &mut Vec<Item> { match row { Row::Left => &mut self.left, Row::Middle => &mut self.middle, Row::Right => &mut self.right } }
    fn has(&self, item: Item) -> bool { [&self.left, &self.middle, &self.right].into_iter().any(|r| r.contains(&item)) }
    pub fn row_of(&self, item: Item) -> Row { [Row::Left, Row::Middle, Row::Right].into_iter().find(|r| self.row(*r).contains(&item)).unwrap_or(Row::Left) }
    /// The same with one button at another place.
    pub fn moved(&self, item: Item, to: Gap) -> Order {
        if to.before == Some(item) { return self.clone(); }
        let mut o = self.clone();
        for row in [Row::Left, Row::Middle, Row::Right] { o.row_mut(row).retain(|i| *i != item); }
        let row = o.row_mut(to.row);
        let at = to.before.and_then(|b| row.iter().position(|i| *i == b)).unwrap_or(row.len());
        row.insert(at, item);
        o
    }
}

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
    pub order: Order,
    /// The button that is being dragged, and where it would go now.
    pub drag: Option<(Item, Option<Gap>)>,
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
/// The button of a menu; None for the three dots.
fn item_of(m: Menu) -> Option<Item> { Some(match m { Menu::Logistics => Item::Logistics, Menu::Usage => Item::Usage, Menu::Walk => Item::Walk, Menu::New => Item::New, Menu::Project => Item::Project, Menu::Report => Item::Report, Menu::Saves => Item::Save, Menu::Mine => Item::Own, Menu::Sync => Item::Sync, Menu::Settings => return None }) }
/// The row a menu hangs under. With its own button hidden that is the left one, under the three dots.
pub fn row_of(m: Menu, shown: Shown, order: &Order) -> (Row, Id) {
    item_of(m).filter(|i| i.is_in(&shown)).map_or((Row::Left, anchor(Menu::Settings)), |i| (order.row_of(i), anchor(m)))
}

pub(crate) fn percent_text(percent: Option<i32>) -> String { percent.map_or("-".into(), |p| format!("~{p}%")) }

impl Bar {
    /// The buttons that show in a row.
    pub fn items(&self, row: Row) -> Vec<Item> { self.order.row(row).iter().copied().filter(|i| i.is_in(&self.shown)).collect() }
    /// One row. `is_tight`: without words, for where there is no room for them; of Logistics and usage only Logistics loses its word.
    pub fn row(&self, row: Row, is_tight: bool, theme: &Theme) -> El<BarAction> {
        let room = if row == Row::Middle { 8.0 } else { 6.0 };
        let mut all = vec![];
        // The line where a dragged button would go. It takes no room of its own, so nothing moves under the pointer.
        let mark = |l: f32| boxed(crate::el::room(0.0), Skin { back: BLUE, round: [1.5; 4], ..Skin::default() }).wide(3.0).margin(l, 0.0, -3.0 - l, 0.0).id("bar mark");
        let to = self.drag.and_then(|d| d.1).filter(|g| g.row == row);
        for item in self.items(row) {
            let gap = if all.is_empty() { 0.0 } else { room };
            if to.is_some_and(|g| g.before == Some(item)) { all.push(mark(if gap > 0.0 { (gap - 3.0) / 2.0 } else { 0.0 })); }
            // The one that is dragged stays where it was, but faint, until it is let go.
            let theme = if self.drag.is_some_and(|d| d.0 == item) { Theme { text: theme.dim, line: BLUE, ..*theme } } else { *theme };
            all.push(self.item(item, is_tight, &theme).margin(gap, 0.0, 0.0, 0.0).id(item.id()));
        }
        let is_empty = all.is_empty();
        // A row without buttons is out of sight: while one is dragged there is a place for it.
        if is_empty && self.drag.is_some() && row != Row::Left { all.push(boxed(crate::el::room(0.0), Skin { back: NEARLY_CLEAR, line: if to.is_some() { BLUE } else { theme.line }, edge: Edges::all(1.0), round: [7.0; 4], ..Skin::default() }).wide(64.0).high(26.0).id("bar empty")); }
        else if to.is_some_and(|g| g.before.is_none()) { all.push(mark(if row == Row::Left && !is_empty { (room - 3.0) / 2.0 } else if is_empty { 0.0 } else { -3.0 })); }
        if row == Row::Left { all.push(self.dots(is_tight, theme).margin(if is_empty { 0.0 } else { room }, 0.0, 0.0, 0.0)); }
        crate::el::row(all)
    }

    /// One button, with its arrow.
    fn item(&self, item: Item, is_tight: bool, theme: &Theme) -> El<BarAction> {
        let is = |m| self.open == Some(m);
        let words = |says: &str, name: &str| if is_tight || says.is_empty() && self.is_icons { String::new() } else if says.is_empty() { name.to_string() } else { says.to_string() };
        // A button without its name tells it when it is pointed at.
        let named = |name: &str, tip: String| if !self.is_icons { tip } else if tip.is_empty() { name.to_string() } else { format!("{name}. {tip}") };
        let t = theme.text;
        let first = if self.shot.app == App::Claude { "Open a Code chat first" } else { "Open a chat first" };
        let here = self.here.as_ref();
        let mut all = vec![];
        let mut add = |gap: f32, e: El<BarAction>, id: Id, tip: String, action: BarAction| all.push(e.margin(gap, 0.0, 0.0, 0.0).id(id).tip(tip).on(action));
        match item {
            Item::Sync => {
                let tip = if self.has_link { "Get the newest version of this project from GitHub" } else if self.has_new { "The latest version of the overlay is ready. Click to update" } else { "Get the latest version of the overlay" };
                add(0.0, main_part(dotted(icon(Icon::Arrows, t), self.has_new), &words(&self.says.sync, ""), theme), anchor(Menu::Sync), tip.into(), BarAction::StartSync);
                add(0.0, arrow_part(theme, is(Menu::Sync)), "bar sync arrow".into(), String::new(), BarAction::Turn(Menu::Sync));
            }
            Item::Walk => {
                add(0.0, main_part(icon(Icon::Frames, t), &words(&self.says.walk, "GalleryWalk"), theme), anchor(Menu::Walk), format!("GalleryWalk: {} ideas. {}", self.ideas, match here { Some(c) if c.can_take_prompts => format!("Sends to: {}", c.title), None if self.shot.app == App::Claude => "Sends to the project on screen".into(), _ => "Opens a new chat".into() }), BarAction::StartWalk);
                add(0.0, arrow_part(theme, is(Menu::Walk)), "bar walk arrow".into(), String::new(), BarAction::Turn(Menu::Walk));
            }
            Item::New => {
                add(0.0, main_part(icon(Icon::Baton, t), &words(&self.says.new, "Continue with New"), theme), anchor(Menu::New), named("Continue with New", here.map_or(first.into(), |c| format!("Continue \"{}\" in a new chat", c.title))), BarAction::StartNew);
                add(0.0, arrow_part(theme, is(Menu::New)), "bar new arrow".into(), String::new(), BarAction::Turn(Menu::New));
            }
            Item::Project => {
                add(0.0, main_part(icon(Icon::Folder, t), &words(&self.says.project, "New project"), theme), anchor(Menu::Project), "Start a new project, with its work sorted from day one".into(), BarAction::StartProject);
                add(0.0, arrow_part(theme, is(Menu::Project)), "bar project arrow".into(), String::new(), BarAction::Turn(Menu::Project));
            }
            Item::Report => {
                let tip = here.map_or_else(|| named("Progress", "Open a Code chat or a project first".into()), |c| format!("Ask for a progress report. Sends to: {}{}", c.title, if self.asks.is_empty() { String::new() } else { format!(". Also asks by itself, {}", self.asks) }));
                add(0.0, main_part(dot(icon(Icon::Report, t), (!self.asks.is_empty()).then_some(BLUE)), &words(&self.says.report, "Progress"), theme), anchor(Menu::Report), tip, BarAction::StartReport);
                add(0.0, arrow_part(theme, is(Menu::Report)), "bar report arrow".into(), String::new(), BarAction::Turn(Menu::Report));
            }
            Item::Save => {
                let tip = if here.is_none() { first.into() } else if is_tight && !self.says.save.is_empty() { self.says.save.clone() } else { "Save a copy of this project".into() };
                add(0.0, main_part(icon(Icon::Disk, t), &words(&self.says.save, "Save point"), theme), anchor(Menu::Saves), named("Save point", tip), BarAction::StartSave);
                add(0.0, arrow_part(theme, is(Menu::Saves)), "bar save arrow".into(), String::new(), BarAction::Turn(Menu::Saves));
            }
            Item::Own => {
                for (i, (name, glyph)) in self.own.iter().take(2).enumerate() {
                    add(if i > 0 { 8.0 } else { 0.0 }, whole(sign(glyph, t, 14.0), &words(if glyph.is_empty() { name } else { "" }, name), theme, false), ("bar own", i).into(), match here { Some(c) => format!("{name}. Sends to: {}", c.title), None if self.shot.app == App::Claude => format!("{name}. Sends to the project on screen"), None => name.clone() }, BarAction::PressOwn(i));
                }
                add(if self.own.is_empty() { 0.0 } else { 8.0 }, whole(icon(Icon::Plus, t), &words(&self.says.own, ""), theme, is(Menu::Mine)), anchor(Menu::Mine), if is(Menu::Mine) { String::new() } else { "My overlay buttons and keys".into() }, BarAction::Turn(Menu::Mine));
            }
            Item::Logistics => {
                let shared = self.shot.files.iter().filter(|f| f.chats.len() > 1).count();
                let tip = |m, tip: String| if is(m) { String::new() } else { tip };
                add(0.0, logistics_pill(shared, theme, is(Menu::Logistics), is_tight || self.is_icons), anchor(Menu::Logistics), tip(Menu::Logistics, named("Logistics", match shared { 0 => "Files your chats made".into(), 1 => "1 file changed by more than one chat".into(), n => format!("{n} files changed by more than one chat") })), BarAction::Turn(Menu::Logistics));
            }
            Item::Usage => {
                let tip = |m, tip: String| if is(m) { String::new() } else { tip };
                let top = if self.shot.waiting() > 0 { self.shot.chats.iter().find(|c| c.is_waiting) } else { self.shot.open() };
                add(0.0, pill(&self.shot, theme, is(Menu::Usage), self.is_icons), anchor(Menu::Usage), tip(Menu::Usage, named("Usage", usage_tip(&self.shot, top.map_or("", |c| &c.title), self.is_icons))), BarAction::Turn(Menu::Usage));
            }
        }
        crate::el::row(all)
    }
    /// What goes along with the pointer while a button is dragged.
    pub fn ghost(&self, item: Item, is_tight: bool, theme: &Theme) -> El<BarAction> { boxed(self.item(item, is_tight, theme), Skin { back: theme.back, round: [7.0; 4], ..Skin::default() }) }
    /// The three dots, which can't be hidden or dragged: without them nothing could be brought back.
    fn dots(&self, is_tight: bool, theme: &Theme) -> El<BarAction> {
        let is_open = self.open == Some(Menu::Settings);
        let says = self.dots_say();
        let tip = if is_open { "" } else if is_tight && !says.is_empty() { says } else { "Overlay settings" };
        whole(dotted(three_dots(theme.text), self.has_new && !self.shown.sync), if is_tight { "" } else { says }, theme, is_open).id(anchor(Menu::Settings)).tip(tip).on(BarAction::Turn(Menu::Settings))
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
