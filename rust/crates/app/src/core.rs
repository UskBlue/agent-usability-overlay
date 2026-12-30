//! What the overlay does. Everything here runs on one thread; slow work goes to others, which send back what to do next.
use crate::{outside::*, sheet::*, talk::{self, Talk}, together::Together};
use overlay_actions::{self as actions, ask, courier::{Kind, Wait}, gallery, keys::Action, menu::Page, picks::{self, Got, Walks}, quiet::{self, Kept, Quiet}, reports::{self, Schedule, Schedules, Waits, Wish}, todo, SavePoint, DIDNT_WORK};
use overlay_claude::walks::{Ask, Found};
use overlay_menus::{self as menus, Effect, Facts, MenuState};
use overlay_model::{time::{self, Ms}, App, Chat, Provider, Snapshot, Trouble};
use overlay_net::{self as net, fire::{self, Fired, Token}};
use overlay_platform::{self as platform, Anchor, By, Desk, Edge, Event, MenuId, Mouse, Part, Pixels, Place, Shape, Size, Taken, TimerId, Waker};
use overlay_setup::life::{Doing, Restart};
use overlay_sync::{self as sync, GitSync};
use overlay_titlebar::{chat::{Asked, MOST_TYPED}, project::{Made, NewProject, PROJECTS_PAGE}, Look, Recent, TargetApp};
use overlay_ui::{self as ui, BarAction, Clock, Gap, Input, Item, ListAction, Lists, Menu, Order, Row, Shown, Text, Theme};
use std::{collections::HashMap, panic::{catch_unwind, AssertUnwindSafe}, path::{Path, PathBuf}, sync::{mpsc, Arc}, thread, time::Duration};

type News = Box<dyn FnOnce(&mut Core, &mut dyn Desk) + Send>;
type Later = Box<dyn FnOnce(&mut Core, &mut dyn Desk)>;

/// Sends something to do from another thread.
#[derive(Clone)]
pub struct Post { to: mpsc::Sender<News>, waker: Waker }
impl Post {
    pub(crate) fn send(&self, act: impl FnOnce(&mut Core, &mut dyn Desk) + Send + 'static) { if self.to.send(Box::new(act)).is_ok() { self.waker.wake(); } }
}

/// Picks for a project's main chat are tried again this often, in ms, for half an hour. Then they stay in the menu.
const TRY_AGAIN: u64 = 2000;
const MOST_TRIES: u32 = 900;
const MOST_FAILS: u32 = 3;
/// What they can wait for: another page is open, the box has something in it, or a second chat shows.
const WAITS_FOR: [&str; 3] = ["Open the project's chat", "Empty the chat box", "Close the other chat"];
const PASTE: &str = "Paste your picks";
#[derive(Clone, Copy)]
struct Tries { turn: u32, left: u32, fails: u32, /** Sent quietly already, which did not go: from here on they are only typed. */ is_quiet_over: bool }

/// The buttons that say how it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Says { Walk, New, Save, Own, Sync, Project, Report }

const MENUS: [Menu; 10] = [Menu::Logistics, Menu::Usage, Menu::Walk, Menu::New, Menu::Saves, Menu::Mine, Menu::Sync, Menu::Settings, Menu::Project, Menu::Report];
/// The menu of the right mouse button.
const CONTEXT: MenuId = 10;
/// A menu that was dragged off its button has its menu's number and this.
const TORN: MenuId = 16;
/// So far the pointer goes, in pixels at 100%, before a menu comes along.
const PULL: f32 = 8.0;
/// So far above or below the title bar, in pixels at 100%, a dragged button can be let go to leave it where it was.
const FAR: f32 = 40.0;
const REFRESH: TimerId = 0;
const DRAW: TimerId = 1;
/// Those from here on are used once.
const FIRST_LATER: TimerId = 100;
const TWO_CLICKS: u32 = 500;
const NO_CHAT_OR_PROJECT: &str = "Open a chat or a project";
/// So many letters are written in the box of a project's chat at most.
const MOST_LINE: usize = 8000;

/// A project that is being linked, for sending to it without typing. What was copied for it stays here until both are there.
struct Setup { project: String, name: String, task: Option<String>, token: Option<Token>, is_asked: bool, at: Ms }
/// What is copied is looked at for no longer than this.
const SETUP_FOR: Ms = 30 * time::MINUTE;

/// How words got to a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way { /** Through its scheduled task. */ Quiet, /** The same, but no answer came: they may be there. */ Unsure, /** Typed in its chat, or not. */ Typed(Asked), /** Nothing was linked, and typing was not wanted. */ None }
struct Reached { way: Way, /** Its id, or "". */ project: String, /** Claude no longer takes the token. */ is_refused: bool }
/// The ways to a project's main chat, for a thread of its own: quietly when it was linked, else by typing.
struct Road { links: Vec<quiet::Link>, vault: Vault, fire: Fire, ask: AskProject, here: ProjectHere }
impl Road {
    /// `whole` goes quietly, `line` is typed. With `only`, it goes to that project, also when it is not on screen. Words that may have arrived are not sent again another way.
    fn send(&self, window: Option<u64>, whole: &str, line: Option<&str>, only: Option<&str>) -> Reached {
        let project = only.map(String::from).or_else(|| window.and_then(|w| (self.here)(w)));
        let mut is_refused = false;
        if let Some(l) = project.as_ref().and_then(|p| self.links.iter().find(|l| l.project == *p)) {
            match (self.vault.open)(&l.sealed).and_then(|b| Token::from_bare(&b)).map_or(Fired::Refused, |t| (self.fire)(&l.task, &t, whole)) {
                Fired::Sent => return Reached { way: Way::Quiet, project: l.project.clone(), is_refused },
                Fired::Unsure => return Reached { way: Way::Unsure, project: l.project.clone(), is_refused },
                Fired::Refused => is_refused = true,
                Fired::NotNow => {}
            }
        }
        let (Some(line), Some(window)) = (line, window) else { return Reached { way: Way::None, project: project.unwrap_or_default(), is_refused } };
        // Not to another project, should the person have gone there meanwhile.
        let (asked, id) = (self.ask)(window, line, project.as_deref());
        Reached { way: Way::Typed(asked), project: id, is_refused }
    }
}

/// All that is read of the overlay's app.
struct Side {
    app: App, ask_reader: mpsc::Sender<()>, is_reading: bool, read_at: Ms,
    shot: Snapshot, recent: Recent, last_open: String, names: Option<Vec<String>>, caps: actions::Caps, lists: Lists,
}
impl Side {
    fn new(app: App, mut reader: Box<dyn Provider>, pcs: Option<(Arc<net::Pcs>, Arc<net::Link>)>, caps: actions::Caps, back: Post) -> Side {
        let (ask_reader, asked) = mpsc::channel::<()>();
        // The reader keeps what it has read, so it stays on one thread.
        thread::spawn(move || while asked.recv().is_ok() {
            let read = catch_unwind(AssertUnwindSafe(|| {
                let others = pcs.as_ref().map_or(vec![], |(pcs, link)| { let now = time::now(); net::merge(&[link.others(now), pcs.others(now)].concat()) });
                let shot = reader.read(&others);
                if let Some((pcs, link)) = &pcs { let list: Arc<str> = net::answer(&shot).into(); link.set_answer(list.clone()); pcs.set_answer(list); }
                shot
            }));
            back.send(move |c, d| c.has_read(read.ok(), d)); // One that failed is tried again in a few seconds.
        });
        let mut shot = Snapshot::default();
        (shot.app, shot.is_reading) = (app, true);
        Side { app, ask_reader, is_reading: false, read_at: 0, shot, recent: Recent::default(), last_open: String::new(), names: None, caps, lists: Lists::default() }
    }
    fn ask(&mut self) {
        if self.is_reading { return; }
        self.read_at = time::now();
        self.is_reading = self.ask_reader.send(()).is_ok();
    }
    /// Which chat is on screen.
    fn show(&mut self) { self.last_open = self.shot.show(self.names.as_deref(), &self.last_open); }
    /// Which chats are at their max. Told to the app's side, which stops them.
    fn look_caps(&mut self) {
        self.caps.look(&self.shot, time::now());
        (self.lists.caps, self.lists.stops) = (self.caps.all.clone(), self.caps.stops.clone());
    }
    fn is_at_max(&self, chat: &str) -> bool { let now = time::now(); self.caps.stops.iter().any(|s| s.until > now && (s.chat == chat || s.helpers.iter().any(|h| h == chat))) }
}

/// A button of the title bar that the person holds, and where. Once it `is_moving`, letting go puts it in the gap `to`.
struct Carry { item: Item, part: Part, from: (i32, i32), is_moving: bool, to: Option<Gap>, ghost: Pixels }

pub struct Core {
    side: Side, talk: Box<dyn Talk>, together: Together, plugin: Arc<dyn Fn(bool) -> Result<(), Trouble> + Send + Sync>,
    paths: Arc<actions::Paths>, post: Post, inbox: mpsc::Receiver<News>,
    open: Box<dyn Fn(&Page) -> bool>, title: Box<dyn Fn(u64) -> String>, is_in_front: Box<dyn Fn(Option<u64>) -> bool>, is_shift: Box<dyn Fn() -> bool>, watch: Box<dyn Fn(Watching)>,
    download: Download, published: Read<String>, update: Read<bool>, can_update: bool, bad_version: u32, hand_over: Box<dyn Fn() -> Option<&'static str>>, stands: Box<dyn Fn()>,
    pcs: Option<(Arc<net::Pcs>, Arc<net::Link>)>, is_updated: bool, tries: bool,

    window: Option<u64>,
    choices: actions::Choices, state: MenuState, sync: Arc<GitSync>,
    /** What earlier walks took, and for which chat and when that was read. */ walked: Found, walked_for: (Option<PathBuf>, Ms), read_walked: Arc<dyn Fn(Option<PathBuf>) -> Found + Send + Sync>,
    walks: Walks, /** Picks that no chat took yet: the walk they are from, and the words. */ waiting: Option<(picks::Walk, String)>, /** Goes up with each press, so that only the last one is still tried. */ picks_turn: u32, schedules: Schedules, todos: todo::Lists,
    says: ui::Says, turns: [u32; 7], is_sending: bool, is_quitting: bool, is_alone: bool, make_project: MakeProject, ask_project: AskProject, project_here: ProjectHere, fire: Fire, vault: Vault, quiet: Quiet, setup: Option<Setup>, is_replaced: bool, has_new: bool, wants_pcs: bool,

    text: Text, theme: Theme, scale: f32, strips: [Strip; 3], is_bar_old: bool, /** A button that is held, and maybe dragged. */ carry: Option<Carry>,
    torn: Vec<Sheet>, /** Where a menu is held to drag it. */ grab: Option<(MenuId, i32, i32)>,
    sheet: Option<Sheet>, context: Option<Anchor>, usage_view: Option<Drawn<ListAction>>, hover: Option<Place>, tip: Option<(String, i32)>, cursor: ui::Cursor,
    clicked_at: u32, last_down: Option<(u32, i32, i32)>,
    later: HashMap<TimerId, Later>, next_later: TimerId,
}

fn row_part(row: Row) -> Part { match row { Row::Right => Part::Right, Row::Middle => Part::Middle, Row::Left => Part::Left } }
fn index(part: Part) -> usize { match part { Part::Right => 0, Part::Middle => 1, Part::Left => 2 } }
fn id_of(menu: Menu) -> MenuId { menu as MenuId }

struct DeskHost<'a>(&'a mut dyn Desk);
impl ui::Host for DeskHost<'_> {
    fn copy(&mut self, words: &str) -> bool { self.0.copy(words).is_ok() }
    fn paste(&mut self) -> Option<String> { self.0.paste() }
}

impl Core {
    pub fn new(o: Outside, waker: Waker) -> Core {
        let (to, inbox) = mpsc::channel();
        let post = Post { to, waker };
        let looked = post.clone();
        let watch = (o.watch)(Box::new(move |look| looked.send(|c, d| c.looked(look, d))));
        let paths = Arc::new(o.paths.of(o.app));
        let (choices, quiet) = (actions::Choices::new(&paths.choices()), Quiet::new(&paths));
        let mut big = paths.system.clone();
        big.push(paths.home.clone());
        let sync = Arc::new(GitSync::new(paths.sync(), sync::Places { big, saves: paths.saves.clone() }));
        let app = o.app;
        o.together.join(app, post.clone());
        Core {
            side: Side::new(app, o.reader, o.pcs.clone(), actions::Caps::new(&paths, app), post.clone()), talk: talk::of(app, &paths), together: o.together, plugin: o.plugin, torn: vec![], grab: None, walked: Found::default(), walked_for: (None, 0), read_walked: o.walked, walks: Walks::new(&paths.walks()), waiting: None, picks_turn: 0, schedules: Schedules::new(&paths, time::now()), todos: todo::Lists::new(&paths, time::now()), post, inbox, open: o.open, title: o.title, is_in_front: o.is_in_front, is_shift: o.is_shift, watch, download: o.download, published: o.published, update: o.update,
            can_update: o.can_update, bad_version: o.bad_version, hand_over: o.hand_over, stands: o.stands, pcs: o.pcs, is_updated: o.is_updated, tries: o.tries,
            window: None,
            state: MenuState { choices: to_menus(&choices), ..Default::default() }, choices, sync, paths,
            says: ui::Says::default(), turns: [0; 7], is_sending: false, is_quitting: false, is_alone: false, make_project: o.make_project, ask_project: o.ask_project, project_here: o.project_here, fire: o.fire, vault: o.vault, quiet, setup: None, is_replaced: false, has_new: false, wants_pcs: false,
            text: Text::new(), theme: Theme::DARK, scale: 1.0, strips: std::array::from_fn(|_| Strip::new(1.0)), is_bar_old: true, carry: None,
            sheet: None, context: None, usage_view: None, hover: None, tip: None, cursor: ui::Cursor::Arrow, clicked_at: 0, last_down: None, later: HashMap::new(), next_later: FIRST_LATER,
        }
    }

    pub fn on(&mut self, event: Event, desk: &mut dyn Desk) {
        match event {
            Event::Start => self.start(desk),
            Event::Scale(_) => self.rescale(desk),
            Event::Shown(is_shown) => if is_shown { // The timer may still be the slow one of a hidden overlay.
                let left = 4000 - (time::now() - self.side.read_at);
                if left <= 0 { self.refresh(desk); } else { desk.set_timer(REFRESH, Duration::from_millis(left.min(4000) as u64)); }
            } else { self.text.rest(); },
            Event::Window(id) => { self.window = id; if id.is_some() { self.set_alone(false); } (self.watch)(Watching::At(self.side.app, id)); self.check_open(); }
            Event::LookSoon => { (self.watch)(Watching::Soon); self.check_open(); }
            Event::Shape { .. } => {}
            Event::Mouse { on, what } => self.mouse(on, what, desk),
            Event::Key { menu, key, held } => if let Some(input) = key_input(key, held) { self.type_in(menu, input, desk); },
            Event::Text { menu, text } => self.type_in(menu, Input::Text(text), desk),
            Event::MenuOpening { menu, most, is_quick } => self.opening(menu, most, is_quick, desk),
            Event::TornLeft { menu } => self.type_in(menu, Input::Unfocus, desk),
            Event::MenuClosed { menu } => if menu < TORN && self.sheet_id() == Some(menu) { self.closed(desk); },
            Event::Shortcut(n) => self.press(n, desk),
            Event::ShortcutsRefused { taken, typing } => {
                let keys = &mut self.state.choices.keys;
                (keys.taken, keys.typing) = (std::array::from_fn(|i| taken.contains(&i)), std::array::from_fn(|i| typing.contains(&i)));
                if self.is_drawing(Menu::Mine) { self.redraw_menus(); }
            }
            Event::Copied => self.copied(desk),
            Event::Timer(REFRESH) => self.refresh(desk),
            Event::Timer(DRAW) => {}
            Event::Timer(id) => if let Some(act) = self.later.remove(&id) { act(self, desk); },
            Event::Woken => while let Ok(act) = self.inbox.try_recv() { act(self, desk); },
            // The program closes with the last app, once no file can be left half written. Until then this overlay waits for its app, out of sight.
            Event::AppEnded => { self.set_alone(true); if self.together.are_all_alone() && !self.all_doing().is_busy() { self.end_all(desk); } }
            Event::AppBack => self.set_alone(false),
        }
        self.show(desk);
    }

    fn start(&mut self, desk: &mut dyn Desk) {
        self.theme = Theme::of(!desk.is_dark());
        self.rescale(desk);
        self.set_shortcuts(desk);
        if let Some((pcs, link)) = &self.pcs { link.start(); pcs.start(); }
        if self.is_updated { self.say(Says::Sync, "Updated", true, desk); }
        self.watch_picks(desk);
        self.refresh(desk);
        self.after(8_000, desk, |c, d| c.look_for_new(true, 0, d));
        self.after(20_000, desk, |c, _| if c.together.is_first(c.side.app) { (c.stands)() });
        self.each_hour(desk);
        if self.tries { self.after(3_000, desk, |c, d| c.try_menu(0, d)); }
    }
    fn each_hour(&mut self, desk: &mut dyn Desk) { self.after(3_600_000, desk, |c, d| { c.watch_picks(d); c.look_for_new(false, 0, d); c.each_hour(d); }); }

    fn after(&mut self, ms: u64, desk: &mut dyn Desk, act: impl FnOnce(&mut Core, &mut dyn Desk) + 'static) {
        let id = self.next_later;
        self.next_later = id.checked_add(1).unwrap_or(FIRST_LATER);
        self.later.insert(id, Box::new(act));
        desk.set_timer(id, Duration::from_millis(ms));
    }

    /// Does something slow beside the buttons, then goes on with how it went.
    fn work<T: Send + 'static>(&self, act: impl FnOnce() -> Result<T, Trouble> + Send + 'static, then: impl FnOnce(&mut Core, &mut dyn Desk, Result<T, Trouble>) + Send + 'static) {
        let post = self.post.clone();
        thread::spawn(move || {
            let done = catch_unwind(AssertUnwindSafe(act)).unwrap_or_else(|_| Err(Trouble::new(DIDNT_WORK)));
            post.send(move |c, d| then(c, d, done));
        });
    }

    // ---- What is read ----

    fn is_shared(&self) -> bool { self.pcs.as_ref().is_some_and(|(pcs, link)| net::menu::is_shared(Some(link), Some(pcs))) }

    fn set_alone(&mut self, is: bool) { self.is_alone = is; self.together.set_alone(self.side.app, is); }
    /// Keeps what the person chose, for the overlays of the other apps too.
    fn keep_choices(&mut self) {
        from_menus(&self.state.choices, &mut self.choices);
        self.choices.save();
        self.is_bar_old = true;
        self.together.set_choices(self.choices.clone());
        self.together.tell(self.side.app, |c, d| c.take_choices(d));
    }
    /// Something was chosen in the overlay of another app. What is being typed here goes first.
    fn take_choices(&mut self, desk: &mut dyn Desk) {
        if self.state.typing.is_some() { self.after(1000, desk, |c, d| c.take_choices(d)); return; }
        let Some(new) = self.together.choices() else { return };
        self.state.take_choices(to_menus(&new));
        self.choices = new;
        self.is_bar_old = true;
        self.set_shortcuts(desk);
        self.redraw_menus();
    }

    /// So many seconds between two reads. Nobody sees the chats while the overlay is hidden: half a minute is enough then, unless another PC may be showing them. A chat with a max works on while hidden, too.
    fn pace(&self, is_seen: bool) -> u64 { if is_seen || self.is_shared() { 4 } else if !self.side.caps.all.is_empty() { 10 } else { 30 } }
    fn refresh(&mut self, desk: &mut dyn Desk) {
        self.side.ask();
        desk.set_timer(REFRESH, Duration::from_secs(self.pace(desk.is_shown() || !self.torn.is_empty())));
    }
    fn has_read(&mut self, shot: Option<Snapshot>, desk: &mut dyn Desk) {
        self.side.is_reading = false;
        let Some(shot) = shot else { return };
        self.side.shot = shot;
        if !self.talk.has_links() { for c in &mut self.side.shot.chats { c.app_id = None; } }
        self.side.look_caps();
        let can_ask = self.talk.caps().report;
        let has_news = can_ask && self.todos.look(&self.side.shot);
        if can_ask { let todos = &self.todos; self.schedules.look(&self.side.shot, |c| todos.is_up_to_date(&c.id, c.last_at), time::now()); }
        let theme = Theme::of(!desk.is_dark());
        if theme != self.theme { self.theme = theme; }
        self.find_open();
        // The answer shows up in the list the person is looking at.
        if has_news && self.state.is_on_todo && self.is_drawing(Menu::Report) { self.redraw_menus(); } else { self.redraw_torn_menus(); }
        if can_ask { self.ask_by_schedule(desk); }
    }
    fn looked(&mut self, look: Look, desk: &mut dyn Desk) {
        // One of a window that is no longer there.
        if self.window.is_none_or(|w| w as i64 != look.window as i64) { return; }
        desk.set_taken(Taken { spans: look.taken.iter().map(|s| platform::Span::new(s.l, s.r)).collect(), wide: look.wide, middle: None });
        self.side.recent.take(look, time::now() as u64);
        self.find_open();
        self.redraw_torn_menus();
    }
    /// Which chat is on screen. The other menus stay as they are. Those that were torn off follow the chat, but only once it is known which one it is: see `redraw_torn_menus`.
    fn find_open(&mut self) {
        // While the app is hidden, the chat stays the one that was open last.
        if let Some(w) = self.window { self.side.names = self.side.recent.names(TargetApp::of(self.side.app), &(self.title)(w), time::now() as u64).map(<[String]>::to_vec); }
        self.side.show();
        self.is_bar_old = true;
        if self.is_open(Menu::Usage) { self.redraw_sheet(); }
        self.redraw_torn();
    }
    /// Before anything is done with the open chat: another one may have been opened since the last look at the title bar. Then it is none, until the next look.
    fn check_open(&mut self) {
        let Some(w) = self.window else { return };
        let names = self.side.recent.names(TargetApp::of(self.side.app), &(self.title)(w), time::now() as u64);
        if names != self.side.names.as_deref() { self.find_open(); }
    }
    /// The chat on screen in the app. None is better than a guess, as words are sent to it.
    fn here(&self) -> Option<&Chat> { self.side.shot.chats.iter().find(|c| c.is_open && c.pc.is_none()) }
    fn folder(&self) -> Option<String> { self.here().and_then(|c| c.folder.clone()).filter(|f| !f.is_empty()) }

    // ---- Drawing ----

    fn caps(&self) -> menus::Caps { self.talk.caps() }
    fn shown(&self) -> Shown {
        let (caps, c) = (self.caps(), &self.state.choices);
        let is = |part: &str| caps.has(part) && c.shows(part);
        Shown { sync: is("Sync"), walk: is("GalleryWalk"), new: is("Continue with New"), project: is("New project"), report: is("Progress report"), save: is("Save point"), own: is("My overlay buttons"), logistics: is("Logistics"), usage: is("Usage") }
    }
    fn facts(&self) -> Facts {
        let folder = self.folder().unwrap_or_default();
        let is_near = |at: Ms| time::now() - at < 2 * time::MINUTE;
        Facts {
            app: self.side.app, caps: self.caps(), has_new: self.has_new, version: net::update::VERSION, local_now: actions::local::Local::now().0,
            guess: if self.is_drawing(Menu::Walk) { self.guess() } else { String::new() },
            has_picks: self.waiting.is_some(),
            here: self.here().map(|c| menus::Here { title: c.title.clone(), can_take_prompts: c.can_take_prompts, has_agents: !folder.is_empty() && ask::has(&folder, "AGENTS.md"), has_claude: !folder.is_empty() && (ask::has(&folder, "CLAUDE.md") || ask::has(&folder, ".claude/CLAUDE.md")), folder: folder.clone() }),
            past: if folder.is_empty() || !self.is_drawing(Menu::Walk) { vec![] } else { ask::past(&folder).into_iter().map(|i| menus::Idea { walk: i.walk, name: i.name, what: i.what, page: i.page, number: i.number.into(), mark: i.mark }).collect() },
            saves: if folder.is_empty() || !self.is_drawing(Menu::Saves) { vec![] } else { SavePoint::list(&self.paths, &folder).into_iter().map(|s| menus::SavePoint { file: s.file.to_string_lossy().into_owned(), label: s.label, local: s.at.0 }).collect() },
            asks: if self.is_drawing(Menu::Report) { self.asks() } else { vec![] },
            todo: self.here().and_then(|c| self.todos.of(&c.id)).map(|l| menus::Todo { chat: l.chat.clone(), is_coming: l.asked > 0, tasks: l.items.iter().map(|i| menus::Task { number: i.number, name: i.name.clone(), is_done: i.is_done }).collect() }),
            linked: self.quiet.all().iter().map(|l| menus::Linked { project: l.project.clone(), name: l.name.clone() }).collect(),
            linking: self.setup.as_ref().map(|s| menus::Linking { name: s.name.clone(), is_asked: s.is_asked, has_url: s.task.is_some(), has_token: s.token.is_some() }),
            link: self.sync.url_for(&folder), left_out: if folder.is_empty() { None } else { self.sync.left_out(&folder) },
            pcs: match &self.pcs {
                Some((pcs, link)) if self.is_drawing(Menu::Sync) => menus::Pcs {
                    name: pcs.name().into(), here: net::here(), code: pcs.code(), is_tailscale_on: link.is_on(), found: link.found(),
                    all: pcs.all().into_iter().map(|p| menus::Pc { id: p.id(), is_near: is_near(p.at), address: p.address, name: p.name }).collect(),
                },
                _ => menus::Pcs::default(),
            },
        }
    }
    /// Files and network cards are only looked at for the menu that shows them.
    fn is_drawing(&self, menu: Menu) -> bool { self.is_open(menu) || self.is_torn(menu) }

    fn rescale(&mut self, desk: &mut dyn Desk) {
        self.let_go(false, desk);
        self.scale = desk.scale() as f32;
        self.strips = std::array::from_fn(|_| Strip::new(self.scale));
        self.usage_view = None;
        self.is_bar_old = true;
        if let Some(id) = self.sheet_id() { desk.close_menu(id); }
        for i in 0..self.torn.len() {
            let Some(menu) = self.torn[i].menu else { continue };
            if let Body::Menu(d) = &mut self.torn[i].body { d.view.set_scale(&self.text, self.scale); continue; } // What is typed in it stays.
            let (mut d, tree) = (Drawn::new(self.scale), self.list_tree(menu));
            d.view.open(&self.text, tree, time::now(), false);
            self.torn[i].body = Body::List(d);
        }
    }

    fn bar(&self) -> ui::Bar {
        let c = &self.state.choices;
        ui::Bar {
            shot: self.side.shot.clone(), here: self.here().cloned(), shown: self.shown(), order: self.order(), drag: self.carry.as_ref().filter(|c| c.is_moving).map(|c| (c.item, c.to)), is_icons: c.is_icons, says: self.says.clone(), ideas: c.count.clone(), own: c.own.iter().take(2).map(|o| (o.name.clone(), o.icon.clone())).collect(),
            asks: self.here().and_then(|c| self.schedules.of(&c.id)).map_or(String::new(), |s| menus::every(s.every)), has_new: self.has_new, has_link: self.folder().is_some_and(|f| sync::Repo::parse(&self.sync.url_for(&f)).is_some()), open: self.sheet.as_ref().and_then(|s| s.menu),
        }
    }

    fn order(&self) -> Order { Order::of(&self.state.choices.order) }

    fn build_bar(&mut self, now: Ms) {
        self.is_bar_old = false;
        let bar = self.bar();
        let is_saying = [&bar.says.walk, &bar.says.new, &bar.says.project, &bar.says.report, &bar.says.save, &bar.says.own, &bar.says.sync].iter().any(|s| !s.is_empty());
        let silent = is_saying.then(|| ui::Bar { says: ui::Says::default(), ..bar.clone() });
        for row in [Row::Right, Row::Middle, Row::Left] {
            let (full, tight) = (bar.row(row, false, &self.theme), bar.row(row, true, &self.theme));
            // Any button can be in any row, so each can say something for a moment.
            let usual = silent.as_ref().map(|b| b.row(row, false, &self.theme)).filter(|u| *u != full).map(|u| { let mut v = ui::View::new(self.scale); v.set(&self.text, u, now); v.size().0 });
            self.strips[index(row_part(row))].set(&self.text, full, tight, usual, now);
        }
    }

    /// Draws what changed, and sets the clock for what moves.
    fn show(&mut self, desk: &mut dyn Desk) {
        let now = time::now();
        if self.is_bar_old { self.build_bar(now); }
        for part in Part::ALL {
            if let Some(face) = self.strips[index(part)].draw(&self.text, now) { desk.set_part(part, face); }
        }
        if let (Some(id), Some(sheet)) = (self.sheet_id(), &mut self.sheet) {
            if let Some(p) = sheet.draw(&self.text, now) { desk.show_menu(id, p); }
            if let Some(c) = sheet.caret() { desk.set_caret(id, platform::Rect::new(c.l, c.t, c.r, c.b)); }
            if let Some(at) = self.sheet.as_ref().and_then(|s| s.menu).and_then(|m| self.anchor(m, desk)) { desk.move_menu(id, at); }
        }
        for sheet in &mut self.torn {
            let Some(menu) = sheet.menu else { continue };
            if let Some(p) = sheet.draw(&self.text, now) { desk.show_menu(id_of(menu) + TORN, p); }
            if let Some(c) = sheet.caret() { desk.set_caret(id_of(menu) + TORN, platform::Rect::new(c.l, c.t, c.r, c.b)); }
        }
        let (tip, cursor) = match self.hover {
            _ if self.carry.as_ref().is_some_and(|c| c.is_moving) => (None, ui::Cursor::Hand),
            Some(Place::Menu(m)) if m >= TORN => self.torn.iter().find(|s| s.menu.map(id_of) == Some(m - TORN)).map_or((None, ui::Cursor::Arrow), |s| (s.tip(now), s.cursor())),
            Some(Place::Menu(m)) if self.sheet_id() == Some(m) => self.sheet.as_ref().map_or((None, ui::Cursor::Arrow), |s| (s.tip(now), s.cursor())),
            Some(Place::Part(part, shape)) => { let v = self.view(part, shape); (v.tip(now), v.cursor()) }
            _ => (None, ui::Cursor::Arrow),
        };
        let tip = tip.map(|t| (t.text, t.most as i32));
        if tip != self.tip {
            desk.set_tip(tip.as_ref().map(|(words, most)| { let (w, h, px) = ui::picture(&self.text, &ui::tip_box::<()>(words, *most as f32, &self.theme), self.scale); Pixels::new(w, h, px).unwrap_or_default() }));
            self.tip = tip;
        }
        if cursor != self.cursor {
            self.cursor = cursor;
            desk.set_cursor(match cursor { ui::Cursor::Arrow => platform::Cursor::Arrow, ui::Cursor::Hand => platform::Cursor::Hand, ui::Cursor::Beam => platform::Cursor::Text });
        }
        let doing = self.doing();
        self.together.set_doing(self.side.app, doing);
        desk.hold_log_off(doing.holds_up());
        let next = if desk.is_shown() { self.strips.iter().filter_map(|s| s.next(now)).chain(self.sheet.as_ref().and_then(|s| s.next(now))).min() } else { None };
        let next = next.into_iter().chain(self.torn.iter().filter_map(|s| s.next(now))).min();
        match next { Some(ms) => desk.set_timer(DRAW, Duration::from_millis(ms.max(1) as u64)), None => desk.stop_timer(DRAW) }
    }

    fn view(&self, part: Part, shape: Shape) -> &ui::View<BarAction> { let s = &self.strips[index(part)]; if shape == Shape::Tight { &s.tight.view } else { &s.full.view } }

    // ---- Menus ----

    fn sheet_id(&self) -> Option<MenuId> { self.sheet.as_ref().map(|s| s.menu.map_or(CONTEXT, id_of)) }
    fn is_open(&self, menu: Menu) -> bool { self.sheet.as_ref().is_some_and(|s| s.menu == Some(menu)) }

    /// The button a menu hangs under. None while there is no room for it.
    fn anchor(&self, menu: Menu, desk: &dyn Desk) -> Option<Anchor> {
        let (row, id) = ui::row_of(menu, self.shown(), &self.order());
        let part = row_part(row);
        let r = self.view(part, desk.shape(part)?).rect_of(id)?;
        Some(Anchor { part, button: platform::Rect::new(r.l, r.t, r.r, r.b), edge: if row == Row::Right { Edge::Right } else { Edge::Left } })
    }
    /// For tests on a real window: where a click opens this menu, in its part's own pixels. Buttons that also start something have an arrow right after them.
    #[doc(hidden)]
    pub fn button_of(&self, menu: Menu, desk: &dyn Desk) -> Option<(Part, i32, i32)> { self.anchor(menu, desk).map(|a| (a.part, if matches!(menu, Menu::Walk | Menu::New | Menu::Project | Menu::Report | Menu::Saves | Menu::Sync) { a.button.r + 12 } else { (a.button.l + a.button.r) / 2 }, (a.button.t + a.button.b) / 2)) }
    fn toggle(&mut self, menu: Menu, by: By, desk: &mut dyn Desk) {
        if self.close_torn(menu, desk) { return; }
        if let Some(at) = self.anchor(menu, desk) { desk.toggle_menu(id_of(menu), at, by); }
    }
    fn close(&mut self, menu: Menu, desk: &mut dyn Desk) { if self.is_open(menu) { desk.close_menu(id_of(menu)); } }

    fn list_tree(&self, menu: Menu) -> ui::El<ListAction> { let c = Clock::system(); if menu == Menu::Usage { ui::usage(&self.side.shot, &self.side.lists, &self.theme, &c) } else { ui::logistics(&self.side.shot, &self.side.lists, &self.theme, &c) } }

    // ---- Menus that were dragged off their buttons ----

    fn is_torn(&self, menu: Menu) -> bool { self.torn.iter().any(|s| s.menu == Some(menu)) }
    fn set_torn(&mut self, menu: Menu, is: bool) {
        match menu { Menu::Usage => self.side.lists.is_usage_torn = is, Menu::Logistics => self.side.lists.is_logistics_torn = is, _ => { self.state.torn.retain(|m| *m != menu); if is { self.state.torn.push(menu); } } }
    }
    /// Closes the one of this menu. False when there is none.
    fn close_torn(&mut self, menu: Menu, desk: &mut dyn Desk) -> bool {
        let Some(at) = self.torn.iter().position(|s| s.menu == Some(menu)) else { return false };
        let sheet = self.torn.remove(at);
        self.set_torn(menu, false);
        if self.hover == Some(Place::Menu(id_of(menu) + TORN)) { self.hover = None; }
        self.grab = None;
        desk.close_menu(id_of(menu) + TORN);
        let effects = self.finish(sheet);
        self.carry_out(effects, desk);
        true
    }
    /// Keeps what is being typed in them, without closing them.
    fn leave_torn(&mut self, desk: &mut dyn Desk) {
        let mut effects = vec![];
        for sheet in &mut self.torn { if let Body::Menu(d) = &mut sheet.body { for a in d.view.leave_field(&self.text) { effects.extend(self.state.act(a, &sheet.facts)); } } }
        self.carry_out(effects, desk);
    }
    fn redraw_torn(&mut self) {
        let now = time::now();
        for i in 0..self.torn.len() {
            let Some(menu) = self.torn[i].menu else { continue };
            let tree = self.list_tree(menu);
            if let Body::List(d) = &mut self.torn[i].body { d.view.set(&self.text, tree, now); }
        }
    }
    fn collect_ideas(&self) { if let Some(folder) = self.folder() { let _ = gallery::collect(&folder); } }
    /// The other menus are about the open chat, so they go along with it.
    fn redraw_torn_menus(&mut self) {
        if !self.torn.iter().any(|s| matches!(s.body, Body::Menu(_))) { return; }
        if self.is_torn(Menu::Walk) {
            self.collect_ideas();
            // It can stay for hours, while chats get longer and walks end.
            if self.walked_for.1 < time::now() - 5 * time::MINUTE || self.here().is_some_and(|c| c.saved_at != self.walked_for.0) { self.read_walks(); }
        }
        let (now, facts) = (time::now(), self.facts());
        // "Sure?" was asked about the chat before.
        if self.torn.iter().any(|s| matches!(s.body, Body::Menu(_)) && s.facts.folder() != facts.folder()) { self.state.asked = None; }
        for sheet in &mut self.torn {
            let (Some(menu), Body::Menu(d)) = (sheet.menu, &mut sheet.body) else { continue };
            d.view.set(&self.text, menus::draw(menu, &self.state, &facts, &self.theme), now);
            sheet.facts = facts.clone();
        }
    }
    /// Those that show something else than chats, wherever they are.
    fn redraw_menus(&mut self) { self.redraw_sheet(); self.redraw_torn_menus(); }
    /// The pointer moved while it holds a menu. True when the menu came along.
    fn pull(&mut self, x: i32, y: i32, desk: &mut dyn Desk) -> bool {
        let Some((id, from_x, from_y)) = self.grab else { return false };
        let (dx, dy) = (x - from_x, y - from_y);
        if id < TORN {
            if (dx.abs().max(dy.abs()) as f32) < PULL * self.scale || self.sheet_id() != Some(id) || !desk.tear_menu(id, id + TORN) { return false; }
            let Some(sheet) = self.sheet.take() else { return false };
            if let Some(menu) = sheet.menu { self.set_torn(menu, true); }
            self.torn.push(sheet);
            (self.grab, self.hover, self.is_bar_old) = (Some((id + TORN, from_x, from_y)), Some(Place::Menu(id + TORN)), true);
            self.redraw_torn();
            self.redraw_torn_menus();
        }
        desk.move_torn(id | TORN, dx, dy);
        true
    }

    fn menu_tree(&self, menu: Menu, facts: &Facts) -> ui::El<menus::MenuAction> { menus::draw(menu, &self.state, facts, &self.theme) }

    fn opening(&mut self, id: MenuId, most: Size, is_quick: bool, desk: &mut dyn Desk) {
        self.closed(desk); // The one before hears of its end only later.
        let (now, theme) = (time::now(), Theme::of(!desk.is_dark()));
        if theme != self.theme { self.theme = theme; self.is_bar_old = true; }
        let (motion, slides, scale) = (desk.can_move(), !is_quick, self.scale);
        macro_rules! open { ($d:ident, $tree:expr, $keep:expr) => {{ $d.view.motion = motion; $d.view.open_keeping(&self.text, $tree, now, slides, $keep); $d.view.max_height(&self.text, most.h); }} }
        let menu = MENUS.get(id as usize).copied();
        // In place first, so that it is known which files to look at.
        self.sheet = Some(Sheet { menu, body: Body::Bar(Drawn::new(scale)), facts: Facts::default() });
        let (body, facts) = match menu {
            None => { let mut d = Drawn::new(scale); open!(d, ui::context_menu(&self.theme, self.caps().pcs), &[]); (Body::Bar(d), Facts::default()) }
            Some(Menu::Usage) => { self.side.lists.usage_opened(); let mut d = self.usage_view.take().unwrap_or_else(|| Drawn::new(scale)); open!(d, ui::usage(&self.side.shot, &self.side.lists, &self.theme, &Clock::system()), &[ui::USAGE_LIST]); (Body::List(d), Facts::default()) }
            Some(Menu::Logistics) => { self.side.lists.opened(); let mut d = Drawn::new(scale); open!(d, ui::logistics(&self.side.shot, &self.side.lists, &self.theme, &Clock::system()), &[]); (Body::List(d), Facts::default()) }
            Some(menu) => {
                self.state.opened(menu);
                // Ideas that Claude wrote since are added to the list.
                if menu == Menu::Walk { self.collect_ideas(); self.read_walks(); }
                if std::mem::take(&mut self.wants_pcs) && menu == Menu::Sync { self.state.is_on_pcs = true; self.state.pc_words.clear(); }
                let facts = self.facts();
                let mut d = Drawn::new(scale);
                open!(d, self.menu_tree(menu, &facts), &[]);
                (Body::Menu(d), facts)
            }
        };
        let mut sheet = Sheet { menu, body, facts };
        let picture = sheet.draw(&self.text, now).unwrap_or_default();
        self.sheet = Some(sheet);
        self.is_bar_old = true;
        desk.show_menu(id, picture);
        if !desk.is_open(id) { self.sheet = None; }
    }

    /// Keeps what was typed in the menu that closes.
    fn closed(&mut self, desk: &mut dyn Desk) {
        let Some(sheet) = self.sheet.take() else { return };
        self.is_bar_old = true;
        if matches!(self.hover, Some(Place::Menu(m)) if m < TORN) { self.hover = None; }
        let effects = self.finish(sheet);
        self.carry_out(effects, desk);
    }
    /// What is still to be done for a menu that is gone.
    fn finish(&mut self, sheet: Sheet) -> Vec<Effect> {
        let mut effects = vec![];
        match sheet.body {
            Body::Menu(mut d) => {
                for action in d.view.close() { effects.extend(self.state.act(action, &sheet.facts)); }
                if let Some(menu) = sheet.menu { effects.extend(self.state.closed(menu, &sheet.facts)); }
            }
            Body::List(mut d) => { d.view.close(); if sheet.menu == Some(Menu::Usage) && d.view.scale() == self.scale { self.usage_view = Some(d); } }
            Body::Bar(_) => {}
        }
        effects
    }

    fn redraw_sheet(&mut self) {
        let now = time::now();
        let Some(menu) = self.sheet.as_ref().and_then(|s| s.menu) else { return };
        let is_list = matches!(menu, Menu::Usage | Menu::Logistics);
        let facts = if is_list { Facts::default() } else { self.facts() };
        let list = is_list.then(|| self.list_tree(menu));
        let tree = (!is_list).then(|| self.menu_tree(menu, &facts));
        let Some(sheet) = &mut self.sheet else { return };
        match &mut sheet.body {
            Body::List(d) => if let Some(t) = list { d.view.set(&self.text, t, now); },
            Body::Menu(d) => if let Some(t) = tree { d.view.set(&self.text, t, now); sheet.facts = facts; },
            Body::Bar(_) => {}
        }
    }

    // ---- Buttons dragged to another place ----

    fn item_at(&self, part: Part, shape: Shape, x: i32, y: i32) -> Option<Item> {
        let v = self.view(part, shape);
        Item::ALL.into_iter().find(|i| v.rect_of(i.id()).is_some_and(|r| x >= r.l && x < r.r && y >= r.t && y < r.b))
    }
    /// The gap between buttons that is nearest to this place on the screen. None well above or below the title bar, and where the button would stay as it is.
    fn gap_at(&self, item: Item, x: i32, y: i32, desk: &dyn Desk) -> Option<Gap> {
        let (bar, far) = (self.bar(), (FAR * self.scale) as i32);
        let mut all: Vec<(i32, Gap)> = vec![];
        for row in [Row::Left, Row::Middle, Row::Right] {
            let part = row_part(row);
            let (Some(at), Some(shape)) = (desk.part_at(part), desk.shape(part)) else { continue };
            if y < at.t - far || y > at.b + far { continue; }
            let (v, items) = (self.view(part, shape), bar.items(row));
            all.extend(items.iter().filter_map(|i| Some((at.l + v.rect_of(i.id())?.l, Gap { row, before: Some(*i) }))));
            let end = match items.last() { Some(i) => v.rect_of(i.id()).map(|r| r.r), None if row == Row::Left => Some(0), None => v.rect_of("bar empty").map(|r| (r.l + r.r) / 2) };
            all.extend(end.map(|e| (at.l + e, Gap { row, before: None })));
        }
        let to = all.into_iter().min_by_key(|(at, _)| (at - x).abs())?.1;
        let row = bar.items(to.row);
        let stays = row.iter().position(|i| *i == item).is_some_and(|n| to.before == Some(item) || to.before == row.get(n + 1).copied());
        (!stays).then_some(to)
    }
    /// The pointer moved while it holds a button. True when the button is dragged along.
    fn carry(&mut self, x: i32, y: i32, desk: &mut dyn Desk) -> bool {
        let Some(Carry { item, part, from, is_moving, .. }) = self.carry else { return false };
        if !is_moving {
            if ((x - from.0).abs().max((y - from.1).abs()) as f32) < PULL * self.scale { return false; }
            let (bar, is_tight, now) = (self.bar(), desk.shape(part) == Some(Shape::Tight), time::now());
            let strip = &mut self.strips[index(part)];
            for v in [&mut strip.full.view, &mut strip.tight.view] { v.forget_press(now); }
            let (w, h, px) = ui::picture(&self.text, &bar.ghost(item, is_tight, &self.theme), self.scale);
            if let Some(c) = &mut self.carry { (c.is_moving, c.ghost) = (true, Pixels::new(w, h, px).unwrap_or_default()); }
            (self.is_bar_old, self.tip) = (true, None);
        }
        let to = desk.part_at(part).and_then(|at| self.gap_at(item, at.l + x, at.t + y, desk));
        let Some(c) = &mut self.carry else { return false };
        if c.to != to { c.to = to; self.is_bar_old = true; }
        desk.set_tip(Some(c.ghost.clone())); // Shown at the pointer, so each time anew.
        true
    }
    /// The button that is held is let go, or the drag is broken off. True when it was dragged, and so was not clicked.
    fn let_go(&mut self, is_dropped: bool, desk: &mut dyn Desk) -> bool {
        let Some(c) = self.carry.take().filter(|c| c.is_moving) else { return false };
        desk.set_tip(None);
        self.is_bar_old = true;
        if let Some(to) = c.to.filter(|_| is_dropped) {
            self.state.choices.order = self.order().moved(c.item, to).names();
            self.carry_out(vec![Effect::Save, Effect::PartsChanged], desk);
        }
        true
    }

    // ---- The mouse and the keyboard ----

    fn mouse(&mut self, on: Place, what: Mouse, desk: &mut dyn Desk) {
        self.hover = if what == Mouse::Leave { None } else { Some(on) };
        match what {
            Mouse::Move { x, y } if self.grab.is_some_and(|g| on == Place::Menu(g.0)) => if self.pull(x, y, desk) { return; },
            Mouse::Up { .. } | Mouse::Leave => if let Some((id, ..)) = self.grab.take() { if id >= TORN { desk.drop_torn(id); } },
            _ => {}
        }
        match what {
            Mouse::Move { x, y } => if self.carry(x, y, desk) { return; },
            Mouse::Up { button: platform::Button::Left, .. } => if self.let_go(true, desk) { return; },
            Mouse::Leave => { self.let_go(false, desk); }
            // The other buttons and the wheel do nothing to a button that is dragged.
            _ => if self.carry.as_ref().is_some_and(|c| c.is_moving) { return; },
        }
        if let (Place::Part(part, shape), Mouse::Down { x, y, button: platform::Button::Left, .. }) = (on, what) {
            self.carry = self.item_at(part, shape, x, y).map(|item| Carry { item, part, from: (x, y), is_moving: false, to: None, ghost: Pixels::default() });
        }
        let input = match what {
            Mouse::Move { x, y } => Input::Move { x, y },
            Mouse::Leave => Input::Leave,
            Mouse::Wheel { x, y, notches } => Input::Wheel { x, y, by: notches as f32 },
            Mouse::Down { x, y, button: platform::Button::Left, at } => {
                let is_second = self.last_down.is_some_and(|(t, lx, ly)| at.wrapping_sub(t) < TWO_CLICKS && (x - lx).abs() < 5 && (y - ly).abs() < 5);
                self.last_down = (!is_second).then_some((at, x, y));
                Input::Down { x, y, clicks: if is_second { 2 } else { 1 }, shift: (self.is_shift)() }
            }
            Mouse::Up { x, y, button: platform::Button::Left, at } => { self.clicked_at = at; Input::Up { x, y } }
            Mouse::Up { x, y, button: platform::Button::Right, at } => {
                // Also at the dots, as all the others can be hidden.
                if let Place::Part(part @ (Part::Right | Part::Left), _) = on {
                    let at_pointer = Anchor { part, button: platform::Rect::new(x, y, x + 1, y + 1), edge: Edge::Left };
                    self.context = Some(at_pointer);
                    desk.toggle_menu(CONTEXT, at_pointer, By::Click { at });
                }
                // Cut, Copy and Paste in a text box. In a menu that was torn off, the box needs the keyboard first.
                if let Place::Menu(id) = on {
                    self.type_in(id, Input::Menu { x, y }, desk);
                    if id >= TORN && sheet_of(&mut self.sheet, &mut self.torn, id).is_some_and(|s| s.has_popup()) { desk.type_torn(id); }
                }
                return;
            }
            _ => return,
        };
        match on {
            Place::Menu(id) => {
                let taken = match input { Input::Down { x, y, .. } => Some((id, x, y)), _ => None };
                self.type_in(id, input.clone(), desk);
                if id >= TORN {
                    // It takes the keyboard only for as long as something is typed in it.
                    let types = sheet_of(&mut self.sheet, &mut self.torn, id).is_some_and(|s| s.has_focus());
                    match input { Input::Down { .. } if types => desk.type_torn(id), Input::Up { .. } if !types => desk.drop_torn(id), _ => {} }
                }
                self.grab = taken.filter(|_| sheet_of(&mut self.sheet, &mut self.torn, id).is_some_and(|s| s.is_free())).or(self.grab);
            }
            Place::Part(part, shape) => {
                let strip = &mut self.strips[index(part)];
                let view = if shape == Shape::Tight { &mut strip.tight.view } else { &mut strip.full.view };
                let did = view.input(&self.text, &mut ui::NoHost, input, time::now());
                for action in did.actions { self.bar_action(action, desk); }
            }
        }
    }

    fn type_in(&mut self, id: MenuId, input: Input, desk: &mut dyn Desk) {
        let Some(sheet) = sheet_of(&mut self.sheet, &mut self.torn, id) else { return };
        let (is_key, had) = (matches!(input, Input::Key(..)), sheet.has_focus());
        let ends = match input { Input::Key(ui::Key::Esc, _) => true, Input::Key(ui::Key::Enter, _) => !sheet.has_lines(), _ => false };
        let is_done = id >= TORN && ends && sheet.caret().is_some() && !sheet.has_popup();
        let (did, close) = sheet.input(&self.text, &mut DeskHost(desk), input, time::now());
        for action in did {
            match action {
                Did::Bar(a) => { desk.close_menu(CONTEXT); self.bar_action(a, desk); }
                Did::List(ListAction::PutAway) => if let Some(menu) = MENUS.get((id % TORN) as usize) { self.close_torn(*menu, desk); },
                Did::List(a) => if let Some(a) = self.side.lists.act(a, &self.side.shot) { self.list_action(a, desk); } else { self.redraw_sheet(); self.redraw_torn(); },
                Did::Menu(menus::MenuAction::PutAway) => if let Some(menu) = MENUS.get((id % TORN) as usize) { self.close_torn(*menu, desk); },
                Did::Menu(a) => {
                    let Some(facts) = sheet_of(&mut self.sheet, &mut self.torn, id).map(|s| s.facts.clone()) else { return };
                    let is_typed = matches!(a, menus::MenuAction::Typed(..));
                    let effects = self.state.act(a, &facts);
                    self.carry_out(effects, desk);
                    // It stays open after its work is begun, so it shows what is new.
                    if id >= TORN && !is_typed { self.redraw_torn_menus(); }
                }
            }
        }
        if close && id < TORN { desk.close_menu(id); }
        if is_done {
            if let Some(Sheet { body: Body::List(d), .. }) = sheet_of(&mut self.sheet, &mut self.torn, id) { d.view.leave_field(&self.text); }
            self.leave_torn(desk);
        }
        // Also when a box for keys has got its keys.
        if id >= TORN && is_key && had && sheet_of(&mut self.sheet, &mut self.torn, id).is_some_and(|s| !s.has_focus()) { desk.drop_torn(id); }
    }

    fn bar_action(&mut self, action: BarAction, desk: &mut dyn Desk) {
        match action {
            BarAction::Turn(menu) => self.toggle(menu, By::Click { at: self.clicked_at }, desk),
            BarAction::StartWalk => self.start_walk(desk),
            BarAction::StartNew => self.start_new(desk),
            BarAction::StartProject => self.start_project(desk),
            BarAction::StartReport => self.start_report(desk),
            BarAction::StartSave => self.start_save(desk),
            BarAction::StartSync => self.start_sync(false, false, desk),
            BarAction::PressOwn(n) => self.press_own(n, desk),
            BarAction::ShowPcs => {
                if self.is_drawing(Menu::Sync) { self.state.is_on_pcs = true; self.redraw_menus(); return; }
                self.wants_pcs = self.anchor(Menu::Sync, desk).is_some();
                self.toggle(Menu::Sync, By::Click { at: self.clicked_at }, desk);
            }
            BarAction::Quit => self.quit(desk),
        }
    }

    fn list_action(&mut self, action: ListAction, desk: &mut dyn Desk) {
        match action {
            ListAction::OpenChat(id) => {
                self.close(Menu::Usage, desk);
                if let Some(page) = self.talk.link_to(&id) { (self.open)(&page); }
            }
            ListAction::SetMax(cap) => { self.side.caps.set(cap); self.side.look_caps(); self.redraw_sheet(); self.redraw_torn(); }
            ListAction::SetPlugin(is_on) => {
                let plugin = self.plugin.clone();
                self.side.lists.plugin_words.clear();
                self.work(move || plugin(is_on), |c, d, done| {
                    if let Err(t) = done { c.side.lists.plugin_words = t.0; }
                    c.redraw_sheet();
                    c.redraw_torn();
                    c.refresh(d);
                });
            }
            ListAction::Reveal(path) => { (self.open)(&Page::Reveal(PathBuf::from(path))); }
            _ => {}
        }
    }

    fn press(&mut self, n: usize, desk: &mut dyn Desk) {
        match actions::keys::action(n) {
            Some(Action::Walk) if self.caps().walk => self.start_walk(desk),
            Some(Action::New) if self.caps().handoff => self.start_new(desk),
            Some(Action::Project) if self.caps().project => self.start_project(desk),
            Some(Action::Report) if self.caps().report => self.start_report(desk),
            Some(Action::Save) if self.caps().saves => self.start_save(desk),
            Some(Action::Sync) => self.start_sync(false, false, desk),
            Some(Action::Logistics) => self.toggle(Menu::Logistics, By::Key, desk),
            Some(Action::Usage) => self.toggle(Menu::Usage, By::Key, desk),
            Some(Action::Own(n)) => self.press_own(n, desk),
            _ => {}
        }
    }

    fn set_shortcuts(&mut self, desk: &mut dyn Desk) {
        let combos = self.state.choices.keys.chosen.iter().map(|c| platform::Combo::parse(c)).collect();
        desk.set_shortcuts(combos, self.state.picking.is_some());
    }

    fn carry_out(&mut self, effects: Vec<Effect>, desk: &mut dyn Desk) {
        for effect in effects {
            match effect {
                Effect::Save => self.keep_choices(),
                Effect::Redraw | Effect::PartsChanged => { self.is_bar_old = true; self.redraw_menus(); }
                Effect::MarkIdea { number, name, mark, folder } => { let _ = gallery::mark(&folder, &[(number as i32, name, mark)]); }
                Effect::SendPicks => { self.close(Menu::Walk, desk); self.send_picks(desk); }
                Effect::Walk => { self.close(Menu::Walk, desk); self.start_walk(desk); }
                Effect::New => { self.close(Menu::New, desk); self.start_new(desk); }
                Effect::Project => self.start_project(desk),
                Effect::Report => { self.close(Menu::Report, desk); self.start_report(desk); }
                Effect::AskTodo { is_whole } => self.ask_todo(is_whole, desk),
                Effect::TurnTask(chat, number) => self.todos.turn(&chat, number),
                Effect::DropTodo(chat) => self.todos.drop(&chat),
                Effect::StartAsking(every) => self.start_asking(every, desk),
                Effect::StopAsking(id) if self.schedules.of(&id).is_none() && self.schedules.projects.iter().any(|p| p.project == id) => self.stop_in_project(id, desk),
                Effect::StopAsking(chat) => { self.schedules.stop(&chat); self.is_bar_old = true; }
                Effect::HideAsking(project) => { self.schedules.drop_project(&project); }
                Effect::Press(n) => { self.close(Menu::Mine, desk); self.press_own(n, desk); }
                Effect::MakeSave => self.start_save(desk),
                Effect::PutBack(file) => self.put_back(file, desk),
                Effect::UpdateNow => self.start_update(self.folder(), false, desk),
                Effect::SetLink { folder, url } => {
                    self.sync.set_url(&folder, &url);
                    self.is_bar_old = true;
                    // The open menu compares the next words with the link as it is now.
                    let link = self.sync.url_for(&folder);
                    for s in self.sheet.iter_mut().chain(&mut self.torn) { if s.facts.folder() == Some(&folder) { s.facts.link = link.clone(); } }
                }
                // Another chat may be open by now than the one in the menu.
                Effect::RunSync { folder, takes_all } => if { self.check_open(); folder == self.folder() } { self.start_sync(takes_all, false, desk); } else { self.close(Menu::Sync, desk); },
                Effect::PickParts(folder) => if { self.check_open(); Some(folder) == self.folder() } { self.start_sync(false, true, desk); } else { self.close(Menu::Sync, desk); },
                Effect::Chosen(choice) => self.chosen(choice, desk),
                Effect::OpenPage { page, folder } => if let Some(page) = actions::menu::page(&page, &folder) { (self.open)(&page); },
                Effect::OpenIssues => { (self.open)(&Page::Web(overlay_model::ISSUES.into())); }
                Effect::SetTailscale(is_on) => if let Some((_, link)) = &self.pcs { let _ = link.set_on(is_on); }, // It stays as it was then, and the switch shows that.
                Effect::SetCode(code) => if let Some((pcs, _)) = &self.pcs { pcs.set_code(&code); },
                Effect::NewCode => if let Some((pcs, _)) = &self.pcs { pcs.set_code(&net::Pcs::new_code()); },
                Effect::CopyCode => { let code = self.pcs.as_ref().map_or(String::new(), |p| p.0.code()); self.state.copied(desk.copy(&code).is_ok()); self.redraw_menus(); }
                Effect::AddPc(address) => if let Some((pcs, _)) = &self.pcs {
                    let pcs = pcs.clone();
                    self.work(move || pcs.add(&address), |c, _, done| { c.state.pc_words = done.unwrap_or_else(|t| t.0); if c.is_drawing(Menu::Sync) && c.state.is_on_pcs { c.redraw_menus(); } });
                },
                Effect::RemovePc(id) => if let Some((pcs, _)) = &self.pcs { pcs.remove(id); },
                Effect::KeysChanged => self.set_shortcuts(desk),
                Effect::LinkProject => self.link_project(),
                Effect::AskTask => self.ask_task(),
                Effect::OpenTasks => { (self.open)(&Page::Web(quiet::PAGE.into())); }
                Effect::StopLinking => { self.setup = None; self.watch_picks(desk); }
                Effect::Pasted(text) => { let (task, token) = fire::find(&text); if task.is_some() || token.is_some() { self.state.took_fire(); self.take_fire(task, token, desk); } }
                Effect::TryLink(project) => self.try_link(project),
                Effect::Unlink(project) => self.state.quiet_words = if self.quiet.remove(&project) { "Removed from this PC. To switch the token off for good, delete it on Claude's page too." } else { DIDNT_WORK }.into(),
            }
        }
    }

    // ---- What a button says ----

    fn words(&mut self, on: Says) -> &mut String { let s = &mut self.says; match on { Says::Walk => &mut s.walk, Says::New => &mut s.new, Says::Save => &mut s.save, Says::Own => &mut s.own, Says::Sync => &mut s.sync, Says::Project => &mut s.project, Says::Report => &mut s.report } }
    /// The last words go away after a while.
    fn say(&mut self, on: Says, words: &str, is_last: bool, desk: &mut dyn Desk) {
        *self.words(on) = words.into();
        self.turns[on as usize] += 1;
        self.is_bar_old = true;
        if !is_last { return; }
        let turn = self.turns[on as usize];
        // Another button can be pressed while the last words still show.
        self.after(if matches!(on, Says::Save | Says::Sync) { 5000 } else { 4000 }, desk, move |c, _| if c.turns[on as usize] == turn { c.words(on).clear(); c.is_bar_old = true; });
    }
    fn no_chat(&self) -> &'static str { self.talk.no_chat() }

    /// The window that a project's main chat can be read and typed in.
    fn project_window(&self) -> Option<u64> { self.window.filter(|_| self.talk.has_projects()) }

    /// What the overlays of all apps are in the middle of: they are one program.
    fn all_doing(&self) -> Doing { self.together.doing(self.side.app, self.doing()) }
    fn doing(&self) -> Doing {
        Doing {
            is_saving: !self.says.save.is_empty(), is_making_new: !self.says.new.is_empty(), is_syncing: !self.says.sync.is_empty(), is_sending: self.is_sending, is_replaced: self.is_replaced,
            is_ending: self.is_quitting || self.together.are_all_alone(), is_in_hand: self.is_in_hand(false), is_own_open: self.is_open(Menu::Mine),
        }
    }
    /// A project's files are being saved or changed.
    fn is_busy(&self) -> bool { matches!(self.says.save.as_str(), "Saving..." | "Putting back...") || self.says.sync == "Syncing..." }
    /// A menu is open, or an overlay button is half made. The Sync menu itself does not count while it only tells how the update goes.
    /// One that was torn off can stay open for days, so it only counts while something is typed in it.
    fn is_in_hand(&self, with_sync: bool) -> bool {
        if self.says.project == "Making it..." { return true; }
        self.state.has_draft() || self.torn.iter().any(Sheet::has_focus) || match self.sheet.as_ref().and_then(|s| s.menu) { None => false, Some(Menu::Sync) => with_sync || self.state.is_on_pcs || self.state.choice.is_some(), Some(_) => true }
    }
    fn is_front(&self) -> bool { (self.is_in_front)(self.window) }

    // ---- Words to a chat ----

    /// Looks once a second whether the chat took the words.
    fn wait_taken(&mut self, mut wait: Wait, desk: &mut dyn Desk, then: Box<dyn FnOnce(&mut Core, &mut dyn Desk, bool)>) {
        self.is_sending = true;
        self.after(1000, desk, move |c, d| match c.talk.is_taken(&mut wait) {
            None => c.wait_taken(wait, d, then),
            Some(is_sent) => { c.is_sending = false; then(c, d, is_sent); }
        });
    }

    fn press_own(&mut self, n: usize, desk: &mut dyn Desk) { self.check_open(); if let Some(own) = self.state.choices.own.get(n) { let text = own.text.clone(); self.send_own(text, Says::Own, desk); } }

    /// Sends words to the open chat. If it cannot take them, they are ready to paste.
    fn send_own(&mut self, text: String, on: Says, desk: &mut dyn Desk) { self.send_own_then(text, on, desk, |_, _| {}); }
    /// `then` gets the chat's id once the chat took the words, or the person has them to paste.
    fn send_own_then(&mut self, text: String, on: Says, desk: &mut dyn Desk, then: impl FnOnce(&mut Core, &str) + 'static) {
        if self.is_sending { return; }
        let Some((id, can, folder)) = self.here().map(|c| (c.id.clone(), c.can_take_own, c.folder.clone())) else {
            // The main chat of a project: long words go there as a file.
            let is_own = matches!(on, Says::Own);
            if let (Some(window), true) = (self.project_window(), is_own || !self.quiet.all().is_empty()) {
                self.is_sending = true;
                self.say(on, "Sending...", false, desk);
                let (road, line) = (self.road(), is_own.then(|| text.trim().to_string()));
                let paths = self.paths.clone();
                self.work(move || {
                    let mut r = road.send(Some(window), &text, line.as_deref(), None);
                    // The chat did not take the file: it is told where the file is instead.
                    if is_own && r.way == Way::Typed(Asked::No) && !r.project.is_empty() && text.len() > MOST_TYPED {
                        let pc = std::env::var("COMPUTERNAME").unwrap_or_default();
                        if let Some(line) = actions::long::for_a_thread(&paths, &pc, &text) { r.way = Way::Typed((road.ask)(window, &line, Some(&r.project)).0); }
                    }
                    Ok((r, text))
                }, move |c, d, done| match done {
                    Err(_) => { c.is_sending = false; c.say(on, DIDNT_WORK, true, d); }
                    Ok((mut r, text)) => {
                        if is_own && r.way == Way::None && !r.project.is_empty() { r.way = Way::Typed(Asked::No); }
                        let nowhere = if is_own { NO_CHAT_OR_PROJECT } else { c.no_chat() };
                        c.end_reach(on, &r, &text, nowhere, d);
                    }
                });
                return;
            }
            // Of an app whose open chat is not known, only the person can tell which one it is for.
            let words = if self.talk.knows_open_chat() { self.no_chat() } else if desk.copy(&text).is_ok() { "Copied, paste it in" } else { DIDNT_WORK };
            self.say(on, words, true, desk);
            return;
        };
        let copy = move |c: &mut Core, d: &mut dyn Desk, text: &str| { let words = if d.copy(text).is_ok() { "Copied, paste it in" } else { DIDNT_WORK }; c.say(on, words, true, d); };
        // Copied, it is the whole text: a paste has no limit.
        let is_on_its_way = can && actions::long::fit(&self.paths, folder.as_deref(), &text).is_some_and(|words| self.talk.send(&id, &words, Kind::Own).is_ok());
        if !is_on_its_way { copy(self, desk, &text); then(self, &id); return; }
        self.say(on, "Sending...", false, desk);
        self.wait_taken(Wait::default(), desk, Box::new(move |c, d, is_sent| { if is_sent { c.say(on, "Sent to Claude", true, d); } else { copy(c, d, &text); } then(c, &id); }));
    }

    /// Reads what earlier walks took, for the guess in the menu.
    fn read_walks(&mut self) {
        let (read, open) = (self.read_walked.clone(), self.here().and_then(|c| c.saved_at.clone()));
        self.walked_for = (open.clone(), time::now());
        // The menu shows first: reading at that very moment would hold it up.
        self.work(move || { thread::sleep(Duration::from_millis(300)); Ok(read(open)) }, |c, _, found| if let Ok(found) = found { if c.walked != found { c.walked = found; if c.is_drawing(Menu::Walk) { c.redraw_menus(); } } });
    }
    /// About what the walk would take, as chosen now; "" without walks like it to go by.
    fn guess(&self) -> String {
        let c = &self.state.choices;
        let ask = Ask { count: c.count.parse().unwrap_or(50), level: c.level.to_lowercase(), helpers: c.help().count.parse().unwrap_or(0), is_ready_made: true, is_light: c.look == "Minimal" };
        let Some(g) = self.walked.guess(&ask, self.here().is_some_and(|c| c.can_take_prompts)) else { return String::new() };
        let mut words = format!("About {} tokens", overlay_model::tokens(g.tokens));
        // What the limit went up by for the chats of this window tells what a walk is of it. After too little, that says nothing.
        let used: f64 = self.side.shot.chats.iter().map(|c| c.window_cost).sum();
        if let Some(l) = self.side.shot.five().filter(|l| l.percent >= 3.0 && used > 0.0 && l.resets_at.is_none_or(|r| r > time::now())) {
            let percent = l.percent * g.cost / used;
            words += &if percent < 1.0 { ", under 1% of your 5-hour limit".to_string() } else { format!(", {percent:.0}% of your 5-hour limit") };
        }
        let minutes = g.minutes.round().max(1.0);
        words + &format!(", {minutes} minute{}", if minutes == 1.0 { "" } else { "s" })
    }

    fn start_walk(&mut self, desk: &mut dyn Desk) {
        // While it says something, a click has just been taken: a second one would start a second walk.
        if !self.says.walk.is_empty() && !WAITS_FOR.contains(&self.says.walk.as_str()) || self.is_sending { return; }
        self.check_open();
        from_menus(&self.state.choices, &mut self.choices); // Also what is still being typed.
        let here = self.here().cloned();
        // The main chat of a project is not one of the chats that are read here.
        if let (None, Some(window)) = (&here, self.project_window()) { return self.walk_in_project(window, desk); }
        // The page goes in the project's folder. Without it Claude makes one itself.
        let code = net::Pcs::new_code();
        let ready = here.as_ref().and_then(|c| c.folder.as_deref()).filter(|f| self.paths.check(f).is_ok()).and_then(|f| gallery::prepare(f, &self.choices, &code).ok());
        let text = ready.as_ref().map_or_else(|| ask::walk(&self.choices), |r| gallery::walk(&self.choices, r));
        let id = ready.map(|r| (r.id, code));
        let is_sent = here.as_ref().is_some_and(|c| c.can_take_prompts && self.talk.send(&c.id, &text, Kind::Walk).is_ok());
        if !is_sent { self.walk_in_new(here, &text, id, desk); return; }
        self.say(Says::Walk, "Sending...", false, desk);
        self.wait_taken(Wait::default(), desk, Box::new(move |c, d, is_sent| if is_sent { c.open_walk(here.as_ref(), id.as_ref(), true, d); c.say(Says::Walk, "Sent to Claude", true, d); } else { c.walk_in_new(here, &text, id, d); }));
    }
    fn walk_in_new(&mut self, here: Option<Chat>, text: &str, id: Option<(String, String)>, desk: &mut dyn Desk) {
        let link = actions::menu::walk_in_new(here.as_ref(), text, id.as_ref().map(|i| i.0.as_str()));
        if link.is_ok() { self.open_walk(here.as_ref(), id.as_ref(), false, desk); }
        self.open_new(Says::Walk, link, desk);
    }

    /// Claude can't read this PC from there, so it gets the page from GitHub, and the walk has no folder.
    fn walk_in_project(&mut self, window: u64, desk: &mut dyn Desk) {
        let (id, code) = (gallery::new_id(), net::Pcs::new_code());
        let line = gallery::line(&self.choices, &code, net::update::VERSION);
        self.is_sending = true;
        self.say(Says::Walk, "Sending...", false, desk);
        let road = self.road();
        self.work(move || Ok((road.send(Some(window), &line, Some(&line), None), line)), move |c, d, done| {
            let Ok((r, line)) = done else { c.is_sending = false; c.say(Says::Walk, DIDNT_WORK, true, d); return };
            // After some of these the person can still send it.
            if matches!(r.way, Way::Quiet | Way::Unsure | Way::Typed(Asked::Sent | Asked::Left | Asked::No)) && !r.project.is_empty() { c.walks.add_project(&code, &id, &r.project, time::now()); c.watch_picks(d); }
            c.end_reach(Says::Walk, &r, &line, NO_CHAT_OR_PROJECT, d);
        });
    }

    // ---- Picks from a gallery ----

    /// From now on the picks of this walk are taken: `id` is its folder and its code. `is_here`: it went to this chat, not to a new one.
    fn open_walk(&mut self, here: Option<&Chat>, id: Option<&(String, String)>, is_here: bool, desk: &mut dyn Desk) {
        let (Some(here), Some((id, code))) = (here, id) else { return };
        self.walks.add(code, id, here.folder.as_deref().unwrap_or(""), if is_here { &here.id } else { "" }, time::now());
        self.watch_picks(desk);
    }
    /// What is copied is looked at only while a walk takes picks.
    fn watch_picks(&mut self, desk: &mut dyn Desk) { let is_open = self.setup.is_some() || self.walks.is_open(time::now()); desk.watch_copies(self.caps().walk && is_open); }
    /// Something was copied. Anything without the code of an open walk is left alone, and not kept or told anywhere.
    fn copied(&mut self, desk: &mut dyn Desk) {
        if self.setup.is_some() {
            let task = desk.peek(fire::URL_START, fire::MOST).and_then(|t| fire::task(&t));
            let token = if task.is_some() { None } else { desk.peek(fire::TOKEN_START, fire::MOST).and_then(|t| Token::parse(&t)) };
            if token.is_some() { let _ = desk.copy(""); } // It has no business there any longer.
            if task.is_some() || token.is_some() { self.take_fire(task, token, desk); return; }
        }
        if !self.caps().walk || !self.walks.is_open(time::now()) { self.watch_picks(desk); return; }
        let Some(text) = desk.peek(picks::START, picks::MOST) else { return };
        match self.walks.take(&text, time::now()) {
            Got::Nothing => {}
            Got::Again => self.say(Says::Walk, "Picks came already", true, desk),
            Got::Broken => self.say(Says::Walk, "Couldn't read the picks", true, desk),
            Got::Picks(walk, picks) => {
                let words = picks.keep(&walk);
                self.waiting = Some((walk, words));
                // It also puts words that can be pasted in place of the text with the code.
                self.send_picks(desk);
                self.redraw_menus();
            }
        }
    }
    /// Sends the picks to the chat that the walk is from. While it can't take them they wait, and are ready to paste.
    fn send_picks(&mut self, desk: &mut dyn Desk) {
        let Some((_, words)) = &self.waiting else { return };
        let _ = desk.copy(words);
        // From here on an earlier wait is over, so nothing is sent twice.
        self.picks_turn += 1;
        self.try_picks(Tries { turn: self.picks_turn, left: MOST_TRIES, fails: 0, is_quiet_over: false }, desk);
    }
    fn try_picks(&mut self, tries: Tries, desk: &mut dyn Desk) {
        if tries.turn != self.picks_turn { return; }
        let Some((walk, words)) = self.waiting.clone() else { return };
        if self.is_sending { self.picks_later(tries, desk); return; }
        if !walk.project.is_empty() && !tries.is_quiet_over && self.quiet.of(&walk.project).is_some() { self.picks_quietly(walk.project, words, tries, desk); return; }
        if !walk.project.is_empty() { self.picks_to_project(walk.project, words, tries, desk); return; }
        let chat = self.side.shot.chats.iter().filter(|c| c.pc.is_none()).find(|c| if walk.chat.is_empty() { c.folder.as_deref() == Some(&walk.folder) && c.saved_at.as_deref().is_some_and(|s| picks::began(s, &walk.id)) } else { c.id == walk.chat });
        let chat = chat.map(|c| (c.id.clone(), c.can_take_prompts));
        if let Some((id, _)) = chat.as_ref().filter(|_| walk.chat.is_empty()) { self.walks.found(&walk.id, id); }
        let is_on_its_way = chat.is_some_and(|(id, can)| can && self.talk.send(&id, &words, Kind::Walk).is_ok());
        if !is_on_its_way { self.say(Says::Walk, PASTE, true, desk); return; }
        self.say(Says::Walk, "Sending picks...", false, desk);
        self.wait_taken(Wait::default(), desk, Box::new(move |c, d, is_sent| {
            // Others may have come in the meantime: those still wait.
            if is_sent && c.waiting.as_ref().is_some_and(|w| w.1 == words) { c.waiting = None; c.redraw_menus(); }
            c.say(Says::Walk, if is_sent { "Picks sent" } else { PASTE }, true, d);
        }));
    }
    fn picks_later(&mut self, tries: Tries, desk: &mut dyn Desk) {
        if tries.left == 0 { self.say(Says::Walk, PASTE, true, desk); return; }
        self.after(TRY_AGAIN, desk, move |c, d| c.try_picks(Tries { left: tries.left - 1, ..tries }, d));
    }
    /// The button tells what the picks wait for, unless it has something else to say now.
    fn picks_wait_for(&mut self, what: &str, tries: Tries, desk: &mut dyn Desk) {
        let now = &self.says.walk;
        if now != what && (now.is_empty() || now == "Sending picks..." || WAITS_FOR.contains(&now.as_str())) { self.say(Says::Walk, what, false, desk); }
        self.picks_later(tries, desk);
    }
    /// To a linked project, also when it is not on screen. Only when they surely did not go are they typed.
    fn picks_quietly(&mut self, project: String, words: String, tries: Tries, desk: &mut dyn Desk) {
        self.is_sending = true;
        self.say(Says::Walk, "Sending picks...", false, desk);
        let road = self.road();
        let sent = words.clone();
        self.work(move || Ok(road.send(None, &sent, None, Some(&project))), move |c, d, done| {
            c.is_sending = false;
            // Without an answer they may be there too.
            let way = done.map_or(Way::Unsure, |r| { if r.is_refused { c.tell_refused(&r.project); } r.way });
            match way {
                Way::Quiet => {
                    // Others may have come in the meantime: those still wait.
                    if c.waiting.as_ref().is_some_and(|w| w.1 == words) { c.waiting = None; c.redraw_menus(); }
                    c.say(Says::Walk, "Picks sent", true, d);
                }
                // "Send my picks" stays in the menu, for the person who sees that they did not come.
                Way::Unsure => c.say(Says::Walk, "Maybe sent, look there", true, d),
                _ => c.try_picks(Tries { is_quiet_over: true, ..tries }, d),
            }
        });
    }
    /// To the main chat of the project that the walk is from. The person is mostly still at the gallery then, so the picks wait until that chat is on screen and can take them.
    fn picks_to_project(&mut self, project: String, words: String, tries: Tries, desk: &mut dyn Desk) {
        let line = overlay_model::one_line(&words);
        if line.len() > MOST_LINE { self.say(Says::Walk, PASTE, true, desk); return; }
        let Some(window) = self.project_window() else { self.picks_wait_for(WAITS_FOR[0], tries, desk); return };
        self.is_sending = true;
        if tries.left == MOST_TRIES { self.say(Says::Walk, "Sending picks...", false, desk); }
        let ask = self.ask_project.clone();
        self.work(move || Ok(ask(window, &line, Some(&project)).0), move |c, d, done| {
            c.is_sending = false;
            // Other picks came in the meantime, and are on their way themselves.
            let is_old = tries.turn != c.picks_turn;
            // Left in the box they are in the chat's hands too: sending them again would give them twice.
            if matches!(done, Ok(Asked::Sent | Asked::Left)) && c.waiting.as_ref().is_some_and(|w| w.1 == words) { c.waiting = None; c.redraw_menus(); }
            match done {
                Ok(Asked::Sent) => c.say(Says::Walk, "Picks sent", true, d),
                Ok(Asked::Left) => c.say(Says::Walk, "Look in the chat box", true, d),
                _ if is_old => {}
                Ok(Asked::Elsewhere) => c.picks_wait_for(WAITS_FOR[0], tries, d),
                Ok(Asked::Draft) => c.picks_wait_for(WAITS_FOR[1], tries, d),
                Ok(Asked::Many) => c.picks_wait_for(WAITS_FOR[2], tries, d),
                // The page can still be loading. But a box that keeps failing is not written in again and again.
                Ok(Asked::No) if tries.fails < MOST_FAILS => c.picks_later(Tries { fails: tries.fails + 1, ..tries }, d),
                _ => c.say(Says::Walk, PASTE, true, d),
            }
        });
    }
    fn open_new(&mut self, on: Says, link: Result<String, Trouble>, desk: &mut dyn Desk) {
        let words = match link.map(Page::Web) { Ok(page) if (self.open)(&page) => "Press Enter there".to_string(), Err(t) if t.0 == actions::menu::OPEN_A_CHAT => t.0, _ => DIDNT_WORK.into() };
        self.say(on, &words, true, desk);
    }

    fn start_new(&mut self, desk: &mut dyn Desk) {
        if !self.says.new.is_empty() { return; }
        self.check_open();
        from_menus(&self.state.choices, &mut self.choices);
        let Some(here) = self.here().filter(|c| c.saved_at.is_some() && c.folder.as_ref().is_some_and(|f| !f.is_empty())).cloned() else { let words = self.no_chat(); self.say(Says::New, words, true, desk); return };
        self.say(Says::New, "Writing note...", false, desk);
        let (choices, files) = (self.choices.clone(), self.side.shot.files.clone());
        self.work(move || actions::menu::continue_with_new(Some(&here), &choices, &files), |c, d, link| c.open_new(Says::New, link, d));
    }

    fn start_project(&mut self, desk: &mut dyn Desk) {
        if !self.says.project.is_empty() || self.is_sending { return; }
        self.check_open();
        self.close(Menu::Project, desk);
        from_menus(&self.state.choices, &mut self.choices); // Also what is still being typed.
        let text = ask::project_start(&self.choices);
        let mut copy = |c: &mut Core, words: &str| { let is_fine = desk.copy(&text).is_ok(); c.say(Says::Project, if is_fine { words } else { DIDNT_WORK }, true, desk); is_fine };
        let is_begun = match self.choices.start.as_str() {
            "Copy" => copy(self, "Copied, paste it in"),
            "Open chat" => { let is_here = self.here().is_some(); self.send_own(text, Says::Project, desk); is_here }
            _ => {
                let Some(window) = self.window else { let words = self.no_chat(); self.say(Says::Project, words, true, desk); return };
                if !(self.open)(&Page::Web(PROJECTS_PAGE.into())) { copy(self, "Copied, paste it in"); return; }
                let (make, new) = (self.make_project.clone(), NewProject { name: ask::project_name(&self.choices), goal: self.choices.idea.trim().into(), rules: ask::project(&self.choices), line: ask::project_line(&self.choices), prompt: text });
                self.say(Says::Project, "Making it...", false, desk);
                self.work(move || Ok((make(window, &new), new)), |c, d, done| {
                    let Ok((made, new)) = done else { c.say(Says::Project, DIDNT_WORK, true, d); return };
                    if made == Made::Started { c.say(Says::Project, "Project started", true, d); } else {
                        // The words are ready to paste, and what was filled in stays in the menu until a project is there.
                        let is_copied = d.copy(&new.prompt).is_ok();
                        c.say(Says::Project, match made { _ if !is_copied => DIDNT_WORK, Made::NoPrompt => "Copied, paste it there", _ => "Copied, make it there" }, true, d);
                    }
                    if matches!(made, Made::Started | Made::NoPrompt) { c.forget_project(&new.goal); }
                });
                return;
            }
        };
        // The next project is another one.
        if is_begun { self.forget_project(&self.choices.idea.trim().to_string()); }
    }
    /// What was filled in for a project that is there now. Words typed since then are for the next one, and stay.
    fn forget_project(&mut self, goal: &str) {
        let c = &mut self.state.choices;
        if c.idea.trim() != goal { return; }
        c.idea.clear();
        c.project_name.clear();
        self.keep_choices();
        if self.is_drawing(Menu::Project) { self.redraw_menus(); }
    }

    // ---- Sending quietly to a project ----

    fn road(&self) -> Road { Road { links: self.quiet.all().to_vec(), vault: self.vault, fire: self.fire.clone(), ask: self.ask_project.clone(), here: self.project_here.clone() } }
    fn say_quiet(&mut self, words: impl Into<String>) { self.state.quiet_words = words.into(); if self.is_drawing(Menu::Mine) { self.redraw_menus(); } }
    /// The token is no longer good: told where a new one can be made.
    fn tell_refused(&mut self, project: &str) { if let Some(l) = self.quiet.of(project) { let words = format!("Claude no longer takes the token for {}. Open that project and set it up again.", l.name); self.say_quiet(words); } }

    /// The project on screen is the one that what is copied next belongs to, so it is looked up first.
    fn link_project(&mut self) {
        self.check_open();
        let Some(window) = self.project_window().filter(|_| self.here().is_none()) else { self.say_quiet("Open the project's main chat first."); return };
        let (here, names) = (self.project_here.clone(), self.side.names.as_ref().and_then(|n| n.first().cloned()));
        self.work(move || Ok(here(window)), move |c, d, project| {
            let Ok(Some(project)) = project else { c.say_quiet("Open the project's main chat first."); return };
            let (at, name) = (time::now(), names.map(|n| overlay_model::one_line(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Project".into()));
            c.setup = Some(Setup { project, name, task: None, token: None, is_asked: false, at });
            c.watch_picks(d);
            c.after(SETUP_FOR as u64, d, move |c, d| if c.setup.as_ref().is_some_and(|s| s.at == at) { c.setup = None; c.watch_picks(d); c.say_quiet("The setup took too long, so it stopped. Start it again."); });
            c.say_quiet("");
        });
    }
    /// Has Claude make the task. This is the person's own message, in that project only.
    fn ask_task(&mut self) {
        let (Some(window), Some(project)) = (self.window, self.setup.as_ref().map(|s| s.project.clone())) else { return };
        if self.is_sending { return; }
        self.is_sending = true;
        self.say_quiet("Asking...");
        let ask = self.ask_project.clone();
        self.work(move || Ok(ask(window, &quiet::setup(), Some(&project)).0), |c, d, done| {
            c.is_sending = false;
            let is_sent = matches!(done, Ok(Asked::Sent));
            if let Some(s) = &mut c.setup { s.is_asked = is_sent; }
            c.say_quiet(match done {
                Ok(Asked::Sent) => "", Ok(Asked::Elsewhere) => "Open that project's main chat first, then try again.", Ok(Asked::Draft) => "There is something in the chat box. Send or clear it, then try again.",
                Ok(Asked::Many) => "Show only one chat, then try again.", Ok(Asked::Left) => "The words are in the chat box. Send them there.",
                _ => if d.copy(&quiet::setup()).is_ok() { "Couldn't send it. It's copied: paste it in the project's main chat." } else { DIDNT_WORK },
            });
        });
    }
    /// One of the two came in, or both. With both, the project is linked.
    fn take_fire(&mut self, task: Option<String>, token: Option<Token>, desk: &mut dyn Desk) {
        let Some(s) = &mut self.setup else { return };
        if let Some(t) = task {
            // Two tasks look alike on that page, and words for one project must not go to another.
            if let Some(other) = self.quiet.all().iter().find(|l| l.task == t && l.project != s.project) { let words = format!("That Fire URL is of the task of {}. Open the task of {}.", other.name, s.name); (s.task, s.token) = (None, None); self.say_quiet(words); return; }
            // A token is only good for the task it was made for.
            if s.task.as_ref().is_some_and(|now| *now != t) { s.token = None; }
            s.task = Some(t);
        }
        if token.is_some() { s.token = token; }
        let (Some(task), Some(token)) = (s.task.clone(), &s.token) else {
            let words = if s.task.is_some() { "Now the token" } else { "Now the Fire URL" };
            self.say(Says::Own, words, true, desk);
            self.say_quiet("");
            return;
        };
        let kept = (self.vault.seal)(token.bare()).map_or(Kept::No, |sealed| self.quiet.keep(quiet::Link { project: s.project.clone(), name: s.name.clone(), task, sealed }));
        if kept != Kept::Yes { self.say_quiet("Windows couldn't keep the token. Try again."); return; }
        let name = std::mem::take(&mut s.name);
        self.setup = None;
        self.watch_picks(desk);
        self.say(Says::Own, "Project linked", true, desk);
        self.say_quiet(format!("{name} is linked. Send a test to see if it works."));
    }
    fn try_link(&mut self, project: String) {
        if self.is_sending { return; }
        self.is_sending = true;
        self.say_quiet("Sending a test...");
        let road = self.road();
        self.work(move || Ok(road.send(None, quiet::TRY, None, Some(&project))), |c, _, done| {
            c.is_sending = false;
            match done {
                Ok(r) if r.is_refused => c.tell_refused(&r.project),
                Ok(r) => c.say_quiet(match r.way { Way::Quiet => "Claude took it. Look in the project's main chat: it can take half a minute to show.", Way::Unsure => "No answer came. Look in the project's main chat before you try again.", _ => "It didn't go. Check your internet, or try again later: Claude takes 30 an hour." }),
                Err(_) => c.say_quiet(DIDNT_WORK),
            }
        });
    }
    /// What a button says after its words went to a project. `line` is what was to be typed: ready to paste when that failed.
    fn end_reach(&mut self, on: Says, r: &Reached, line: &str, nowhere: &str, desk: &mut dyn Desk) {
        self.is_sending = false;
        if r.is_refused { self.tell_refused(&r.project); }
        let words = match r.way {
            Way::Quiet | Way::Typed(Asked::Sent) => "Sent to Claude",
            Way::Unsure => "Maybe sent, look there",
            Way::Typed(Asked::Elsewhere) | Way::None => nowhere,
            Way::Typed(Asked::Draft) => "Chat box isn't empty",
            Way::Typed(Asked::Many) => "Show only one chat",
            Way::Typed(Asked::Left) => "Look in the chat box",
            Way::Typed(Asked::No) => if desk.copy(line).is_ok() { "Copied, paste it in" } else { DIDNT_WORK },
        };
        self.say(on, words, true, desk);
    }

    // ---- Progress reports ----

    /// Asks the open chat for one, once.
    fn start_report(&mut self, desk: &mut dyn Desk) {
        if !self.says.report.is_empty() || self.is_sending { return; }
        self.check_open();
        let wish = self.wish();
        // The main chat of a project is not one of the chats that are read here.
        if let (None, Some(window)) = (self.here(), self.project_window()) { let line = wish.line(false); return self.report_in_project(window, line, None, desk, |_, _, _| {}); }
        self.send_own(wish.words(), Says::Report, desk);
    }
    /// How the person set up their reports.
    fn wish(&self) -> Wish {
        let c = &self.state.choices;
        Wish { template: c.report.clone(), extra: c.report_extra.clone(), own: c.report_own.clone(), is_new_only: c.is_new_only, is_skipping: c.is_skipping, most_used: c.wait_at.trim_end_matches('%').parse().unwrap_or(0) }
    }
    /// Sends a line to the main chat of the project on screen, or of `only` that one: quietly when it is linked, else typed. `after` gets how it went, and the project's id or "".
    fn report_in_project(&mut self, window: u64, line: String, only: Option<String>, desk: &mut dyn Desk, after: impl FnOnce(&mut Core, Way, &str) + Send + 'static) {
        self.is_sending = true;
        self.say(Says::Report, "Sending...", false, desk);
        let (road, is_for_one) = (self.road(), only.is_some());
        self.work(move || Ok((road.send(Some(window), &line, Some(&line), only.as_deref()), line)), move |c, d, done| {
            let Ok((r, line)) = done else { c.is_sending = false; c.say(Says::Report, DIDNT_WORK, true, d); return };
            after(c, r.way, &r.project);
            let nowhere = if is_for_one { "Open that project first" } else { c.no_chat() };
            c.end_reach(Says::Report, &r, &line, nowhere, d);
            if c.is_drawing(Menu::Report) { c.redraw_menus(); }
        });
    }
    /// Asks the open chat for its to-do list, or only what changed on it.
    fn ask_todo(&mut self, is_whole: bool, desk: &mut dyn Desk) {
        if !self.says.report.is_empty() || self.is_sending { return; }
        self.check_open();
        let words = self.here().map_or_else(todo::first, |c| if is_whole { todo::first() } else { self.todos.words(&c.id) });
        let (at, is_whole) = (time::now(), words == todo::first());
        self.send_own_then(words, Says::Report, desk, move |c, chat| { if is_whole { c.todos.asked(chat, at); } if c.is_drawing(Menu::Report) { c.redraw_menus(); } });
    }
    /// From now on the open chat is asked again and again, also while another one is on screen.
    fn start_asking(&mut self, every: Ms, desk: &mut dyn Desk) {
        self.check_open();
        if let (None, Some(window)) = (self.here(), self.project_window()) { return self.start_in_project(window, every); }
        let Some((chat, title)) = self.here().map(|c| (c.id.clone(), c.title.clone())) else { let words = self.no_chat(); self.say(Says::Report, words, true, desk); return };
        self.keep_asking(Schedule { chat, title, every, wish: self.wish(), ..Default::default() }, desk);
    }
    fn keep_asking(&mut self, new: Schedule, desk: &mut dyn Desk) {
        if !self.schedules.start(new, time::now()) { self.say(Says::Report, DIDNT_WORK, true, desk); }
        self.is_bar_old = true;
        self.ask_by_schedule(desk);
    }
    /// The main chat of the project on screen. Its line is typed each time, as there is no other way in.
    fn start_in_project(&mut self, window: u64, every: Ms) {
        let (title, wish) = (self.side.names.as_ref().and_then(|n| n.first()).cloned().unwrap_or_default(), self.wish());
        let here = self.project_here.clone();
        self.work(move || Ok(here(window)), move |c, d, project| {
            let Ok(Some(chat)) = project else { let words = c.no_chat(); c.say(Says::Report, words, true, d); return };
            c.keep_asking(Schedule { chat, title, every, wish, is_in_project: true, ..Default::default() }, d);
            if c.is_drawing(Menu::Report) { c.redraw_menus(); }
        });
    }
    /// It stays on the list until Claude was really told.
    fn stop_in_project(&mut self, project: String, desk: &mut dyn Desk) {
        let Some(window) = self.project_window().filter(|_| !self.is_sending) else { return };
        self.report_in_project(window, reports::turn_off(), Some(project), desk, |c, way, project| if matches!(way, Way::Quiet | Way::Typed(Asked::Sent)) { c.schedules.drop_project(project); });
    }
    /// Asks the chat whose time has come, one at a time. Nobody pressed anything, so nothing is copied when it can't be sent: it is tried again later.
    fn ask_by_schedule(&mut self, desk: &mut dyn Desk) {
        if self.is_sending || self.is_quitting || self.is_alone || self.is_replaced { return; }
        let Some(s) = self.schedules.due(&self.side.shot, |chat| self.side.is_at_max(chat), time::now()) else { return };
        if s.is_in_project { let s = s.clone(); return self.ask_project_by_schedule(s); }
        let (chat, at) = (s.chat.clone(), time::now());
        let text = if s.wish.is_new_only && !s.wish.is_own() { self.todos.words(&chat) } else { s.wish.words() };
        let is_whole = text == todo::first();
        let was_busy = self.side.shot.chats.iter().any(|c| c.id == chat && c.is_busy);
        if self.talk.send(&chat, &text, Kind::Own).is_err() { self.schedules.asked(&chat, false, was_busy, time::now()); return; }
        self.say(Says::Report, "Asking...", false, desk);
        self.wait_taken(Wait::default(), desk, Box::new(move |c, d, is_sent| {
            c.schedules.asked(&chat, is_sent, was_busy, time::now());
            if is_sent && is_whole { c.todos.asked(&chat, at); }
            c.say(Says::Report, if is_sent { "Asked" } else { "Asks again soon" }, true, d);
            if c.is_drawing(Menu::Report) { c.redraw_menus(); }
        }));
    }
    /// Only while the project's main chat is on screen with an empty box. Until then its time stays, and that is looked at again after a while.
    fn ask_project_by_schedule(&mut self, s: Schedule) {
        self.schedules.hold(&s.chat, Waits::Project, time::now());
        if s.held.is_none_or(|h| h.0 != Waits::Project) && self.is_drawing(Menu::Report) { self.redraw_menus(); }
        // With a Code chat on screen it surely isn't there.
        let Some(window) = self.project_window().filter(|_| self.here().is_none()) else { return };
        let here = self.project_here.clone();
        self.work(move || Ok(here(window)), move |c, _, project| {
            // The person may have stopped it, or pressed something, meanwhile.
            if project.ok().flatten().as_ref() != Some(&s.chat) || c.is_sending || c.schedules.of(&s.chat).is_none_or(|now| now.next > time::now()) { return; }
            c.type_in_project(window, s);
        });
    }
    fn type_in_project(&mut self, window: u64, s: Schedule) {
        // One that Claude keeps for this project since version 29 would report as well.
        let is_double = self.schedules.projects.iter().any(|p| p.project == s.chat);
        let line = format!("{}{}", if is_double { reports::turn_off() + " " } else { String::new() }, s.wish.line(s.asked > 0));
        let (ask, project) = (self.ask_project.clone(), s.chat);
        self.is_sending = true;
        self.work(move || Ok((ask(window, &line, Some(&project)).0, project)), move |c, d, done| {
            c.is_sending = false;
            let Ok((asked, project)) = done else { return };
            let now = time::now();
            match asked {
                // Left in the box it is in the person's hands: typed again, it would be there twice.
                Asked::Sent | Asked::Left => {
                    c.schedules.asked(&project, true, false, now);
                    if is_double && asked == Asked::Sent { c.schedules.drop_project(&project); }
                    c.say(Says::Report, if asked == Asked::Sent { "Asked" } else { "Look in the chat box" }, true, d);
                }
                Asked::Elsewhere => c.schedules.hold(&project, Waits::Project, now),
                Asked::Draft => c.schedules.hold(&project, Waits::Draft, now),
                Asked::Many => c.schedules.hold(&project, Waits::Many, now),
                Asked::No => { c.schedules.asked(&project, false, false, now); c.say(Says::Report, "Asks again soon", true, d); }
            }
            if c.is_drawing(Menu::Report) { c.redraw_menus(); }
        });
    }
    fn asks(&self) -> Vec<menus::Asks> {
        let (now, here) = (time::now(), self.here().map(|c| &c.id));
        let project = if here.is_none() { self.side.names.as_ref().and_then(|n| n.first()) } else { None };
        self.schedules.all.iter().map(|s| menus::Asks {
            is_here: if s.is_in_project { !s.title.is_empty() && project == Some(&s.title) } else { here == Some(&s.chat) }, chat: s.chat.clone(), title: if s.is_in_project && s.title.is_empty() { "A project".into() } else { s.title.clone() }, every: s.every, next: actions::local::Local::of(s.next).0,
            waits: if s.next > now { "" } else { match Schedules::waits(s, &self.side.shot, self.side.is_at_max(&s.chat), now) {
                Waits::No => "asking now", Waits::Chat => "waits until the chat is open", Waits::Person => "waits for your answer there", Waits::Limit => "waits for your limit to reset", Waits::Max => "waits, the chat is at its max",
                Waits::Project => "waits until it's on screen", Waits::Draft => "waits for an empty chat box", Waits::Many => "waits, two chats on screen",
            } }.into(), is_by_claude: false,
        }).chain(self.schedules.projects.iter().map(|p| menus::Asks { chat: p.project.clone(), title: if p.title.is_empty() { "A project".into() } else { p.title.clone() }, every: p.every, is_by_claude: true, ..Default::default() })).collect()
    }

    // ---- Save points ----

    fn start_save(&mut self, desk: &mut dyn Desk) {
        if !self.says.save.is_empty() || self.is_busy() { return; } // Not in the middle of a Sync, or the copy would be half old and half new.
        self.check_open();
        let Some(folder) = self.folder() else { let words = self.no_chat(); self.say(Says::Save, words, true, desk); return };
        self.say(Says::Save, "Saving...", false, desk);
        let paths = self.paths.clone();
        self.work(move || SavePoint::save(&paths, &folder, "", None).map(|p| p.left.len()), |c, d, done| {
            c.say(Says::Save, &done.map_or_else(|t| t.0, actions::menu::saved), true, d);
            if c.is_drawing(Menu::Saves) { c.redraw_menus(); }
        });
    }
    fn put_back(&mut self, file: String, desk: &mut dyn Desk) {
        self.check_open();
        let is_same = |s: &SavePoint| s.file == Path::new(&file);
        // The list may have been drawn for another chat than the one open now.
        let folder = self.folder().filter(|f| self.says.save.is_empty() && !self.is_busy() && SavePoint::list(&self.paths, f).iter().any(is_same));
        self.close(Menu::Saves, desk);
        let Some(folder) = folder else { return };
        self.say(Says::Save, "Putting back...", false, desk);
        let paths = self.paths.clone();
        self.work(move || SavePoint::restore(&paths, &folder, Path::new(&file)), |c, d, done| c.say(Says::Save, &done.map_or_else(|t| t.0, actions::menu::put_back), true, d));
    }

    // ---- Sync ----

    fn tell_sync(&mut self, folder: Option<String>, words: String) { self.state.synced = menus::Synced { folder, words, ..Default::default() }; }
    /// What went wrong, or was left alone, is told in the menu.
    fn show_sync(&mut self, opens: bool, desk: &mut dyn Desk) { if self.is_drawing(Menu::Sync) { self.redraw_menus(); } else if opens && self.is_front() { self.toggle(Menu::Sync, By::Itself, desk); } }

    fn chosen(&mut self, choice: menus::Choice, desk: &mut dyn Desk) {
        if !self.says.sync.is_empty() || self.is_busy() { return; }
        self.check_open();
        if self.folder().as_ref() != Some(&choice.folder) || !self.state.has_choice(Some(&choice.folder), &self.sync.url_for(&choice.folder)) { self.close(Menu::Sync, desk); return; }
        let parts: Vec<sync::Part> = choice.parts.into_iter().map(|p| sync::Part { key: p.key, files: p.files, is_taken: p.is_taken, is_new: p.is_new, names: p.names }).collect();
        self.sync.choose(&choice.folder, &parts);
        self.state.choice = None;
        self.start_sync(false, false, desk);
    }

    fn ask_parts(&mut self, folder: String, url: String, parts: Vec<sync::Part>, desk: &mut dyn Desk) {
        self.state.choice = Some(menus::Choice { folder, url, parts: parts.into_iter().map(|p| menus::Part { key: p.key, files: p.files, is_taken: p.is_taken, is_new: p.is_new, names: p.names }).collect() });
        self.say(Says::Sync, "", false, desk);
        self.show_parts(0, desk);
    }
    /// Opens the choice of parts once the app and that chat are in front, and no other menu is open.
    fn show_parts(&mut self, turn: u32, desk: &mut dyn Desk) {
        if self.state.choice.is_none() || turn > 120 { return; }
        let folder = self.folder();
        let is_here = folder.as_ref().is_some_and(|f| self.state.has_choice(Some(f), &self.sync.url_for(f)));
        if is_here && self.is_open(Menu::Sync) && !self.state.is_on_pcs { self.redraw_sheet(); return; }
        // One that was torn off shows it where it is, once nothing is typed in it.
        if is_here && self.is_torn(Menu::Sync) && !self.torn.iter().any(|s| s.menu == Some(Menu::Sync) && s.has_focus()) { self.state.is_on_pcs = false; self.redraw_torn_menus(); return; }
        // Not has_draft alone: any open menu is waited for, but the choice itself does not count.
        if !is_here || !self.is_front() || self.sheet.is_some() || self.state.has_draft() { self.after(1000, desk, move |c, d| c.show_parts(turn + 1, d)); return; }
        self.toggle(Menu::Sync, By::Itself, desk);
    }

    /// `picks`: the person wants to choose the parts anew.
    fn start_sync(&mut self, takes_all: bool, picks: bool, desk: &mut dyn Desk) {
        if !self.says.sync.is_empty() { return; }
        self.check_open();
        // Without a project's own link, it is the link of these buttons.
        let Some((folder, url)) = self.folder().map(|f| { let u = self.sync.url_for(&f); (f, u) }).filter(|f| sync::Repo::parse(&f.1).is_some()) else { self.start_update(self.folder(), false, desk); return };
        if self.is_busy() { return; }
        if self.state.has_choice(Some(&folder), &url) { self.show_parts(0, desk); return; } // Still to be answered.
        self.state.choice = None;
        let step = sync::menu::step(&self.sync, Some(&folder), picks, None);
        let (keep, download) = (self.sync.clone(), self.download.clone());
        if step != sync::menu::Step::TellClaude { self.tell_sync(Some(folder.clone()), String::new()); }
        match step {
            sync::menu::Step::TellClaude => { self.close(Menu::Sync, desk); self.tell_claude(&folder, desk); }
            sync::menu::Step::Look => {
                self.say(Says::Sync, "Looking...", false, desk);
                let to = folder.clone();
                self.work(move || keep.look(&to, picks, &*download), move |c, d, done| match done {
                    Err(t) => { c.tell_sync(Some(folder), t.0); c.say(Says::Sync, DIDNT_WORK, true, d); c.show_sync(true, d); }
                    Ok(Some(parts)) => c.ask_parts(folder, url, parts, d),
                    Ok(None) => {
                        c.say(Says::Sync, "", false, d);
                        // The words are for the chat that was open when Sync was pressed.
                        if c.folder().as_ref() != Some(&folder) || c.sync.url_for(&folder) != url { return; }
                        c.close(Menu::Sync, d);
                        c.tell_claude(&folder, d);
                    }
                });
            }
            sync::menu::Step::Run { asks } => {
                self.say(Says::Sync, "Syncing...", false, desk);
                let (to, paths) = (folder.clone(), self.paths.clone());
                self.work(move || keep.run(&to, takes_all, asks, &*download, &mut |folder: &str, label: &str| {
                    SavePoint::save(&paths, folder, label, None).map(|p| Box::new(move |at: &str, path: &Path| p.holds(at, path)) as sync::Holds)
                }), move |c, d, done| match done {
                    Err(t) => { c.tell_sync(Some(folder), t.0); c.say(Says::Sync, DIDNT_WORK, true, d); c.show_sync(true, d); }
                    Ok(done) => {
                        if let Some(parts) = done.ask { c.ask_parts(folder, url, parts, d); return; }
                        c.state.synced = menus::Synced { folder: Some(folder), words: sync::menu::menu_words(&done), kept: done.kept.clone(), unsafes: done.unsafes.clone() };
                        c.say(Says::Sync, &sync::menu::button_words(&done), true, d);
                        c.show_sync(!done.kept.is_empty(), d);
                    }
                });
            }
            _ => {}
        }
    }
    fn tell_claude(&mut self, folder: &str, desk: &mut dyn Desk) {
        match self.sync.words(folder) {
            Ok(words) => self.send_own(words, Says::Sync, desk),
            Err(t) => { self.tell_sync(Some(folder.into()), t.0); self.say(Says::Sync, DIDNT_WORK, true, desk); self.show_sync(true, desk); }
        }
    }

    // ---- The overlay's own updates ----

    /// Looks for a newer version, for the red dot. It is installed when Sync is pressed, or at the start if Auto sync is on.
    fn look_for_new(&mut self, is_start: bool, turn: u32, _: &mut dyn Desk) {
        if !self.together.is_first(self.side.app) { return; } // It tells the others.
        let is_first = is_start || !net::update::has_answer(); // Without a network at the start, the first answer counts as the start.
        let published = self.published.clone();
        self.work(move || { let mut n = 0; let is_new = net::update::is_newer(|| published().inspect(|t| n = actions::newer::number(t))); Ok((is_new, n)) }, move |c, d, done| {
            let (is_new, number) = done.unwrap_or_default();
            // The PC may just have woken up, without a network yet.
            if is_start && !net::update::has_answer() && turn < 5 { c.after(60_000, d, move |c, d| c.look_for_new(true, turn + 1, d)); return; }
            if !is_new || c.has_new { return; } // A failed look takes no dot away.
            c.set_new(true);
            if is_first && c.can_update && number != c.bad_version { c.auto_sync(d); }
        });
    }
    fn set_new(&mut self, is: bool) {
        (self.has_new, self.is_bar_old) = (is, true);
        self.together.tell(self.side.app, move |c, _| (c.has_new, c.is_bar_old) = (is, true));
    }
    /// The new version is in place, or was put away again: until all have ended, nothing new is begun.
    fn set_replaced(&mut self, is: bool) { self.is_replaced = is; self.together.tell(self.side.app, move |c, _| c.is_replaced = is); }
    /// Waits while a menu is open, so nothing disappears under the person's hands.
    fn auto_sync(&mut self, desk: &mut dyn Desk) {
        if !self.state.choices.is_auto_sync || !self.has_new { return; }
        if !self.says.sync.is_empty() || self.is_in_hand(true) { self.after(5000, desk, |c, d| c.auto_sync(d)); return; }
        self.start_update(self.folder(), true, desk);
    }
    fn start_update(&mut self, folder: Option<String>, is_auto: bool, desk: &mut dyn Desk) {
        if !self.says.sync.is_empty() { return; }
        if !self.together.begin_update() { self.say(Says::Sync, "Updating already", true, desk); return; }
        self.state.is_on_pcs = false;
        self.tell_sync(folder.clone(), String::new());
        self.say(Says::Sync, "Checking...", false, desk);
        let (update, published, can) = (self.update.clone(), self.published.clone(), self.can_update);
        self.work(move || {
            if can { return update(); }
            // Nothing can be fetched yet, but it can still tell whether there is something.
            if actions::newer::number(&published()?) > net::update::VERSION { Err(Trouble::new("There is a newer version, but this one can't install it by itself yet.")) } else { Ok(false) }
        }, move |c, d, done| {
            if done == Ok(true) { c.say(Says::Sync, "Updating...", false, d); c.set_replaced(true); c.restart(0, d); return; }
            c.together.end_update();
            let is_fine = done.is_ok();
            if is_fine { c.set_new(false); }
            c.tell_sync(folder, done.map_or_else(|t| t.0, |_| "You already have the latest version of the overlay.".into()));
            c.say(Says::Sync, if is_fine { "Latest version" } else { DIDNT_WORK }, true, d);
            c.show_sync(!is_fine && !is_auto, d);
        });
    }
    /// Starts the new version once nothing is being saved or sent, and no menu is open.
    fn restart(&mut self, waited: u32, desk: &mut dyn Desk) {
        match self.all_doing().restart(waited) {
            Restart::Wait => self.after(1000, desk, move |c, d| c.restart(waited + 1, d)),
            Restart::End => self.end_all(desk),
            Restart::StartNew => match { self.put_away(desk); (self.hand_over)() } { None => self.end_all(desk), Some(words) => { self.set_replaced(false); self.together.end_update(); self.say(Says::Sync, words, true, desk); } },
        }
    }
    /// Closes the open menu, which keeps what was typed in it.
    fn put_away(&mut self, desk: &mut dyn Desk) { self.leave_torn(desk); if let Some(id) = self.sheet_id() { self.closed(desk); desk.close_menu(id); } }
    pub(crate) fn end(&mut self, desk: &mut dyn Desk) { self.put_away(desk); desk.quit(); }
    /// The overlays of all apps close, and with them the program.
    fn end_all(&mut self, desk: &mut dyn Desk) { self.together.end(self.side.app); self.end(desk); }
    /// After a mistake halfway: the rest of what other threads sent still has to be done, and a menu that was only half made goes.
    pub fn recover(&mut self) {
        if self.sheet.as_ref().is_some_and(|s| s.menu.is_some() && matches!(s.body, Body::Bar(_))) { self.sheet = None; }
        self.post.waker.wake();
    }
    /// Closes, once no file can be left half written.
    fn quit(&mut self, desk: &mut dyn Desk) {
        self.is_quitting = true;
        if self.all_doing().is_busy() { self.after(1000, desk, |c, d| c.quit(d)); } else { self.end_all(desk); }
    }

    /// For checking: opens each menu by itself, one after the other.
    fn try_menu(&mut self, step: usize, desk: &mut dyn Desk) {
        if step > 0 { self.close(MENUS[step - 1], desk); }
        let Some(menu) = MENUS.get(step) else { return };
        self.toggle(*menu, By::Itself, desk);
        self.after(3000, desk, move |c, d| c.try_menu(step + 1, d));
    }
}

/// The open menu, or one that was torn off, by the number its window has.
fn sheet_of<'a>(sheet: &'a mut Option<Sheet>, torn: &'a mut [Sheet], id: MenuId) -> Option<&'a mut Sheet> {
    if id >= TORN { torn.iter_mut().find(|s| s.menu.map(id_of) == Some(id - TORN)) } else { sheet.as_mut().filter(|s| s.menu.map_or(CONTEXT, id_of) == id) }
}

fn key_input(key: platform::Key, held: platform::Held) -> Option<Input> {
    use platform::Key as K;
    use ui::Key as U;
    let key = match key {
        K::Escape => U::Esc, K::Enter => U::Enter, K::Tab => U::Tab, K::Backspace => U::Back, K::Delete => U::Delete, K::Left => U::Left, K::Right => U::Right, K::Up => U::Up, K::Down => U::Down,
        K::Home => U::Home, K::End => U::End, K::PageUp => U::PageUp, K::PageDown => U::PageDown, K::Letter(c) => U::Char(c), K::Digit(d) => U::Char((b'0' + d.min(9)) as char), K::F(n) => U::F(n),
    };
    Some(Input::Key(key, ui::Mods { ctrl: held.ctrl, alt: held.alt, shift: held.shift }))
}

/// The menus have plain data of their own; the file is kept by the actions.
fn to_menus(c: &actions::Choices) -> menus::Choices {
    menus::Choices {
        count: c.count.clone(), level: c.level.clone(), picked: c.picked.clone(), walk_extra: c.walk_extra.clone(), is_remembering: c.is_remembering,
        look: c.look.clone(), is_short: c.is_short, is_plain: c.is_plain, has_colors: c.has_colors, help: c.help.clone().map(|h| menus::Help { count: h.count, model: h.model }), detail: c.detail.clone(), agents: c.agents.clone(), action: c.action.clone(), new_extra: c.new_extra.clone(),
        idea: c.idea.clone(), project_name: c.project_name.clone(), project_prompt: c.project_prompt.clone(), github: c.github.clone(), start: c.start.clone(),
        own: c.own.iter().map(|o| menus::OwnButton { name: o.name.clone(), icon: o.icon.clone(), text: o.text.clone() }).collect(), keys: menus::Keys { chosen: std::array::from_fn(|i| c.keys.chosen(i).into()), ..Default::default() },
        report: c.report.clone(), report_extra: c.report_extra.clone(), report_own: c.report_own.clone(), is_skipping: c.is_skipping, wait_at: c.wait_at.clone(), often: c.often.clone(), unit: c.unit.clone(), hidden: c.hidden.clone(), order: c.order.clone(), is_icons: c.is_icons, is_new_only: c.is_new_only, is_auto_sync: c.is_auto_sync(), touched_auto_sync: false,
    }
}
fn from_menus(m: &menus::Choices, c: &mut actions::Choices) {
    (c.count, c.level, c.picked, c.walk_extra, c.is_remembering) = (m.count.clone(), m.level.clone(), m.picked.clone(), m.walk_extra.clone(), m.is_remembering);
    (c.look, c.is_short, c.is_plain, c.has_colors) = (m.look.clone(), m.is_short, m.is_plain, m.has_colors);
    c.help = m.help.clone().map(|h| actions::choices::Help { count: h.count, model: h.model });
    (c.detail, c.agents, c.action, c.new_extra, c.hidden, c.is_icons) = (m.detail.clone(), m.agents.clone(), m.action.clone(), m.new_extra.clone(), m.hidden.clone(), m.is_icons);
    (c.idea, c.project_name, c.project_prompt, c.github, c.start) = (m.idea.clone(), m.project_name.clone(), m.project_prompt.clone(), m.github.clone(), m.start.clone());
    (c.is_new_only, c.is_skipping, c.report_own, c.wait_at) = (m.is_new_only, m.is_skipping, m.report_own.clone(), m.wait_at.clone());
    (c.report, c.report_extra, c.often, c.unit) = (m.report.clone(), m.report_extra.clone(), m.often.clone(), m.unit.clone());
    c.own = m.own.iter().map(|o| actions::OwnButton { name: o.name.clone(), icon: o.icon.clone(), text: o.text.clone() }).collect();
    for (i, k) in m.keys.chosen.iter().enumerate() { c.keys.set(i, k); }
    c.order = m.order.clone();
    if m.touched_auto_sync { c.set_auto_sync(m.is_auto_sync); }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
