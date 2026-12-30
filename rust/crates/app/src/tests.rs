//! Every button of the joined overlay, on a pretend desk with made-up chats and folders. Nothing real is read, opened or sent.
use super::*;
use overlay_model::Limit;
use overlay_platform::{Button, Combo, Cursor, Face, Held, Key, Rect};
use std::{cell::RefCell, collections::VecDeque, fs, io::Write, rc::Rc, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Mutex}, time::Instant};

#[derive(Default)]
struct Pretend { faces: [Face; 3], out: VecDeque<Event>, open: Option<MenuId>, torn: Vec<(MenuId, i32, i32)>, is_typed: bool, picture: Size, timers: HashMap<TimerId, u64>, copied: String, /** What another program copied. */ pasteboard: Option<String>, combos: Vec<Option<Combo>>, is_paused: bool, is_over: bool, is_held: bool, tip: bool, is_tight: bool, is_hidden: bool, is_watching: bool }
impl Desk for Pretend {
    fn scale(&self) -> f64 { 1.0 }
    fn is_shown(&self) -> bool { !self.is_hidden }
    fn shape(&self, p: Part) -> Option<Shape> { let f = &self.faces[index(p)]; if f.full.is_empty() { None } else if self.is_tight && f.tight.is_some() { Some(Shape::Tight) } else { Some(Shape::Full) } }
    fn part_at(&self, p: Part) -> Option<Rect> { self.shape(p)?; let (l, f) = (match p { Part::Left => 300, Part::Middle => 600, Part::Right => 1500 }, &self.faces[index(p)]); let s = if self.is_tight { f.tight.as_ref().unwrap_or(&f.full).size } else { f.full.size }; Some(Rect::new(l, 9, l + s.w, 9 + s.h)) }
    fn set_part(&mut self, p: Part, f: Face) { self.faces[index(p)] = f; }
    fn set_taken(&mut self, _: Taken) {}
    fn set_cursor(&mut self, _: Cursor) {}
    fn toggle_menu(&mut self, m: MenuId, _: Anchor, _: By) { if self.open == Some(m) { self.close_menu(m); } else { self.out.push_front(Event::MenuOpening { menu: m, most: Size { w: 1900, h: 900 }, is_quick: false }); } }
    // As in the real one: the menu before is told to be closed only after the new one is there.
    fn show_menu(&mut self, m: MenuId, p: Pixels) { assert!(!p.is_empty(), "menu {m} has no picture"); if self.torn.iter().any(|t| t.0 == m) { return; } if self.open != Some(m) { if let Some(b) = self.open.replace(m) { self.out.push_back(Event::MenuClosed { menu: b }); } } self.picture = p.size; }
    fn move_menu(&mut self, _: MenuId, _: Anchor) {}
    fn tear_menu(&mut self, m: MenuId, t: MenuId) -> bool { if self.open != Some(m) { return false; } self.open = None; self.torn.push((t, 0, 0)); true }
    fn move_torn(&mut self, m: MenuId, dx: i32, dy: i32) { let t = self.torn.iter_mut().find(|t| t.0 == m).unwrap(); (t.1, t.2) = (t.1 + dx, t.2 + dy); }
    fn type_torn(&mut self, _: MenuId) { self.is_typed = true; }
    fn drop_torn(&mut self, _: MenuId) { self.is_typed = false; }
    fn close_menu(&mut self, m: MenuId) { self.torn.retain(|t| t.0 != m); if self.open == Some(m) { self.open = None; self.out.push_back(Event::MenuClosed { menu: m }); } }
    fn is_open(&self, m: MenuId) -> bool { self.open == Some(m) }
    fn set_caret(&mut self, _: MenuId, _: Rect) {}
    fn set_tip(&mut self, p: Option<Pixels>) { self.tip = p.is_some(); }
    fn set_timer(&mut self, t: TimerId, a: Duration) { self.timers.insert(t, a.as_millis() as u64); }
    fn stop_timer(&mut self, t: TimerId) { self.timers.remove(&t); }
    fn set_shortcuts(&mut self, c: Vec<Option<Combo>>, p: bool) { self.combos = c; self.is_paused = p; }
    fn hold_log_off(&mut self, h: bool) { self.is_held = h; }
    fn copy(&mut self, t: &str) -> Result<(), Trouble> { self.copied = t.into(); Ok(()) }
    fn paste(&mut self) -> Option<String> { self.pasteboard.clone() }
    fn watch_copies(&mut self, is_on: bool) { self.is_watching = is_on; }
    fn peek(&mut self, start: &str, most: usize) -> Option<String> { self.pasteboard.clone().filter(|t| t.starts_with(start) && t.len() <= most) }
    fn is_dark(&self) -> bool { true }
    fn can_move(&self) -> bool { false }
    fn quit(&mut self) { self.is_over = true; }
}

struct Told(Arc<Mutex<Snapshot>>);
impl Provider for Told { fn app(&self) -> App { App::Claude } fn read(&mut self, _: &[serde_json::Value]) -> Snapshot { self.0.lock().unwrap().clone() } }

/// What went quietly (task, token as it was kept, words), and how the next one ends.
type Quietly = Arc<Mutex<(net::fire::Fired, Vec<(String, String)>)>>;
struct Rig { quietly: Quietly, /** The project on screen, for those that only look. */ project: Arc<Mutex<Option<String>>>, /** How the next line to a project's main chat ends, and those sent. */ asked: Arc<Mutex<(overlay_titlebar::chat::Asked, Vec<(u64, String)>)>>, core: Core, desk: Pretend, dir: PathBuf, folder: PathBuf, opened: Rc<RefCell<Vec<String>>>, shot: Arc<Mutex<Snapshot>>, begun: Rc<RefCell<u32>>, title: Rc<RefCell<String>>, zip: Arc<Mutex<Vec<u8>>>, update: Arc<Mutex<Result<bool, Trouble>>>, /** How the next new project ends, and those that were asked for. */ made: Arc<Mutex<(overlay_titlebar::project::Made, Vec<(u64, overlay_titlebar::project::NewProject)>)>>, walked: Arc<Mutex<Found>> }
impl Drop for Rig { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }

static N: AtomicU32 = AtomicU32::new(0);
fn rig() -> Rig { rig_for(App::Claude, None) }
fn rig_for(app: App, dir: Option<PathBuf>) -> Rig { rig_with(app, dir, Together::default()) }
fn rig_with(app: App, dir: Option<PathBuf>, together: Together) -> Rig {
    let dir = dir.unwrap_or_else(|| std::env::temp_dir().join(format!("overlay-app-{}-{}", std::process::id(), N.fetch_add(1, SeqCst))));
    let folder = dir.join("projects").join("Shop");
    for d in [&folder, &dir.join("data"), &dir.join("home")] { fs::create_dir_all(d).unwrap(); }
    fs::write(folder.join("index.html"), "one").unwrap();
    let talk = dir.join("talk.jsonl");
    fs::write(&talk, "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Make a shop\"}}\n").unwrap();
    let chat = Chat { app, id: "abc".into(), title: "Holiday plan".into(), color: "#4C8DF6".into(), folder: Some(folder.to_string_lossy().into_owned()), saved_at: Some(talk), project: Some("Shop".into()), percent: Some(20), tokens: 5, last_at: time::now(), ..Default::default() };
    let mut shot = Snapshot::default();
    shot.app = app;
    shot.limits.push(Limit { kind: "five_hour".into(), percent: 20.0, resets_at: Some(time::now() + time::HOUR) });
    (shot.chats, shot.known) = (vec![chat.clone()], vec![chat]);
    let shot = Arc::new(Mutex::new(shot));
    let (opened, begun) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(0)));
    let (zip, update) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(Ok(false))));
    let walked = Arc::new(Mutex::new(Found::default()));
    let title = Rc::new(RefCell::new("Holiday plan - Claude".to_string()));
    let (o, b, z, u) = (opened.clone(), begun.clone(), zip.clone(), update.clone());
    let made = Arc::new(Mutex::new((overlay_titlebar::project::Made::Started, vec![])));
    let m = made.clone();
    let asked = Arc::new(Mutex::new((overlay_titlebar::chat::Asked::Sent, vec![])));
    let a = asked.clone();
    let quietly: Quietly = Arc::new(Mutex::new((net::fire::Fired::Sent, vec![])));
    let project = Arc::new(Mutex::new(Some("p1".to_string())));
    let (q, p) = (quietly.clone(), project.clone());
    let turned: fn(&[u8]) -> Option<Vec<u8>> = |b| Some(b.iter().map(|b| b ^ 0x5A).collect());
    let outside = Outside {
        fire: Arc::new(move |task, token, words| { assert_eq!(token.bare(), TOKEN.as_bytes()); let mut q = q.lock().unwrap(); q.1.push((task.into(), words.into())); q.0 }),
        project_here: Arc::new(move |_| p.lock().unwrap().clone()), vault: Vault { seal: turned, open: turned },
        // The project on screen is always "p1".
        ask_project: Arc::new(move |w, line, only| { let mut a = a.lock().unwrap(); if only.is_some_and(|o| o != "p1") { return (overlay_titlebar::chat::Asked::Elsewhere, "p1".into()); } a.1.push((w, line.to_string())); (a.0, if a.0 == overlay_titlebar::chat::Asked::Elsewhere { "" } else { "p1" }.into()) }),
        make_project: Arc::new(move |w, new| { let mut m = m.lock().unwrap(); m.1.push((w, new.clone())); m.0 }),
        app, reader: Box::new(Told(shot.clone())), together, plugin: Arc::new(|_| Ok(())), paths: actions::Paths::below(&dir),
        open: Box::new(move |p| { o.borrow_mut().push(match p { Page::Web(l) => l.clone(), Page::Reveal(p) => format!("reveal {}", p.display()) }); true }),
        title: { let t = title.clone(); Box::new(move |_| t.borrow().clone()) }, is_in_front: Box::new(|_| true), is_shift: Box::new(|| false), watch: Box::new(|_| Box::new(|_| ())),
        download: Arc::new(move |_| { let z = z.lock().unwrap().clone(); if z.is_empty() { Err(Trouble::new("Couldn't reach GitHub")) } else { Ok(z) } }),
        published: Arc::new(|| Ok("1".into())), update: Arc::new(move || u.lock().unwrap().clone()), can_update: true, bad_version: 0,
        hand_over: Box::new(move || { *b.borrow_mut() += 1; None }), stands: Box::new(|| ()), walked: { let w = walked.clone(); Arc::new(move |_| w.lock().unwrap().clone()) }, pcs: None, is_updated: false, tries: false,
    };
    let mut r = Rig { core: Core::new(outside, Waker::from_fn(|| ())), desk: Pretend::default(), dir, folder, opened, shot, begun, title, zip, update, made, walked, asked, quietly, project };
    r.tell(Event::Start);
    r.tell(Event::Window(Some(7)));
    r.look("Holiday plan");
    r.until("the first read", |r| !r.core.side.shot.is_reading);
    r
}
impl Rig {
    fn tell(&mut self, e: Event) {
        self.core.on(e, &mut self.desk);
        while let Some(e) = self.desk.out.pop_front() { self.core.on(e, &mut self.desk); }
    }
    fn look(&mut self, name: &str) { *self.title.borrow_mut() = format!("{name} - Claude"); let l = Look { window: 7, title: self.title.borrow().clone(), is_read: true, wide: 1500, names: vec![name.into()], ..Default::default() }; self.core.looked(l, &mut self.desk); self.tell(Event::Woken); }
    /// One that began before still has the old chats, so it has to be over first.
    fn read(&mut self) { self.until("the read before", |r| !r.core.side.is_reading); self.core.side.shot.is_reading = true; self.tell(Event::Timer(REFRESH)); self.until("a read", |r| !r.core.side.shot.is_reading); }
    fn until(&mut self, what: &str, done: impl Fn(&Rig) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) { assert!(Instant::now() < end, "waited too long for {what}; says {:?}", self.core.says); thread::sleep(Duration::from_millis(3)); self.tell(Event::Woken); }
    }
    /// Lets the timers go off that wait at most this long.
    fn tick(&mut self, most: u64) {
        let mut due: Vec<TimerId> = self.desk.timers.iter().filter(|t| *t.0 >= FIRST_LATER && *t.1 <= most).map(|t| *t.0).collect();
        due.sort();
        for id in due { self.desk.timers.remove(&id); self.tell(Event::Timer(id)); }
    }
    /// A real click on a button in the title bar.
    fn click(&mut self, part: Part, id: impl Into<ui::Id>, button: Button) {
        let id = id.into();
        let shape = self.desk.shape(part).unwrap_or_else(|| panic!("{part:?} is out of sight"));
        let r = self.core.view(part, shape).rect_of(id).unwrap_or_else(|| panic!("no {id:?}"));
        let (x, y, on, at) = ((r.l + r.r) / 2, (r.t + r.b) / 2, Place::Part(part, shape), 1_000_000 * N.fetch_add(1, SeqCst));
        for what in [Mouse::Move { x, y }, Mouse::Down { x, y, button, at }, Mouse::Up { x, y, button, at }] { self.tell(Event::Mouse { on, what }); }
    }
    fn press(&mut self, menu: Menu) { let (row, id) = ui::row_of(menu, self.core.shown(), &self.core.order()); let id = if matches!(menu, Menu::Mine | Menu::Settings | Menu::Logistics | Menu::Usage) { id } else { ui::Id([("bar walk", "bar walk arrow"), ("bar new", "bar new arrow"), ("bar project", "bar project arrow"), ("bar report", "bar report arrow"), ("bar save", "bar save arrow"), ("bar sync", "bar sync arrow")].iter().find(|p| p.0 == id.0).map_or(id.0, |p| p.1), 0) }; self.click(row_part(row), id, Button::Left); }
    /// Where a button is on the screen.
    fn spot(&self, item: Item) -> Rect { let part = row_part(self.core.order().row_of(item)); let (at, r) = (self.desk.part_at(part).unwrap(), self.core.view(part, self.desk.shape(part).unwrap()).rect_of(item.id()).unwrap()); Rect::new(at.l + r.l, at.t + r.t, at.l + r.r, at.t + r.b) }
    /// Holds a button at its left end and moves the pointer to there on the screen, in a few steps, as one does by hand.
    fn drag(&mut self, item: Item, x: i32, y: i32) -> (Place, i32, i32) {
        let part = row_part(self.core.order().row_of(item));
        let (on, at, s) = (Place::Part(part, self.desk.shape(part).unwrap()), self.desk.part_at(part).unwrap(), self.spot(item));
        let (fx, fy) = (s.l + 10, s.t + 12);
        self.tell(Event::Mouse { on, what: Mouse::Move { x: fx - at.l, y: fy - at.t } });
        self.tell(Event::Mouse { on, what: Mouse::Down { x: fx - at.l, y: fy - at.t, button: Button::Left, at: 1_000_000 * N.fetch_add(1, SeqCst) } });
        for n in 1..=5 { self.tell(Event::Mouse { on, what: Mouse::Move { x: fx + (x - fx) * n / 5 - at.l, y: fy + (y - fy) * n / 5 - at.t } }); }
        (on, x - at.l, y - at.t)
    }
    fn drop_at(&mut self, item: Item, x: i32, y: i32) { let (on, x, y) = self.drag(item, x, y); self.tell(Event::Mouse { on, what: Mouse::Up { x, y, button: Button::Left, at: 5 } }); self.tell(Event::Mouse { on, what: Mouse::Leave }); }
    fn kept_order(&self) -> String { actions::Choices::new(&self.core.paths.choices()).order.join(",") }
    /// The folder of the only walk.
    fn walk(&self) -> std::path::PathBuf { let all: Vec<_> = fs::read_dir(self.folder.join("gallery-walk")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect(); assert_eq!(all.len(), 1); all[0].clone() }
    fn menu(&self) -> Option<Menu> { self.core.sheet.as_ref().and_then(|s| s.menu) }
    fn all(&self) -> String { let s = self.core.sheet.as_ref().expect("no menu is open"); match &s.body { Body::Menu(d) => words(d.view.tree()), Body::List(d) => words(d.view.tree()), Body::Bar(d) => words(d.view.tree()) } }
    /// What the element with these words in the open menu does.
    fn choose(&mut self, words: &str) {
        let Some(Body::Menu(d)) = self.core.sheet.as_ref().map(|s| &s.body) else { panic!("no menu is open for {words}") };
        let action = d.view.tree().unwrap().click(words).unwrap_or_else(|| panic!("no {words} in {}", self.all()));
        self.act(action);
    }
    fn act(&mut self, action: menus::MenuAction) {
        let facts = self.core.sheet.as_ref().unwrap().facts.clone();
        let effects = self.core.state.act(action, &facts);
        self.core.carry_out(effects, &mut self.desk);
        self.tell(Event::Woken);
    }
    fn chats(&self, change: impl Fn(&mut Chat)) { let mut s = self.shot.lock().unwrap(); s.chats.iter_mut().for_each(&change); s.known.iter_mut().for_each(&change); }
}
fn words<A: Clone + PartialEq>(tree: Option<&ui::El<A>>) -> String { tree.unwrap().all().iter().filter_map(|e| e.words()).collect::<Vec<_>>().join(" | ") }

#[test]
fn every_menu_opens_and_closes() {
    let mut r = rig();
    assert!(r.desk.faces.iter().all(|f| !f.full.is_empty()));
    for menu in MENUS { r.press(menu); assert_eq!(r.menu(), Some(menu)); assert_eq!(r.desk.open, Some(id_of(menu))); assert!(r.desk.picture.w > 200 && r.desk.picture.h > 40, "{menu:?} {:?}", r.desk.picture); }
    r.press(MENUS[MENUS.len() - 1]);
    assert_eq!((r.menu(), r.desk.open), (None, None), "a second click closes it");
    r.press(Menu::Usage);
    r.tell(Event::Key { menu: id_of(Menu::Usage), key: platform::Key::Escape, held: Default::default() });
    assert_eq!(r.menu(), None);
    for (n, menu) in [(4, Menu::Logistics), (5, Menu::Usage)] { r.tell(Event::Shortcut(n)); assert_eq!(r.menu(), Some(menu)); }
    r.desk.is_tight = true;
    r.press(Menu::Walk);
    assert_eq!(r.menu(), Some(Menu::Walk), "also without words");
}

#[test]
fn buttons_are_dragged_to_another_place() {
    let mut r = rig();
    // Within the middle: Save point to the front.
    let to = r.spot(Item::Walk).l;
    r.drop_at(Item::Save, to + 3, 20);
    assert_eq!(r.core.order().row(Row::Middle), [Item::Save, Item::Walk, Item::New, Item::Project, Item::Report, Item::Own]);
    assert!(r.spot(Item::Save).r < r.spot(Item::Walk).l);
    assert_eq!((r.core.says.save.as_str(), r.menu(), r.desk.tip), ("", None, false), "that was no click");
    assert_eq!(r.kept_order(), "Sync,|,Save point,GalleryWalk,Continue with New,New project,Progress report,My overlay buttons,|,Logistics,Usage");
    // To the other rows, before and after what is there.
    let to = r.spot(Item::Sync).l;
    r.drop_at(Item::Usage, to, 20);
    let to = r.spot(Item::Logistics).r;
    r.drop_at(Item::Walk, to + 200, 20);
    assert_eq!((r.core.order().row(Row::Left), r.core.order().row(Row::Right)), (&[Item::Usage, Item::Sync][..], &[Item::Logistics, Item::Walk][..]));
    // They do the same as before, with words and without.
    for is_tight in [false, true] { r.desk.is_tight = is_tight; for menu in MENUS { r.press(menu); assert_eq!(r.menu(), Some(menu), "{menu:?}"); } }
    r.desk.is_tight = false;
    r.tell(Event::Key { menu: id_of(Menu::Report), key: platform::Key::Escape, held: Default::default() });
    r.click(Part::Middle, "bar save", Button::Left);
    assert_eq!(r.core.says.save, "Saving...");
    r.click(Part::Right, "bar walk", Button::Left);
    assert!(!r.core.says.walk.is_empty() && r.desk.faces[0].usual_width.is_some(), "what a button says for a moment pushes no row away, wherever it is");
    r.until("the save", |r| r.core.says.save == "Saved");
    // After a new start, and back to the first order.
    let (dir, kept) = (r.dir.clone(), r.kept_order());
    r.dir = PathBuf::from("not this");
    drop(r);
    let mut r = rig_for(App::Claude, Some(dir));
    assert_eq!(r.core.order().names().join(","), kept);
    r.press(Menu::Settings);
    r.choose("Back to the first order");
    assert!(r.core.order() == Order::default() && r.kept_order().is_empty() && !r.all().contains("Back to the first order"));
}

#[test]
fn a_drag_that_is_none() {
    let mut r = rig();
    let first = Order::default();
    let (walk, new, usage) = (r.spot(Item::Walk), r.spot(Item::New), r.spot(Item::Usage));
    // A hand that shakes a little still clicks.
    r.drop_at(Item::Usage, usage.l + 14, usage.t + 14);
    assert_eq!((r.menu(), r.core.order() == first), (Some(Menu::Usage), true));
    r.tell(Event::Key { menu: id_of(Menu::Usage), key: platform::Key::Escape, held: Default::default() });
    // Let go at its own place, or well below the title bar.
    r.drop_at(Item::Walk, walk.r - 4, 20);
    r.drop_at(Item::Walk, new.r, 300);
    assert!(r.core.order() == first && r.core.says.walk.is_empty() && r.kept_order().is_empty() && !r.desk.tip);
    // While it is dragged, there is a picture at the pointer and a mark in the bar, and the right button does nothing.
    let (on, x, y) = r.drag(Item::Walk, new.r, 20);
    assert!(r.desk.tip && r.core.carry.as_ref().unwrap().to == Some(Gap { row: Row::Middle, before: Some(Item::Project) }));
    assert!(r.core.view(Part::Middle, Shape::Full).rect_of("bar mark").is_some());
    r.tell(Event::Mouse { on, what: Mouse::Up { x, y, button: Button::Right, at: 1 } });
    assert!(r.menu().is_none() && r.core.sheet.is_none() && r.desk.tip);
    // The mouse is taken away in the middle of it: all stays as it was, and a later release is no click.
    r.tell(Event::Mouse { on, what: Mouse::Leave });
    r.tell(Event::Mouse { on, what: Mouse::Up { x, y, button: Button::Left, at: 2 } });
    assert!(!r.desk.tip && r.core.carry.is_none() && r.core.order() == first && r.core.says.new.is_empty() && r.core.says.walk.is_empty());
    assert!(r.core.view(Part::Middle, Shape::Full).rect_of("bar mark").is_none());
    // The three dots stay, and a button that is hidden keeps its place.
    r.press(Menu::Settings);
    r.act(menus::MenuAction::TurnShown("Continue with New".into()));
    let project = r.spot(Item::Project);
    r.drop_at(Item::Walk, project.l, 20);
    assert_eq!(r.core.order(), first, "nothing to see has changed");
    r.act(menus::MenuAction::TurnShown("Continue with New".into()));
    assert_eq!(r.core.order().row(Row::Middle)[1], Item::New);
}

#[test]
fn a_row_can_be_emptied_and_filled_again() {
    let mut r = rig();
    for item in [Item::Logistics, Item::Usage] { let to = r.spot(Item::Sync).l; r.drop_at(item, to, 20); }
    assert!(r.desk.faces[0].full.is_empty() && r.desk.part_at(Part::Right).is_none());
    let (on, _, _) = r.drag(Item::Sync, 1530, 20);
    assert!(r.desk.part_at(Part::Right).is_some(), "there is a place to let go of it");
    let at = r.desk.part_at(Part::Left).unwrap();
    r.tell(Event::Mouse { on, what: Mouse::Move { x: 1531 - at.l, y: 11 } });
    r.tell(Event::Mouse { on, what: Mouse::Up { x: 1531 - at.l, y: 11, button: Button::Left, at: 3 } });
    assert_eq!((r.core.order().row(Row::Right), r.core.order().row(Row::Left)), (&[Item::Sync][..], &[Item::Logistics, Item::Usage][..]).to_owned());
}

#[test]
fn typed_words_are_kept_when_another_menu_opens() {
    let mut r = rig();
    r.press(Menu::New);
    r.act(menus::MenuAction::Typed(menus::Slot::NewExtra, "in Dutch".into()));
    r.press(Menu::Walk);
    assert_eq!(actions::Choices::new(&r.core.paths.choices()).new_extra, "in Dutch");
    r.choose("Deep");
    let dir = r.dir.clone();
    r.dir = PathBuf::from("not this");
    drop(r);
    let again = rig_for(App::Claude, Some(dir));
    assert_eq!((again.core.state.choices.level.as_str(), again.core.state.choices.new_extra.as_str()), ("Deep", "in Dutch"), "after a new start");
}

#[test]
fn save_point_and_back() {
    let mut r = rig();
    r.click(Part::Middle, "bar save", Button::Left);
    assert_eq!(r.core.says.save, "Saving...");
    assert!(r.desk.is_held, "logging off waits");
    r.until("the save", |r| r.core.says.save == "Saved");
    fs::write(r.folder.join("index.html"), "two").unwrap();
    r.tick(5000);
    assert_eq!(r.core.says.save, "");
    assert!(!r.desk.is_held);
    r.press(Menu::Saves);
    r.choose("Put back");
    assert_eq!(fs::read_to_string(r.folder.join("index.html")).unwrap(), "two", "one click does nothing yet");
    r.choose("Sure? Click again");
    assert_eq!(r.menu(), None);
    r.until("the way back", |r| r.core.says.save == "Put back");
    assert_eq!(fs::read_to_string(r.folder.join("index.html")).unwrap(), "one");
}

#[test]
fn walk_and_new_chat() {
    let mut r = rig();
    r.click(Part::Middle, "bar walk", Button::Left);
    assert_eq!(r.core.says.walk, "Press Enter there");
    let walk = r.walk();
    assert!(fs::read_to_string(walk.join("walk.md")).unwrap().contains("ready-made") && walk.join("index.html").is_file());
    r.tell(Event::Shortcut(1));
    assert_eq!(r.core.says.new, "Writing note...");
    r.until("the note", |r| r.core.says.new == "Press Enter there");
    assert!(r.folder.join("HANDOFF.md").is_file());
    let opened = r.opened.borrow().clone();
    assert!(opened.len() == 2 && opened.iter().all(|l| l.starts_with("claude://code/new?q=")), "{opened:?}");
    r.click(Part::Middle, "bar walk", Button::Left);
    assert_eq!(r.opened.borrow().len(), 2, "not a second time while it still says something");
}

/// The settings that the page of the only walk got.
fn page_settings(r: &Rig) -> serde_json::Value { let page = fs::read_to_string(r.walk().join("index.html")).unwrap(); serde_json::from_str(page.split("id=\"settings\">").nth(1).unwrap().split("</script>").next().unwrap()).unwrap() }
fn picked(r: &mut Rig, code: &str, id: &str) { r.desk.pasteboard = Some(format!("GalleryWalk picks {code}\n{{\"id\":\"{id}\",\"title\":\"T\",\"build\":[{{\"n\":1,\"name\":\"One\",\"go\":1}}]}}")); r.tell(Event::Copied); }
/// Answers like the mod does, or lets the wait run out.
fn mod_answers(r: &mut Rig, takes: bool) {
    let request: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap()).unwrap();
    let store = r.dir.join("home/.claude/plugins/store");
    fs::create_dir_all(&store).unwrap();
    if takes { fs::write(store.join("usage-button-feed_x.json"), format!("{{\"taken\":\"{}\"}}", request["number"].as_str().unwrap())).unwrap(); }
    for _ in 0..14 { if r.core.is_sending { r.tick(1000); } }
    assert!(!r.core.is_sending);
}

#[test]
fn picks_go_to_the_chat_of_the_walk() {
    let mut r = rig();
    assert!(!r.desk.is_watching, "nothing to look for yet");
    r.chats(|c| c.can_take_prompts = true);
    r.read();
    r.look("Holiday plan");
    r.click(Part::Middle, "bar walk", Button::Left);
    assert!(!r.desk.is_watching, "the walk has not begun");
    mod_answers(&mut r, true);
    assert_eq!((r.core.says.walk.as_str(), r.desk.is_watching), ("Sent to Claude", true));
    let set = page_settings(&r);
    let code = set["code"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 20);
    assert!(!fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap_or_default().contains(&code));
    r.tick(4000);

    r.desk.copied.clear();
    r.desk.pasteboard = Some("my password".into());
    r.tell(Event::Copied);
    picked(&mut r, "ABCDEFGHJKMNPQRSTUVW", "abcdefgh1");
    assert!(r.core.says.walk.is_empty() && r.desk.copied.is_empty() && !r.core.is_sending, "not from a walk");

    // Another chat is on screen by then.
    r.look("Something else");
    picked(&mut r, &code, "abcdefgh1");
    assert_eq!(r.core.says.walk, "Sending picks...");
    let request = fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap();
    assert!(request.contains("\"chat\":\"abc\"") && request.contains("GalleryWalk: my picks") && !request.contains(&code), "{request}");
    assert!(r.desk.copied.starts_with("GalleryWalk: my picks") && !r.desk.copied.contains(&code));
    mod_answers(&mut r, true);
    assert_eq!(r.core.says.walk, "Picks sent");
    assert!(r.core.waiting.is_none());
    picked(&mut r, &code, "abcdefgh1");
    assert_eq!(r.core.says.walk, "Picks came already");

    // The chat doesn't answer: they wait in the menu.
    picked(&mut r, &code, "abcdefgh2");
    mod_answers(&mut r, false);
    assert_eq!(r.core.says.walk, "Paste your picks");
    r.press(Menu::Walk);
    r.choose("Send my picks");
    assert_eq!((r.menu(), r.core.says.walk.as_str()), (None, "Sending picks..."));
    mod_answers(&mut r, true);
    r.press(Menu::Walk);
    assert!(!r.all().contains("Send my picks"));
}

#[test]
fn a_walk_in_a_project() {
    use overlay_titlebar::chat::Asked;
    let mut r = rig();
    r.look("My project");
    let sent = |r: &mut Rig| std::mem::take(&mut r.asked.lock().unwrap().1);
    let press = |r: &mut Rig, end: Asked| { r.asked.lock().unwrap().0 = end; r.click(Part::Middle, "bar walk", Button::Left); assert!(r.core.is_sending && r.core.says.walk == "Sending..."); r.until("the answer", |r| !r.core.is_sending); };
    for (end, says) in [(Asked::Elsewhere, "Open a chat or a project"), (Asked::Draft, "Chat box isn't empty"), (Asked::Many, "Show only one chat")] {
        press(&mut r, end);
        assert_eq!((r.core.says.walk.as_str(), r.desk.is_watching), (says, false));
        sent(&mut r);
        r.tick(4000);
    }
    press(&mut r, Asked::Sent);
    assert_eq!((r.core.says.walk.as_str(), r.desk.is_watching), ("Sent to Claude", true));
    let line = sent(&mut r).remove(0).1;
    assert!(line.starts_with("GalleryWalk, 50 ideas") && line.len() < 260 && !r.folder.join("gallery-walk").exists() && r.opened.borrow().is_empty(), "{line}");
    let code = line.split("(code ").nth(1).unwrap()[..20].to_string();
    r.tick(4000);

    // The picks go to the same project, in one line.
    picked(&mut r, &code, "abcdefgh1");
    assert_eq!(r.core.says.walk, "Sending picks...");
    r.until("the picks", |r| !r.core.is_sending);
    let line = sent(&mut r).remove(0).1;
    assert!(r.core.says.walk == "Picks sent" && r.core.waiting.is_none() && line.starts_with("GalleryWalk: my picks from \"T\".") && !line.contains('\n') && !line.contains(&code), "{line}");

    // Something is in the way: they wait in the menu, and are ready to paste.
    r.asked.lock().unwrap().0 = Asked::Draft;
    picked(&mut r, &code, "abcdefgh2");
    r.until("the answer", |r| !r.core.is_sending);
    assert!(r.core.says.walk == "Empty the chat box" && r.desk.copied.starts_with("GalleryWalk: my picks"));
    // The button tells what they wait for, for as long as it lasts, and they go once nothing is in the way.
    let again = |r: &mut Rig, end: Asked| { r.asked.lock().unwrap().0 = end; sent(r); r.tick(2000); r.until("the next try", |r| !r.core.is_sending); };
    again(&mut r, Asked::Many);
    assert_eq!(r.core.says.walk, "Close the other chat");
    again(&mut r, Asked::Elsewhere);
    assert_eq!(r.core.says.walk, "Open the project's chat");
    r.tick(4000);
    r.until("a try", |r| !r.core.is_sending);
    assert_eq!(r.core.says.walk, "Open the project's chat");
    again(&mut r, Asked::Sent);
    assert!(r.core.says.walk == "Picks sent" && r.core.waiting.is_none() && sent(&mut r).len() == 1);
    // Then it is over.
    again(&mut r, Asked::Sent);
    assert!(sent(&mut r).is_empty());

    // Two presses while they wait: only the last picks go, and once.
    r.asked.lock().unwrap().0 = Asked::Elsewhere;
    for id in ["abcdefgh4", "abcdefgh5"] { picked(&mut r, &code, id); r.until("the answer", |r| !r.core.is_sending); }
    again(&mut r, Asked::Sent);
    r.tick(2000);
    r.until("the rest", |r| !r.core.is_sending);
    assert!(r.core.waiting.is_none() && sent(&mut r).len() == 1);

    // A box that takes nothing is left alone after some tries, and the picks stay in the menu.
    r.asked.lock().unwrap().0 = Asked::No;
    r.tick(4000);
    picked(&mut r, &code, "abcdefgh6");
    r.until("the answer", |r| !r.core.is_sending);
    for _ in 0..3 { assert_ne!(r.core.says.walk, "Paste your picks"); again(&mut r, Asked::No); }
    assert!(r.core.says.walk == "Paste your picks" && r.core.waiting.is_some());
    again(&mut r, Asked::No);
    assert!(sent(&mut r).is_empty());
    r.asked.lock().unwrap().0 = Asked::Sent;
    r.press(Menu::Walk);
    r.choose("Send my picks");
    r.until("the picks again", |r| !r.core.is_sending);
    assert!(r.core.says.walk == "Picks sent" && r.core.waiting.is_none());

    // Another project is on screen: nothing goes there.
    sent(&mut r);
    r.core.walks.add_project("ABCDEFGHJKMNPQRSTUVW", "2026-12-25-a3f1", "p2", time::now());
    picked(&mut r, "ABCDEFGHJKMNPQRSTUVW", "abcdefgh3");
    r.until("no", |r| !r.core.is_sending);
    assert!(r.core.says.walk == "Open the project's chat" && r.core.waiting.is_some() && sent(&mut r).is_empty());
}

const TOKEN: &str = "sk-ant-oat01-made-up-for-a-test-only-0000";
fn fire_url(n: u32) -> String { format!("https://api.anthropic.com/v1/claude_code/routines/trig_01MADEUPFORTEST{n}/fire") }
fn copies(r: &mut Rig, text: &str) { r.desk.pasteboard = Some(text.into()); r.tell(Event::Copied); }
fn quiet_menu(r: &mut Rig) { r.press(Menu::Mine); r.choose("Send without typing (advanced)"); }
/// Links the project on screen, as a person does it.
fn link(r: &mut Rig, n: u32) {
    quiet_menu(r);
    r.choose("Set up the project on screen");
    r.until("the project", |r| r.core.setup.is_some());
    copies(r, &fire_url(n));
    copies(r, TOKEN);
    assert!(r.core.setup.is_none(), "{}", r.core.state.quiet_words);
}

#[test]
fn a_project_is_linked_by_copying() {
    use overlay_titlebar::chat::Asked;
    let mut r = rig();
    r.look("My project");
    copies(&mut r, TOKEN);
    assert!(!r.desk.is_watching && r.core.quiet.all().is_empty(), "nothing is looked at before");
    quiet_menu(&mut r);
    r.choose("Set up the project on screen");
    r.until("the project", |r| r.core.setup.is_some());
    assert!(r.desk.is_watching && r.all().contains("Setting up: My project"));

    r.asked.lock().unwrap().0 = Asked::Draft;
    r.choose("Ask Claude to make it");
    r.until("no", |r| !r.core.is_sending);
    assert!(r.all().contains("something in the chat box") && r.all().contains("Ask Claude to make it"));
    r.asked.lock().unwrap().0 = Asked::Sent;
    r.choose("Ask Claude to make it");
    r.until("yes", |r| !r.core.is_sending);
    let line = r.asked.lock().unwrap().1.pop().unwrap().1;
    assert!(line.contains("Make one scheduled task") || line.contains("make one scheduled task") && !line.contains('\n'));
    assert!(r.all().contains("Asked. Wait"));
    r.choose("Open the page");
    assert_eq!(r.opened.borrow().last().unwrap(), "https://claude.ai/code/routines");

    // Only those two, in any order, and the token goes from the clipboard at once.
    r.desk.copied = "mine".into();
    copies(&mut r, "my password");
    assert!(r.desk.copied == "mine" && r.all().contains("Token, waiting"));
    copies(&mut r, TOKEN);
    assert!(r.desk.copied.is_empty() && r.all().contains("Token, got it") && r.all().contains("Fire URL, waiting") && r.core.says.own == "Now the Fire URL");
    copies(&mut r, &fire_url(1));
    assert!(r.core.setup.is_none() && !r.desk.is_watching && r.core.says.own == "Project linked" && r.all().contains("My project is linked"));
    let kept = fs::read_to_string(r.core.paths.quiet()).unwrap();
    assert!(kept.contains("trig_01MADEUPFORTEST1") && !kept.contains(TOKEN));

    r.choose("Send a test");
    r.until("the test", |r| !r.core.is_sending);
    assert_eq!(r.quietly.lock().unwrap().1, [("trig_01MADEUPFORTEST1".to_string(), actions::quiet::TRY.to_string())]);
    assert!(r.all().contains("Claude took it"));

    // The task of one project is never used for another.
    *r.project.lock().unwrap() = Some("p2".into());
    r.look("Another");
    r.choose("Set up the project on screen");
    r.until("the project", |r| r.core.setup.is_some());
    copies(&mut r, &fire_url(1));
    assert!(r.all().contains("That Fire URL is of the task of My project") && r.core.setup.as_ref().unwrap().task.is_none());
    // Pasted in the box, both at once.
    r.act(menus::MenuAction::Typed(menus::Slot::Fire, format!("{}\n{TOKEN}", fire_url(2))));
    assert!(r.core.setup.is_none() && !r.all().contains(TOKEN));
    assert_eq!(r.core.quiet.of("p2").map(|l| l.task.as_str()), Some("trig_01MADEUPFORTEST2"));
    r.act(menus::MenuAction::Unlink("p2".into()));
    r.choose("Sure? Click again");
    assert!(r.core.quiet.of("p2").is_none() && r.core.quiet.of("p1").is_some());
}

#[test]
fn a_setup_ends_by_itself() {
    let mut r = rig();
    quiet_menu(&mut r);
    r.choose("Set up the project on screen");
    assert!(r.all().contains("main chat first") && r.core.setup.is_none(), "a Code chat is on screen");
    r.look("My project");
    for ends in ["Cancel", ""] {
        r.choose("Set up the project on screen");
        r.until("the project", |r| r.core.setup.is_some());
        copies(&mut r, TOKEN);
        if ends.is_empty() { r.tick(SETUP_FOR as u64); } else { r.choose(ends); }
        assert!(r.core.setup.is_none() && !r.desk.is_watching);
    }
    copies(&mut r, &fire_url(1));
    assert!(r.core.quiet.all().is_empty());
}

#[test]
fn a_linked_project_gets_words_quietly() {
    use net::fire::Fired;
    let mut r = rig();
    r.look("My project");
    link(&mut r, 1);
    r.tell(Event::Key { menu: id_of(Menu::Mine), key: platform::Key::Escape, held: Default::default() });
    let done = |r: &mut Rig| { r.until("the answer", |r| !r.core.is_sending); let all = (std::mem::take(&mut r.quietly.lock().unwrap().1), std::mem::take(&mut r.asked.lock().unwrap().1)); r.tick(5000); (all.0.len(), all.1.len(), all.0.first().map(|q| q.1.clone()).unwrap_or_default()) };
    let ends = [(Fired::Sent, 0, "Sent to Claude"), (Fired::Unsure, 0, "Maybe sent, look there"), (Fired::NotNow, 1, "Sent to Claude"), (Fired::Refused, 1, "Sent to Claude")];
    for (end, typed, says) in ends {
        r.quietly.lock().unwrap().0 = end;
        r.click(Part::Middle, "bar report", Button::Left);
        r.until("the answer", |r| !r.core.is_sending);
        assert_eq!(r.core.says.report, says, "{end:?}");
        let (quiet, line, words) = done(&mut r);
        assert_eq!((quiet, line), (1, typed), "{end:?}: typed only when it surely did not go");
        assert!(!words.is_empty() && r.core.says.report.is_empty());
    }
    assert!(r.core.state.quiet_words.starts_with("Claude no longer takes the token for My project"));

    r.quietly.lock().unwrap().0 = Fired::Sent;
    r.click(Part::Middle, "bar walk", Button::Left);
    let (quiet, line, words) = done(&mut r);
    assert!((quiet, line) == (1, 0) && words.starts_with("GalleryWalk, 50 ideas") && r.desk.is_watching, "its picks are waited for");

    // The person's own buttons, with their lines as they are.
    r.core.send_own("one\ntwo".into(), Says::Own, &mut r.desk);
    assert_eq!(done(&mut r), (1, 0, "one\ntwo".into()));
    r.quietly.lock().unwrap().0 = Fired::NotNow;
    r.core.send_own("one\ntwo".into(), Says::Own, &mut r.desk);
    r.until("the answer", |r| !r.core.is_sending);
    assert_eq!((r.core.says.own.as_str(), r.desk.copied.as_str()), ("Sent to Claude", ""));
    assert_eq!(done(&mut r).1, 1, "typed instead");
}

#[test]
fn an_own_button_in_a_project() {
    use overlay_titlebar::chat::Asked;
    let mut r = rig();
    r.look("My project");
    let press = |r: &mut Rig, text: &str, end| {
        r.asked.lock().unwrap().0 = end;
        r.desk.copied.clear();
        r.core.send_own(text.into(), Says::Own, &mut r.desk);
        r.until("the answer", |r| !r.core.is_sending);
        let all = (r.core.says.own.clone(), std::mem::take(&mut r.asked.lock().unwrap().1), r.desk.copied.clone());
        r.tick(5000);
        all
    };
    let is = |got: (String, Vec<(u64, String)>, String), says: &str, typed: &[&str], copied: &str| {
        assert_eq!((got.0.as_str(), got.1.iter().map(|a| a.1.as_str()).collect::<Vec<_>>(), got.2.as_str()), (says, typed.to_vec(), copied));
    };
    is(press(&mut r, "Run the tests\n", Asked::Sent), "Sent to Claude", &["Run the tests"], "");
    is(press(&mut r, "x", Asked::Draft), "Chat box isn't empty", &["x"], "");
    is(press(&mut r, "x", Asked::No), "Copied, paste it in", &["x"], "x");
    let long = "x".repeat(8001);
    for text in ["one\ntwo", long.as_str()] { is(press(&mut r, text, Asked::Sent), "Sent to Claude", &[text], ""); }
    is(press(&mut r, "one\ntwo", Asked::No), "Copied, paste it in", &["one\ntwo"], "one\ntwo");
    // The chat takes no file: a thread is asked to read it on this PC. When that can't be typed either, it is copied.
    let (says, typed, copied) = press(&mut r, &long, Asked::No);
    assert!(says == "Copied, paste it in" && copied == long && typed.len() == 2 && typed[0].1 == long && typed[1].1.contains("Start a thread"), "{typed:?}");
    assert_eq!(fs::read_to_string(typed[1].1.split('"').find(|s| s.ends_with(".md")).unwrap()).unwrap(), long);
    assert_eq!(press(&mut r, &long, Asked::Left).1.len(), 1, "it may be there already");
    // No project on screen.
    *r.project.lock().unwrap() = None;
    is(press(&mut r, "x", Asked::Elsewhere), "Open a chat or a project", &["x"], "");
    is(press(&mut r, "one\ntwo", Asked::Elsewhere), "Open a chat or a project", &["one\ntwo"], "");
}

#[test]
fn picks_go_quietly_to_a_linked_project() {
    use net::fire::Fired;
    use overlay_titlebar::chat::Asked;
    let mut r = rig();
    r.look("My project");
    link(&mut r, 1);
    let code = "ABCDEFGHJKMNPQRSTUVW";
    r.core.walks.add_project(code, "2026-12-25-a3f1", "p1", time::now());
    // Another project is on screen, and it needs nothing typed.
    *r.project.lock().unwrap() = Some("p2".into());
    r.asked.lock().unwrap().0 = Asked::Elsewhere;
    let gone = |r: &mut Rig| (std::mem::take(&mut r.quietly.lock().unwrap().1), std::mem::take(&mut r.asked.lock().unwrap().1).len());
    let press = |r: &mut Rig, end, id| { r.quietly.lock().unwrap().0 = end; picked(r, code, id); assert_eq!(r.core.says.walk, "Sending picks..."); r.until("the answer", |r| !r.core.is_sending); };
    press(&mut r, Fired::Sent, "abcdefgh1");
    let (quiet, typed) = gone(&mut r);
    assert!(r.core.says.walk == "Picks sent" && r.core.waiting.is_none() && typed == 0 && quiet.len() == 1);
    assert!(quiet[0].1.starts_with("GalleryWalk: my picks from \"T\".") && quiet[0].1.contains('\n') && !quiet[0].1.contains(code), "{}", quiet[0].1);

    // They may have come: never again by themselves, only when the person says so.
    press(&mut r, Fired::Unsure, "abcdefgh2");
    assert_eq!(r.core.says.walk, "Maybe sent, look there");
    r.tick(60_000);
    let (quiet, typed) = gone(&mut r);
    assert!((quiet.len(), typed) == (1, 0) && r.core.waiting.is_some() && !r.core.is_sending);
    r.quietly.lock().unwrap().0 = Fired::Sent;
    r.press(Menu::Walk);
    r.choose("Send my picks");
    r.until("the picks", |r| !r.core.is_sending);
    assert!(r.core.waiting.is_none() && gone(&mut r).0.len() == 1);

    // They surely did not go: typed once that project shows, and not tried quietly again and again.
    press(&mut r, Fired::NotNow, "abcdefgh3");
    r.until("typing", |r| r.core.says.walk == "Open the project's chat");
    r.asked.lock().unwrap().0 = Asked::Sent;
    *r.project.lock().unwrap() = Some("p1".into());
    r.tick(2000);
    r.until("typed", |r| !r.core.is_sending);
    assert!(r.core.says.walk == "Picks sent" && r.core.waiting.is_none());
    assert_eq!(gone(&mut r).0.len(), 1);
}

#[test]
fn picks_of_a_walk_in_a_new_chat() {
    let mut r = rig();
    r.click(Part::Middle, "bar walk", Button::Left);
    assert!(r.desk.is_watching && r.core.says.walk == "Press Enter there");
    let set = page_settings(&r);
    let (code, id) = (set["code"].as_str().unwrap().to_string(), set["walk"].as_str().unwrap().to_string());
    picked(&mut r, &code, "abcdefgh1");
    assert_eq!(r.core.says.walk, "Paste your picks", "no such chat yet");
    assert!(r.desk.copied.starts_with("GalleryWalk: my picks") && r.walk().join("picks.md").is_file());
    let talk = r.dir.join("new.jsonl");
    fs::write(&talk, format!("{{\"type\":\"user\",\"message\":\"Do the GalleryWalk described in gallery-walk/{id}/walk.md\"}}\n")).unwrap();
    { let mut s = r.shot.lock().unwrap(); let new = Chat { id: "new".into(), title: "Walk".into(), saved_at: Some(talk), can_take_prompts: true, ..s.chats[0].clone() }; s.chats.push(new); }
    r.read();
    r.press(Menu::Walk);
    r.choose("Send my picks");
    assert!(fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap().contains("\"chat\":\"new\""));
    mod_answers(&mut r, true);
    assert_eq!(r.core.says.walk, "Picks sent");
}

#[test]
fn marks_on_old_ideas() {
    let mut r = rig();
    fs::create_dir(r.folder.join("gallery-walk")).unwrap();
    fs::write(r.folder.join("gallery-walk/ideas.jsonl"), "{\"walk\":\"Monday\",\"n\":3,\"name\":\"Bells\",\"what\":\"They ring\"}\n").unwrap();
    r.press(Menu::Walk);
    r.choose("Past ideas (1)");
    r.choose("3  Bells");
    assert!(r.all().contains("They ring"));
    r.act(menus::MenuAction::MarkIdea { number: 3, name: "Bells".into(), mark: "no" });
    assert!(r.all().contains("not for me") && fs::read_to_string(r.folder.join("gallery-walk/marks.json")).unwrap().contains("\"no\""));
    r.act(menus::MenuAction::MarkIdea { number: 3, name: "Bells".into(), mark: "" });
    assert!(!r.all().contains("not for me"));
}

#[test]
fn a_guess_before_the_walk() {
    let mut r = rig();
    r.press(Menu::Walk);
    r.tell(Event::Woken);
    assert!(!r.all().contains("About"), "nothing to go by");
    r.press(Menu::Walk);
    let ask = Ask { count: 50, level: "normal".into(), helpers: 0, is_ready_made: true, is_light: false };
    *r.walked.lock().unwrap() = Found { walks: vec![overlay_claude::walks::Walk { ask, at: 0, ms: 6 * time::MINUTE, steps: 10, own: 50_000, own_cost: 1e6, again: 0.0, chat: 20_000 }], chat: None };
    { let mut s = r.shot.lock().unwrap(); s.chats[0].window_cost = 4e6; }
    r.read();
    r.press(Menu::Walk);
    r.until("the guess", |r| r.all().contains("About"));
    assert!(r.all().contains("About 250k tokens, 5% of your 5-hour limit, 6 minutes"), "{}", r.all());
    r.choose("100");
    assert!(r.all().contains("About 275k tokens, 8% of your 5-hour limit, 9 minutes"), "{}", r.all());
    r.choose("Deep");
    assert!(!r.all().contains("About"), "no walk with helpers yet");
}

#[test]
fn a_new_project() {
    use overlay_titlebar::project::{Made, PROJECTS_PAGE};
    let mut r = rig();
    let idea = |r: &Rig| (r.core.state.choices.idea.clone(), actions::Choices::new(&r.core.paths.choices()).idea);
    let end = |r: &mut Rig| { r.until("the project", |r| r.core.says.project != "Making it..."); let says = r.core.says.project.clone(); r.tick(4000); assert_eq!(r.core.says.project, ""); says };
    // One click makes one in the app's own window, and writes nothing in the open chat's folder.
    r.click(Part::Middle, "bar project", Button::Left);
    assert_eq!((r.core.says.project.as_str(), r.opened.borrow().as_slice()), ("Making it...", &[PROJECTS_PAGE.to_string()][..]));
    assert!(crate::outside::may_open(PROJECTS_PAGE));
    r.tell(Event::Shortcut(9));
    assert_eq!(r.opened.borrow().len(), 1, "not a second one while it is being made");
    assert_eq!(end(&mut r), "Project started");
    {
        let made = r.made.lock().unwrap();
        assert!(made.1.len() == 1 && made.1[0].0 == 7 && made.1[0].1.name == "New project" && made.1[0].1.goal.is_empty() && made.1[0].1.prompt.starts_with(overlay_model::PROJECT_PROMPT));
    }
    assert_eq!((fs::read_dir(&r.folder).unwrap().count(), r.desk.copied.as_str()), (1, ""));
    // Filled in under the arrow, with a prompt of the person's own. The next project starts without the name and what it is, but with that prompt.
    r.press(Menu::Project);
    r.act(menus::MenuAction::Typed(menus::Slot::Idea, "a candle shop ".into()));
    r.act(menus::MenuAction::Typed(menus::Slot::ProjectName, "Candles".into()));
    r.act(menus::MenuAction::Typed(menus::Slot::ProjectPrompt, "My way.".into()));
    r.choose("Yes");
    r.choose("Start new project");
    assert_eq!((r.menu(), end(&mut r)), (None, "Project started".into()));
    { let made = &r.made.lock().unwrap().1[1].1; assert!(made.name == "Candles" && made.goal == "a candle shop" && made.prompt.starts_with("My way.\n") && made.prompt.contains("a candle shop") && made.prompt.contains("Put it on GitHub") && made.prompt.starts_with(&made.rules) && made.line.starts_with("Let's start: a candle shop")); }
    assert_eq!((idea(&r), r.core.state.choices.project_name.as_str(), r.core.state.choices.project_prompt.as_str()), (Default::default(), "", "My way."));
    // When the app does not go along, the prompt is ready to paste, and what was filled in stays until there is a project.
    for (made, says, left) in [(Made::No, "Copied, make it there", "a boat"), (Made::Unsure, "Copied, make it there", "a boat"), (Made::NoPrompt, "Copied, paste it there", "")] {
        r.made.lock().unwrap().0 = made;
        r.press(Menu::Project);
        r.act(menus::MenuAction::Typed(menus::Slot::Idea, "a boat".into()));
        r.choose("Start new project");
        assert_eq!((end(&mut r).as_str(), idea(&r).0.as_str()), (says, left));
        assert!(r.desk.copied.contains("a boat"));
    }
    // Copied, to paste it anywhere.
    let before = r.opened.borrow().len();
    r.press(Menu::Project);
    r.choose("Copy");
    r.desk.copied.clear();
    r.choose("Start new project");
    assert!(r.core.says.project == "Copied, paste it in" && r.desk.copied.starts_with("My way.") && r.opened.borrow().len() == before);
    r.tick(4000);
    // To the open chat, and never to another one.
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.press(Menu::Project);
    r.choose("Open chat");
    assert!(r.all().contains("Sends to: Holiday plan"));
    r.act(menus::MenuAction::Typed(menus::Slot::Idea, "a game".into()));
    *r.title.borrow_mut() = "Game - Claude".into();
    r.choose("Start new project");
    assert_eq!((r.core.says.project.as_str(), idea(&r)), ("Open a Code chat first", ("a game".to_string(), "a game".to_string())), "the words are still there");
    r.tick(4000);
    r.look("Holiday plan");
    r.click(Part::Middle, "bar project", Button::Left);
    assert_eq!((r.core.says.project.as_str(), r.core.is_sending, idea(&r)), ("Sending...", true, Default::default()));
    assert!(fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap().contains("a game"));
}

fn request(r: &Rig) -> String { fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap_or_default() }

#[test]
fn a_progress_report() {
    let mut r = rig();
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.press(Menu::Report);
    r.choose("Table");
    r.act(menus::MenuAction::Typed(menus::Slot::ReportExtra, "in Dutch".into()));
    r.choose("Ask once now");
    assert_eq!((r.menu(), r.core.says.report.as_str()), (None, "Sending..."));
    assert!(request(&r).contains("Give me a progress report") && request(&r).contains("columns Task, Status") && request(&r).contains("in Dutch"));
    mod_answers(&mut r, true);
    assert!(r.core.says.report == "Sent to Claude" && r.core.schedules.all.is_empty(), "once is once");
    r.tick(4000);
    // The button itself never starts a schedule.
    r.click(Part::Middle, "bar report", Button::Left);
    assert!(r.core.is_sending && r.core.schedules.all.is_empty());
    mod_answers(&mut r, false);
    assert!(r.core.says.report == "Copied, paste it in" && r.desk.copied.contains("progress report"));
}

#[test]
fn a_progress_report_in_a_project() {
    use overlay_titlebar::chat::Asked;
    let mut r = rig();
    r.chats(|c| c.can_take_own = true);
    r.read();
    // The open chat goes first.
    r.click(Part::Middle, "bar report", Button::Left);
    mod_answers(&mut r, true);
    assert!(r.core.says.report == "Sent to Claude" && r.asked.lock().unwrap().1.is_empty());
    r.tick(4000);
    let _ = fs::remove_file(r.dir.join("home/.claude/usage-button/request.json"));
    r.look("My project");
    let copied = r.desk.copied.clone();
    for (end, says) in [(Asked::Sent, "Sent to Claude"), (Asked::Elsewhere, "Open a Code chat first"), (Asked::Draft, "Chat box isn't empty"), (Asked::Many, "Show only one chat"), (Asked::Left, "Look in the chat box"), (Asked::No, "Copied, paste it in")] {
        r.asked.lock().unwrap().0 = end;
        r.click(Part::Middle, "bar report", Button::Left);
        assert!(r.core.is_sending && r.core.says.report == "Sending...", "a second click does nothing");
        r.click(Part::Middle, "bar report", Button::Left);
        r.until("the answer", |r| !r.core.is_sending);
        assert_eq!(r.core.says.report, says);
        assert_eq!(r.desk.copied != copied, end == Asked::No);
        let sent = std::mem::take(&mut r.asked.lock().unwrap().1);
        assert_eq!(sent, [(7, actions::reports::Wish::default().line(false))]);
        r.tick(4000);
    }
    assert!(request(&r).is_empty() && r.core.schedules.all.is_empty());
}

/// The overlay keeps the time and types the line itself, only while the project's chat can take it.
#[test]
fn a_schedule_in_a_project() {
    use overlay_titlebar::chat::Asked;
    let mut r = rig();
    r.look("My project");
    let sent = |r: &Rig| std::mem::take(&mut r.asked.lock().unwrap().1).into_iter().map(|a| a.1).collect::<Vec<_>>();
    let wish = actions::reports::Wish { is_new_only: true, ..Default::default() };
    // Its time has come, and it is looked at again.
    let again = |r: &mut Rig| { let s = &mut r.core.schedules.all[0]; s.next = s.next.min(time::now() - 1); if let Some(h) = &mut s.held { h.1 = 0; } r.tick(4000); r.read(); };
    // No project on screen: nothing to keep.
    *r.project.lock().unwrap() = None;
    r.press(Menu::Report);
    r.choose("Ask every 30 minutes");
    r.until("the answer", |r| !r.core.says.report.is_empty());
    assert!(r.core.says.report == "Open a Code chat first" && r.core.schedules.all.is_empty());
    r.tick(4000);

    // Something is typed in the box: it waits, says why, and nothing is copied.
    *r.project.lock().unwrap() = Some("p1".into());
    let copied = r.desk.copied.clone();
    for (end, why) in [(Asked::Draft, "waits for an empty chat box"), (Asked::Many, "waits, two chats on screen"), (Asked::Elsewhere, "waits until it's on screen")] {
        r.asked.lock().unwrap().0 = end;
        if r.core.schedules.all.is_empty() { r.choose("Ask every 30 minutes"); } else { again(&mut r); }
        r.until(why, |r| !r.core.is_sending && !r.asked.lock().unwrap().1.is_empty() && r.all().contains(why));
        assert_eq!((sent(&r), r.core.schedules.all[0].asked), (vec![wish.line(false)], 0), "{end:?}");
    }
    assert!(r.all().contains("My project") && r.core.says.report.is_empty() && r.desk.copied == copied);

    // It can take it now.
    r.asked.lock().unwrap().0 = Asked::Sent;
    again(&mut r);
    r.until("the report is asked for", |r| r.core.says.report == "Asked");
    assert_eq!(sent(&r), [wish.line(false)]);
    assert!(r.all().contains("every 30 minutes, next ") && r.all().contains("Change it to every 30 minutes"), "{}", r.all());
    r.tick(4000);
    r.read();
    assert!(!r.core.is_sending && sent(&r).is_empty(), "not before its time");

    // Another project, or a Code chat, is on screen when its time comes: not there.
    *r.project.lock().unwrap() = Some("p2".into());
    again(&mut r);
    thread::sleep(Duration::from_millis(100));
    r.tell(Event::Woken);
    assert!(!r.core.is_sending && sent(&r).is_empty() && r.all().contains("waits until it's on screen"), "{}", r.all());
    // Back again: only what is new, once. Left in the box it is not typed a second time.
    *r.project.lock().unwrap() = Some("p1".into());
    r.asked.lock().unwrap().0 = Asked::Left;
    again(&mut r);
    r.until("the line", |r| r.core.says.report == "Look in the chat box");
    assert!(sent(&r) == [wish.line(true)] && r.core.schedules.all[0].next > time::now());
    // The box does not work: later again, and what was copied stays.
    r.asked.lock().unwrap().0 = Asked::No;
    again(&mut r);
    r.until("the line", |r| r.core.says.report == "Asks again soon");
    assert!(r.desk.copied == copied && r.core.schedules.all[0].next > time::now() + 4 * time::MINUTE);
    sent(&r);

    // Kept after a new start, and stopped without a word to Claude.
    assert_eq!(Schedules::new(&r.core.paths, time::now()).all.len(), 1);
    r.choose("Stop");
    r.read();
    assert!(!r.all().contains("On a schedule") && r.core.schedules.all.is_empty() && sent(&r).is_empty());
}

#[test]
fn reports_as_the_person_wants_them() {
    let mut r = rig();
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.press(Menu::Report);
    r.choose("My own");
    r.act(menus::MenuAction::Typed(menus::Slot::ReportOwn, "Only the weather\nplease".into()));
    r.choose("Never");
    r.choose("Skip a turn when nothing happened");
    r.act(menus::MenuAction::Typed(menus::Slot::Often, "1".into()));
    r.shot.lock().unwrap().limits[0].percent = 99.0;
    r.read();
    r.choose("Ask every minute");
    assert!(r.core.is_sending && request(&r).contains("Only the weather\\nplease") && !request(&r).contains("to-do"), "{}", request(&r));
    mod_answers(&mut r, true);
    let wish = r.core.schedules.all[0].wish.clone();
    assert_eq!((wish.is_skipping, wish.most_used, wish.own.as_str()), (false, 0, "Only the weather\nplease"));
    r.tick(4000);
    // Nothing happened since, and it asks all the same.
    r.core.schedules.all[0].is_answering = false;
    r.core.schedules.all[0].next = time::now() - 1;
    r.read();
    assert!(r.core.is_sending);
}

/// A scheduled task that version 29 had Claude make: it can still be stopped, and does not go on beside a schedule of the overlay.
#[test]
fn a_schedule_that_claude_keeps() {
    use overlay_titlebar::chat::Asked;
    let old = |id: &str| actions::reports::InProject { project: id.into(), title: "My project".into(), every: time::HOUR };
    let mut r = rig();
    r.look("My project");
    let sent = |r: &Rig| std::mem::take(&mut r.asked.lock().unwrap().1).into_iter().map(|a| a.1).collect::<Vec<_>>();
    r.core.schedules.projects = vec![old("p2")];
    r.press(Menu::Report);
    assert!(r.all().contains("every hour, kept by Claude"), "{}", r.all());
    // Stopping goes to that project only, and it stays on the list until Claude was told.
    r.act(menus::MenuAction::StopAsking("p2".into()));
    r.until("the answer", |r| !r.core.is_sending);
    assert!(r.core.says.report == "Open that project first" && sent(&r).is_empty() && r.core.schedules.projects.len() == 1);
    r.tick(4000);
    r.core.schedules.projects = vec![old("p1")];
    for (end, left) in [(Asked::Draft, 1), (Asked::No, 1), (Asked::Sent, 0)] {
        r.asked.lock().unwrap().0 = end;
        r.act(menus::MenuAction::StopAsking("p1".into()));
        r.until("the answer", |r| !r.core.is_sending);
        assert_eq!((r.core.schedules.projects.len(), sent(&r)), (left, vec![actions::reports::turn_off()]), "{end:?}");
        r.tick(4000);
    }
    assert!(!r.all().contains("On a schedule"));

    // One of the overlay takes its place.
    r.core.schedules.projects = vec![old("p1")];
    *r.project.lock().unwrap() = Some("p1".into());
    r.choose("Ask every 30 minutes");
    r.until("the report is asked for", |r| r.core.says.report == "Asked");
    let all = sent(&r);
    assert!(all.len() == 1 && all[0].starts_with(&actions::reports::turn_off()) && all[0].contains("Progress report, please"), "{all:?}");
    assert!(r.core.schedules.projects.is_empty() && r.core.schedules.all.len() == 1);
}

/// A linked project is told quietly to end Claude's schedule, also while another one is on screen.
#[test]
fn a_schedule_of_claude_ends_quietly_in_a_linked_project() {
    use net::fire::Fired;
    let mut r = rig();
    r.look("My project");
    link(&mut r, 1);
    r.tell(Event::Key { menu: id_of(Menu::Mine), key: Key::Escape, held: Held::default() });
    let went = |r: &mut Rig| { r.until("the answer", |r| !r.core.is_sending); let quiet: Vec<_> = std::mem::take(&mut r.quietly.lock().unwrap().1).into_iter().map(|q| q.1).collect(); (quiet, std::mem::take(&mut r.asked.lock().unwrap().1).len()) };
    r.core.schedules.projects = vec![actions::reports::InProject { project: "p1".into(), title: "My project".into(), every: time::HOUR }];
    *r.project.lock().unwrap() = Some("p2".into());
    for (end, left) in [(Fired::Unsure, 1), (Fired::Sent, 0)] {
        r.quietly.lock().unwrap().0 = end;
        r.core.stop_in_project("p1".into(), &mut r.desk);
        assert_eq!(went(&mut r), (vec![actions::reports::turn_off()], 0), "{end:?}");
        assert_eq!(r.core.schedules.projects.len(), left, "{end:?}: on the list until Claude was told");
        r.tick(4000);
    }
}

#[test]
fn a_to_do_list_and_only_what_is_new() {
    use overlay_model::todo::said;
    let mut r = rig();
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.press(Menu::Report);
    r.choose("To-do list");
    r.choose("Make the list");
    assert!(request(&r).contains("Make a to-do list") && r.core.says.report == "Sending...");
    mod_answers(&mut r, true);
    assert!(r.menu() == Some(Menu::Report) && r.all().contains("Claude was asked"), "{}", r.all());
    // Claude's answer is read from the chat's file, and shows in the open menu.
    let at = time::now();
    r.chats(|c| { c.last_at = at; c.said = said("To-do:\n1. [ ] Door\n2. [ ] Lock").into_iter().map(|s| (at, s)).collect(); });
    r.read();
    assert!(r.all().contains("0 of 2 done") && r.all().contains("Door"), "{}", r.all());
    r.tick(4000);
    // The first one of a schedule asks only what changed.
    r.choose("Report");
    r.choose("Ask every 30 minutes");
    assert!(request(&r).contains("Open: 1. Door; 2. Lock.") && !request(&r).contains("Give me a progress report"), "{}", request(&r));
    mod_answers(&mut r, true);
    r.tick(4000);
    // Later Claude ticks one off at the end of its own reply: no need to ask.
    let later = at + time::HOUR;
    r.core.schedules.all[0].is_answering = false;
    r.core.schedules.all[0].next = time::now() - 1;
    r.chats(|c| { c.last_at = later; c.said.push((later, said("To-do done: 1").remove(0))); });
    r.read();
    assert!(!r.core.is_sending && r.core.schedules.all[0].next > time::now());
    assert_eq!(r.core.todos.of("abc").unwrap().left(), 1);
    // It did more, and said nothing of the list.
    r.core.schedules.all[0].next = time::now() - 1;
    r.chats(|c| c.last_at = later + 1);
    r.read();
    assert!(r.core.is_sending && request(&r).contains("Open: 2. Lock."), "{}", request(&r));
    mod_answers(&mut r, true);
    r.choose("To-do list (1)");
    r.choose("Lock");
    assert!(r.all().contains("2 of 2 done"));
}

#[test]
fn progress_reports_on_a_schedule() {
    let mut r = rig();
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.press(Menu::Report);
    r.choose("Hours");
    r.act(menus::MenuAction::Typed(menus::Slot::Often, "2".into()));
    r.choose("Ask every 2 hours");
    assert_eq!((r.menu(), r.core.says.report.as_str()), (Some(Menu::Report), "Asking..."), "it stays open, to show the schedule");
    assert!(r.all().contains("On a schedule") && r.all().contains("every 2 hours, asking now"), "{}", r.all());
    mod_answers(&mut r, true);
    assert_eq!(r.core.says.report, "Asked");
    assert!(r.all().contains("every 2 hours, next ") && r.core.bar().asks == "every 2 hours", "{}", r.all());
    r.tell(Event::Key { menu: id_of(Menu::Report), key: Key::Escape, held: Held::default() });
    r.tick(4000);
    r.read();
    assert!(!r.core.is_sending, "not before its time");

    // Its time comes while another chat is on screen: it still goes to its own.
    r.look("Something else");
    // The report was long done.
    r.core.schedules.all[0].is_answering = false;
    r.core.schedules.all[0].next = time::now() - 1;
    r.chats(|c| c.last_at = time::now() + time::HOUR);
    r.desk.copied.clear();
    r.read();
    assert!(r.core.is_sending && request(&r).contains("\"chat\":\"abc\""));
    mod_answers(&mut r, false);
    assert!(r.desk.copied.is_empty() && r.core.says.report == "Asks again soon", "nobody pressed it, so what was copied stays");
    let next = r.core.schedules.all[0].next - time::now();
    assert!(next > 4 * time::MINUTE && next <= 5 * time::MINUTE);
    r.tick(4000);

    // Little is left of the limit, and then a restart.
    r.shot.lock().unwrap().limits[0].percent = 95.0;
    r.core.schedules.all[0].next = time::now() - 1;
    r.read();
    assert!(!r.core.is_sending);
    r.press(Menu::Report);
    assert!(r.all().contains("waits for your limit to reset"));
    let dir = r.dir.clone();
    r.dir = PathBuf::from("not this");
    drop(r);
    let mut r = rig_for(App::Claude, Some(dir));
    assert_eq!(r.core.schedules.all.len(), 1, "after a new start");
    r.press(Menu::Report);
    r.choose("Stop");
    assert!(!r.all().contains("On a schedule") && r.core.schedules.all.is_empty() && r.core.bar().asks.is_empty());
    assert!(Schedules::new(&r.core.paths, time::now()).all.is_empty());
}

#[test]
fn own_button() {
    let mut r = rig();
    r.press(Menu::Mine);
    r.act(menus::MenuAction::AddStarter(0));
    assert_eq!(r.core.choices.own.len(), 1);
    r.press(Menu::Mine);
    r.click(Part::Middle, ("bar own", 0), Button::Left);
    assert_eq!(r.core.says.own, "Copied, paste it in", "the chat can't take it");
    assert!(r.desk.copied.starts_with("Explain what you just did"));
    r.tick(4000);
    // One that can: it is sent, and as nobody takes it, it is copied after all.
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.desk.copied.clear();
    r.tell(Event::Shortcut(6));
    assert_eq!((r.core.says.own.as_str(), r.core.is_sending), ("Sending...", true));
    for _ in 0..12 { r.tick(1000); }
    assert_eq!((r.core.says.own.as_str(), r.core.is_sending), ("Copied, paste it in", false));
    assert!(!r.desk.copied.is_empty());
}

#[test]
fn a_long_own_button_goes_as_a_file() {
    let mut r = rig();
    let long = "Do this å\n".repeat(1000);
    let request = r.core.paths.home.join(".claude/usage-button/request.json");
    r.chats(|c| c.can_take_own = true);
    r.read();
    r.core.send_own("Short one".into(), Says::Own, &mut r.desk);
    assert!(fs::read_to_string(&request).unwrap().contains("\"Short one\"") && !r.folder.join("overlay-prompts").exists(), "sent as it is");
    for _ in 0..12 { r.tick(1000); }
    r.core.send_own(long.clone(), Says::Own, &mut r.desk);
    assert_eq!((r.core.says.own.as_str(), r.core.is_sending), ("Sending...", true));
    let sent: serde_json::Value = serde_json::from_slice(&fs::read(&request).unwrap()).unwrap();
    let file = sent["text"].as_str().unwrap().split('"').nth(1).unwrap().to_string();
    assert!(sent["chat"] == "abc" && sent["kind"] == "own" && fs::read_to_string(file).unwrap() == long);
    // Nobody takes it: the person gets the whole prompt to paste, not the line.
    r.desk.copied.clear();
    for _ in 0..12 { r.tick(1000); }
    assert!(r.core.says.own == "Copied, paste it in" && r.desk.copied == long);
    // Without a folder for the file it is copied at once.
    r.tick(4000);
    r.desk.copied.clear();
    r.chats(|c| c.folder = None);
    r.read();
    r.core.send_own(long.clone(), Says::Own, &mut r.desk);
    assert!(!r.core.is_sending && r.desk.copied == long);
}

#[test]
fn without_a_chat_nothing_is_sent() {
    let mut r = rig();
    r.look("Something else");
    r.asked.lock().unwrap().0 = overlay_titlebar::chat::Asked::Elsewhere; // No project either.
    for n in 0..3 { r.tell(Event::Shortcut(n)); }
    r.until("the walk", |r| !r.core.is_sending);
    let s = &r.core.says;
    assert_eq!([&s.walk, &s.new, &s.save], ["Open a chat or a project", "Open a Code chat first", "Open a Code chat first"]);
    assert!(r.opened.borrow().is_empty());
    assert!(!r.folder.join("gallery-walk").exists());
}

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, text) in files { z.start_file(format!("web-main/{name}"), zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(text.as_bytes()).unwrap(); }
    z.finish().unwrap().into_inner()
}

#[test]
fn sync_another_project() {
    let mut r = rig();
    *r.zip.lock().unwrap() = zip_of(&[("src/shop.js", "new"), (".claude/skills/x/SKILL.md", "do things"), ("README.md", "read")]);
    r.press(Menu::Sync);
    r.act(menus::MenuAction::Typed(menus::Slot::Link, "https://github.com/someone/web".into()));
    r.choose("Sync now");
    assert_eq!(r.core.says.sync, "Syncing...");
    r.until("the question", |r| r.core.state.choice.is_some());
    assert_eq!(r.menu(), Some(Menu::Sync));
    assert!(r.all().contains("Claude skills") && !r.folder.join("README.md").exists(), "asked before anything is written");
    r.choose("Sync what is on");
    r.until("the files", |r| r.core.says.sync == "2 updated");
    assert_eq!(fs::read_to_string(r.folder.join("src/shop.js")).unwrap(), "new");
    assert!(!r.folder.join(".claude").exists(), "what makes Claude do things starts off");
    assert_eq!(SavePoint::list(&r.core.paths, &r.folder.to_string_lossy()).len(), 1, "a save point first");
    r.tick(5000);
    r.zip.lock().unwrap().clear();
    r.tell(Event::Shortcut(3));
    r.until("the trouble", |r| r.core.says.sync == "Didn't work");
    assert!(r.all().contains("Couldn't reach GitHub"));
}

#[test]
fn updates() {
    let mut r = rig();
    r.click(Part::Left, "bar sync", Button::Left);
    r.until("the answer", |r| r.core.says.sync == "Latest version");
    assert_eq!(r.menu(), None);
    r.tick(5000);
    *r.update.lock().unwrap() = Err(Trouble::new("I can't tell who made it"));
    r.click(Part::Left, "bar sync", Button::Left);
    r.until("the trouble", |r| r.core.says.sync == "Didn't work");
    assert!(r.all().contains("I can't tell who made it"), "told in the menu, which opens by itself");
    r.tick(5000);
    *r.update.lock().unwrap() = Ok(true);
    r.click(Part::Left, "bar sync", Button::Left);
    r.press(Menu::Usage);
    r.until("the new one", |r| r.core.says.sync == "Updating...");
    r.tick(1000);
    assert_eq!((*r.begun.borrow(), r.desk.is_over), (0, false), "not while a menu is open");
    r.press(Menu::Usage);
    r.tick(1000);
    assert_eq!((*r.begun.borrow(), r.desk.is_over), (1, true));
}

#[test]
fn hidden_buttons() {
    let mut r = rig();
    r.press(Menu::Settings);
    for part in ["Logistics", "Usage", "GalleryWalk", "Continue with New", "New project", "Progress report", "Save point", "My overlay buttons", "Sync"] { r.act(menus::MenuAction::TurnShown(part.into())); }
    assert!(r.desk.faces[0].full.is_empty() && r.desk.faces[1].full.is_empty() && !r.desk.faces[2].full.is_empty(), "the dots always show");
    r.tell(Event::Shortcut(5));
    assert_eq!(r.menu(), Some(Menu::Usage), "a hidden one hangs at the dots");
    let wide = r.desk.faces[2].full.size.w;
    r.tell(Event::Shortcut(2));
    assert!(r.desk.faces[2].full.size.w > wide && r.desk.faces[2].tight.is_some(), "and says there how it goes");
    r.press(Menu::Settings);
    r.act(menus::MenuAction::ShowAll);
    assert!(r.desk.faces.iter().all(|f| !f.full.is_empty()));
}

#[test]
fn icons_only() {
    let mut r = rig();
    let wide = |r: &Rig| r.desk.faces.iter().map(|f| f.full.size.w).collect::<Vec<_>>();
    let before = wide(&r);
    r.press(Menu::Settings);
    r.choose("Icons only");
    let after = wide(&r);
    assert!(after[0] < before[0] && after[1] < before[1] && after[2] == before[2], "{before:?} {after:?}");
    assert!(actions::Choices::new(&r.core.paths.choices()).is_icons, "kept");
    for menu in MENUS { r.press(menu); assert_eq!(r.menu(), Some(menu), "each button still opens its menu"); }
    r.press(MENUS[MENUS.len() - 1]);
    r.click(Part::Middle, "bar save", Button::Left);
    r.until("the save", |r| r.core.says.save == "Saved");
    assert!(r.desk.faces[1].full.size.w > after[1] && r.desk.faces[1].usual_width == Some(after[1]), "it says how it went, and the row keeps its place");
    r.press(Menu::Settings);
    r.choose("Icons only");
    assert_eq!(wide(&r)[0], before[0], "the names are back");
}

#[test]
fn right_click_and_the_end() {
    let mut r = rig();
    r.click(Part::Left, "bar dots", Button::Right);
    assert!(r.all().contains("My PCs") && r.all().contains("Close the overlay"));
    r.core.bar_action(BarAction::ShowPcs, &mut r.desk);
    r.tell(Event::Woken);
    assert!(r.menu() == Some(Menu::Sync) && r.core.state.is_on_pcs);
    r.click(Part::Middle, "bar save", Button::Left);
    r.core.bar_action(BarAction::Quit, &mut r.desk);
    r.tell(Event::AppEnded);
    assert!(!r.desk.is_over, "not while files are written");
    r.until("the save", |r| r.core.says.save == "Saved");
    r.tick(5000);
    r.tick(1000);
    assert!(r.desk.is_over);
}

#[test]
fn keys() {
    let mut r = rig();
    assert!(r.desk.combos.len() == 11 && r.desk.combos.iter().all(Option::is_some));
    r.press(Menu::Mine);
    r.act(menus::MenuAction::OwnTab { is_keys: true });
    r.act(menus::MenuAction::KeyTurned(0, true));
    assert!(r.desk.is_paused);
    r.act(menus::MenuAction::KeyPressed(0, "Ctrl+Alt+K".into()));
    assert!(!r.desk.is_paused);
    assert_eq!((r.desk.combos[0], actions::Choices::new(&r.core.paths.choices()).keys.chosen(0).to_string()), (Combo::parse("Ctrl+Alt+K"), "Ctrl+Alt+K".to_string()));
    r.tell(Event::ShortcutsRefused { taken: vec![0], typing: vec![] });
    assert!(r.core.state.choices.keys.taken[0]);
}

#[test]
fn the_version_and_the_page_for_ideas() {
    let mut r = rig();
    r.press(Menu::Sync);
    assert!(r.all().contains(&format!("Version {}", net::update::VERSION)), "{}", r.all());
    r.act(menus::MenuAction::OpenIssues);
    assert_eq!(*r.opened.borrow(), [overlay_model::ISSUES]);
    use crate::outside::may_open;
    assert!(may_open(overlay_model::ISSUES) && may_open("https://claude.ai/x") && may_open("claude://code/new"));
    for bad in ["", overlay_model::HOME, "https://github.com/someone/else/issues", &format!("{}/../../x", overlay_model::ISSUES), "http://claude.ai/x", "file:///c:/a.exe"] { assert!(!may_open(bad), "{bad}"); }
}

#[test]
fn chats_and_files() {
    let mut r = rig();
    r.press(Menu::Usage);
    assert!(r.all().contains("Shop") && r.all().contains("5-hour"));
    r.core.list_action(ListAction::OpenChat("local_01234567-89ab-cdef-0123-456789abcdef".into()), &mut r.desk);
    r.tell(Event::Woken);
    assert_eq!(r.menu(), None);
    r.core.list_action(ListAction::OpenChat("local_../../evil".into()), &mut r.desk);
    r.core.list_action(ListAction::Reveal("C:\\a.exe".into()), &mut r.desk);
    assert_eq!(*r.opened.borrow(), ["claude://claude.ai/epitaxy/local_01234567-89ab-cdef-0123-456789abcdef", "reveal C:\\a.exe"], "a file is only shown, a strange id not followed");
}

#[test]
fn antigravity_shows_only_what_works_there() {
    let mut r = rig_for(App::Antigravity, None);
    r.core.side.shot.app = App::Antigravity;
    let s = r.core.shown();
    assert_eq!((s.walk, s.new, s.project || s.report, s.save, s.own, s.sync, s.usage, s.logistics), (false, false, false, false, true, true, true, true));
    r.tell(Event::Shortcut(0));
    r.tell(Event::Shortcut(1));
    r.tell(Event::Shortcut(2));
    r.tell(Event::Shortcut(9));
    r.tell(Event::Shortcut(10));
    assert!(r.opened.borrow().is_empty() && r.core.says == ui::Says::default());
}

/// The overlays of Claude and of Antigravity, as they run together.
fn two() -> (Rig, Rig) {
    let claude = rig();
    let agy = rig_with(App::Antigravity, Some(claude.dir.clone()), claude.core.together.clone());
    (claude, agy)
}

#[test]
fn each_app_has_its_own_overlay() {
    let (mut c, mut a) = two();
    { let mut s = a.shot.lock().unwrap(); s.chats = vec![Chat { app: App::Antigravity, id: "g".into(), title: "Fix the login".into(), project: Some("Bank".into()), tokens: 7, last_at: time::now(), ..Default::default() }]; }
    a.read();
    // Both are open at once, each with its own chats.
    c.press(Menu::Usage);
    a.press(Menu::Usage);
    assert!(c.all().contains("Shop") && !c.all().contains("Bank") && !c.all().contains("Antigravity"), "{}", c.all());
    assert!(a.all().contains("Bank") && !a.all().contains("Shop") && a.all().contains("Disconnect Antigravity"), "{}", a.all());
    assert_eq!((c.core.shown().walk, a.core.shown().walk, a.core.shown().usage), (true, false, true), "the buttons that work with that app");
    // What went wrong with the plugin is told where it was asked for.
    a.core.plugin = Arc::new(|_| Err(Trouble::new("Not today")));
    a.shot.lock().unwrap().needs_plugin = true;
    a.read();
    a.core.list_action(ListAction::SetPlugin(true), &mut a.desk);
    a.until("the answer", |r| r.all().contains("Not today"));
    c.tell(Event::Woken);
    assert_eq!(c.menu(), Some(Menu::Usage), "a menu here stays open whatever happens there");
}

#[test]
fn what_is_known_of_an_app_stays_apart() {
    let (mut c, mut a) = two();
    let files = |r: &Rig| { let p = &r.core.paths; [p.caps(), p.walks(), p.reports(), p.todos(), p.sync(), p.quiet()] };
    let (of_c, of_a) = (files(&c), files(&a));
    assert!(of_c.iter().all(|f| !of_a.contains(f)) && c.core.paths.choices() == a.core.paths.choices());
    a.core.list_action(ListAction::SetMax(overlay_model::Cap { is_project: false, id: "abc".into(), name: "x".into(), max: 10, tokens: 0 }), &mut a.desk);
    c.read();
    assert!(a.core.side.caps.all.len() == 1 && of_a[0].exists() && c.core.side.caps.all.is_empty() && !of_c[0].exists(), "a max there is none here");
    // Reports are asked for in Claude's own overlay alone.
    c.chats(|c| { c.can_take_own = true; c.can_take_prompts = true; });
    c.read();
    c.look("Holiday plan");
    c.core.start_asking(time::MINUTE, &mut c.desk);
    a.read();
    assert!(c.core.is_sending && !a.core.is_sending && a.core.schedules.all.is_empty() && !of_a[2].exists());
}

#[test]
fn what_is_changed_carries_over() {
    let (mut c, mut a) = two();
    c.press(Menu::Mine);
    c.act(menus::MenuAction::AddStarter(0));
    c.press(Menu::Settings);
    c.act(menus::MenuAction::TurnShown("Logistics".into()));
    a.tell(Event::Woken);
    assert_eq!((a.core.state.choices.own.len(), a.core.shown().logistics, a.core.shown().usage), (1, false, true));
    // Each sends the same button in its own way: Antigravity takes no prompts, so there the words are ready to paste.
    a.tell(Event::Shortcut(6));
    assert_eq!((a.core.says.own.as_str(), a.desk.copied.is_empty()), ("Copied, paste it in", false));
    assert!(!a.dir.join("home/.claude/usage-button/request.json").exists(), "nothing goes to Claude's mod from there");
    c.chats(|c| c.can_take_own = true);
    c.read();
    c.look("Holiday plan");
    c.tell(Event::Shortcut(6));
    assert_eq!(c.core.says.own, "Sending...");
    mod_answers(&mut c, true);
    assert_eq!(c.core.says.own, "Sent to Claude");
    // And back, also while words are half typed here: those stay, and nothing of either is lost.
    c.press(Menu::New);
    c.act(menus::MenuAction::Typed(menus::Slot::NewExtra, "in Dutch".into()));
    a.press(Menu::Settings);
    a.act(menus::MenuAction::TurnShown("Logistics".into()));
    c.tell(Event::Woken);
    assert!(c.core.state.choices.new_extra == "in Dutch" && !c.core.shown().logistics, "it waits");
    c.press(Menu::New);
    c.tick(1000);
    a.tell(Event::Woken);
    assert_eq!((c.core.state.choices.new_extra.as_str(), a.core.state.choices.new_extra.as_str()), ("in Dutch", "in Dutch"));
    // A button that is being changed here, and goes away there.
    c.press(Menu::Mine);
    c.act(menus::MenuAction::Change(0));
    a.tell(Event::Woken);
    let mut new = a.core.state.choices.clone();
    new.own.insert(0, menus::OwnButton { name: "First".into(), icon: "x".into(), text: "y".into() });
    c.core.state.take_choices(new.clone());
    assert_eq!(c.core.state.editing.as_ref().unwrap().at, Some(1), "still the same button");
    new.own.clear();
    c.core.state.take_choices(new);
    assert_eq!(c.core.state.editing.as_ref().unwrap().at, None);
}

#[test]
fn they_end_and_update_together() {
    let (mut c, mut a) = two();
    // One app closes: its overlay waits for it, and the other one goes on.
    c.tell(Event::AppEnded);
    a.tell(Event::Woken);
    assert!(!c.desk.is_over && !a.desk.is_over);
    c.tell(Event::AppBack);
    a.tell(Event::AppEnded);
    assert!(!a.desk.is_over, "Claude is back");
    // A new version waits for both.
    a.press(Menu::Mine);
    a.act(menus::MenuAction::MakeOwn);
    a.act(menus::MenuAction::Typed(menus::Slot::OwnName, "Half made".into()));
    *c.update.lock().unwrap() = Ok(true);
    c.click(Part::Left, "bar sync", Button::Left);
    a.click(Part::Left, "bar sync", Button::Left);
    c.until("the update", |r| r.core.says.sync == "Updating...");
    a.tell(Event::Woken);
    assert_eq!((a.core.says.sync.as_str(), a.core.is_replaced, *c.begun.borrow()), ("Updating already", true, 0));
    c.tick(1000);
    assert_eq!(*c.begun.borrow(), 0, "a button is half made in the other one");
    a.act(menus::MenuAction::BackOwn);
    a.press(Menu::Mine);
    a.tick(5000);
    c.tick(1000);
    a.tell(Event::Woken);
    assert!(*c.begun.borrow() == 1 && *a.begun.borrow() == 0 && c.desk.is_over && a.desk.is_over, "one new program for both");
}

#[test]
fn the_program_closes_with_the_last_app() {
    let (mut c, mut a) = two();
    a.tell(Event::AppEnded);
    c.click(Part::Middle, "bar save", Button::Left);
    c.tell(Event::AppEnded);
    assert!(!c.desk.is_over, "not while files are written");
    c.until("the save", |r| r.core.says.save == "Saved");
    c.tick(5000);
    a.tell(Event::AppEnded);
    c.tell(Event::Woken);
    assert!(c.desk.is_over && a.desk.is_over);
    // Closed by the person, from either.
    let (mut c, mut a) = two();
    a.core.bar_action(BarAction::Quit, &mut a.desk);
    c.tell(Event::Woken);
    assert!(c.desk.is_over && a.desk.is_over);
    let late = rig_with(App::Antigravity, Some(c.dir.clone()), c.core.together.clone());
    assert!(late.desk.is_over, "also one that starts only then");
}

#[test]
fn only_one_looks_for_a_new_version() {
    let (mut c, mut a) = two();
    assert!(c.core.together.is_first(App::Claude) && !c.core.together.is_first(App::Antigravity));
    c.core.set_new(true);
    a.tell(Event::Woken);
    assert!(a.core.has_new, "but both show it");
}

#[test]
fn setup_knows_where_the_plugin_is() {
    let p = overlay_setup::Places { home: "/home/me".into(), ..Default::default() };
    assert_eq!(p.antigravity_plugin(), overlay_antigravity::hook_folder(&p.home.join(".gemini")));
}

/// Install takes along, and Uninstall removes, only the files that are on its list.
#[test]
fn setup_knows_every_file_of_the_overlay() {
    let r = rig();
    let p = &r.core.paths;
    for file in [p.choices(), p.walks(), p.reports(), p.todos(), p.caps(), p.sync()] {
        assert!(file.parent() == Some(&p.data) && overlay_setup::files::SETTINGS.iter().any(|s| file.ends_with(s)), "{}", file.display());
    }
    let p = (**p).clone().of(App::Antigravity);
    for file in [p.walks(), p.reports(), p.todos(), p.caps(), p.sync()] { assert!(file.parent() == Some(&p.data) && overlay_setup::files::ANTIGRAVITY.iter().any(|s| file.ends_with(s)), "{}", file.display()); }
}

#[test]
fn rests_when_nothing_happens() {
    let mut r = rig();
    r.tell(Event::Mouse { on: Place::Part(Part::Right, Shape::Full), what: Mouse::Leave });
    assert!(!r.desk.timers.contains_key(&DRAW), "no clock runs for the drawing");
    assert_eq!(r.desk.timers[&REFRESH], 4000);
    r.desk.is_hidden = true;
    r.tell(Event::Shown(false));
    r.tell(Event::Timer(REFRESH));
    assert_eq!(r.desk.timers[&REFRESH], 30_000, "nobody sees it");
}

#[test]
fn never_to_the_chat_before() {
    let mut r = rig();
    r.press(Menu::Mine);
    r.act(menus::MenuAction::AddStarter(0));
    r.press(Menu::Mine);
    r.chats(|c| { c.can_take_own = true; c.can_take_prompts = true; });
    r.read();
    // Another chat was opened, and the title bar was not looked at since.
    *r.title.borrow_mut() = "Game - Claude".into();
    r.asked.lock().unwrap().0 = overlay_titlebar::chat::Asked::Elsewhere;
    for n in [1, 2, 6, 0] { r.tell(Event::Shortcut(n)); r.until("the answer", |r| !r.core.is_sending); }
    let s = &r.core.says;
    assert_eq!([&s.walk, &s.new, &s.save, &s.own], ["Open a chat or a project", "Open a Code chat first", "Open a Code chat first", "Open a chat or a project"]);
    assert!(!r.core.is_sending && r.opened.borrow().is_empty());
    r.look("Holiday plan");
    assert!(r.core.here().is_some());
}

#[test]
fn the_chat_stays_while_hidden() {
    let mut r = rig();
    r.desk.is_hidden = true;
    r.tell(Event::Window(None));
    r.tell(Event::Shown(false));
    r.read();
    assert!(r.core.here().is_some(), "the last one that was open");
    assert_eq!(r.desk.timers[&REFRESH], 30_000);
    r.desk.is_hidden = false;
    r.tell(Event::Window(Some(7)));
    r.tell(Event::Shown(true));
    assert!(r.core.here().is_some() && r.desk.timers[&REFRESH] <= 4000, "and read again soon");
}

#[test]
fn words_still_being_typed_count() {
    let mut r = rig();
    r.press(Menu::New);
    r.act(menus::MenuAction::Typed(menus::Slot::NewExtra, "in Dutch".into()));
    r.act(menus::MenuAction::Typed(menus::Slot::WalkExtra, "only birds".into()));
    r.tell(Event::Shortcut(0));
    assert!(fs::read_to_string(r.walk().join("walk.md")).unwrap().contains("only birds"));
    r.tell(Event::Shortcut(1));
    r.until("the note", |r| r.core.says.new == "Press Enter there");
    assert!(fs::read_to_string(r.folder.join("HANDOFF.md")).unwrap().contains("in Dutch"));
}

#[test]
fn a_link_changed_back_is_kept() {
    let mut r = rig();
    let folder = r.folder.to_string_lossy().into_owned();
    let (a, b) = ("https://github.com/someone/a", "https://github.com/someone/b");
    r.core.sync.set_url(&folder, a);
    r.press(Menu::Sync);
    for link in [b, a] { r.act(menus::MenuAction::Typed(menus::Slot::Link, link.into())); r.act(menus::MenuAction::Left(menus::Slot::Link)); assert_eq!(r.core.sync.url_for(&folder), link); }
}

#[test]
fn without_a_key_it_still_tells() {
    let mut r = rig();
    r.core.can_update = false;
    r.click(Part::Left, "bar sync", Button::Left);
    r.until("the answer", |r| r.core.says.sync == "Latest version");
    r.tick(5000);
    r.core.published = Arc::new(|| Ok("9999".into()));
    r.click(Part::Left, "bar sync", Button::Left);
    r.until("the answer", |r| r.core.says.sync == "Didn't work");
    assert!(r.all().contains("There is a newer version"));
}

#[test]
fn typed_words_outlive_the_end() {
    let mut r = rig();
    r.press(Menu::New);
    r.act(menus::MenuAction::Typed(menus::Slot::NewExtra, "in Dutch".into()));
    r.tell(Event::AppEnded);
    assert!(r.desk.is_over);
    assert_eq!(actions::Choices::new(&r.core.paths.choices()).new_extra, "in Dutch");
}

#[test]
fn a_list_is_dragged_off_and_stays() {
    for app in [App::Claude, App::Antigravity] {
        let mut r = rig_for(app, None);
        for (n, menu) in [Menu::Usage, Menu::Logistics].into_iter().enumerate() {
            r.press(menu);
            let (anchored, torn, w) = (Place::Menu(id_of(menu)), Place::Menu(id_of(menu) + TORN), r.desk.picture.w);
            let go = |r: &mut Rig, on, what| r.tell(Event::Mouse { on, what });
            go(&mut r, anchored, Mouse::Move { x: w / 2, y: 6 });
            go(&mut r, anchored, Mouse::Down { x: w / 2, y: 6, button: Button::Left, at: 1 });
            go(&mut r, anchored, Mouse::Move { x: w / 2 + 3, y: 6 });
            assert_eq!(r.menu(), Some(menu), "a hand that shakes does not tear it off");
            go(&mut r, anchored, Mouse::Move { x: w / 2 + 40, y: 30 });
            assert_eq!((r.menu(), r.core.torn.len(), r.desk.torn[n]), (None, n + 1, (id_of(menu) + TORN, 40, 24)));
            go(&mut r, torn, Mouse::Move { x: w / 2 + 10, y: 6 });
            go(&mut r, torn, Mouse::Up { x: w / 2 + 10, y: 6, button: Button::Left, at: 2 });
            go(&mut r, torn, Mouse::Move { x: w / 2 + 90, y: 6 });
            assert_eq!(r.desk.torn[n], (id_of(menu) + TORN, 50, 24), "once let go it stays");
        }
        r.press(Menu::Settings);
        r.tell(Event::Shown(false));
        r.chats(|c| c.project = Some("Another name".into()));
        r.read();
        let Body::List(d) = &r.core.torn[0].body else { panic!() };
        assert!(words(d.view.tree()).contains("Another name"), "it goes on showing what is new");
        r.press(Menu::Usage);
        assert_eq!((r.core.torn.len(), r.desk.torn.len(), r.core.side.lists.is_usage_torn), (1, 1, false), "its button puts it away");
        r.press(Menu::Usage);
        assert_eq!(r.menu(), Some(Menu::Usage), "and then opens it as before");
        let away = id_of(Menu::Logistics) + TORN;
        let Body::List(d) = &r.core.torn[0].body else { panic!() };
        let all = d.view.tree().unwrap().all().into_iter().filter(|e| e.on == Some(ListAction::PutAway)).count();
        assert_eq!(all, 1, "it has a cross");
        r.core.close_torn(Menu::Logistics, &mut r.desk);
        assert!(!r.desk.torn.iter().any(|t| t.0 == away));
    }
}

/// Drags the open menu off its button by its handle, and lets it go.
fn drag_off(r: &mut Rig) -> Place {
    let menu = r.menu().unwrap();
    let (id, x) = (id_of(menu), r.desk.picture.w / 2);
    let go = |r: &mut Rig, on, what| r.tell(Event::Mouse { on, what });
    go(r, Place::Menu(id), Mouse::Move { x, y: 6 });
    go(r, Place::Menu(id), Mouse::Down { x, y: 6, button: Button::Left, at: 1 });
    go(r, Place::Menu(id), Mouse::Move { x: x + 40, y: 30 });
    go(r, Place::Menu(id + TORN), Mouse::Up { x, y: 6, button: Button::Left, at: 2 });
    assert!(r.menu().is_none() && r.core.is_torn(menu), "{menu:?} comes off");
    Place::Menu(id + TORN)
}
fn torn(r: &Rig, menu: Menu) -> &Drawn<menus::MenuAction> { let Body::Menu(d) = &r.core.torn.iter().find(|s| s.menu == Some(menu)).unwrap().body else { panic!() }; d }
fn says(r: &Rig, menu: Menu, w: &str) -> bool { words(torn(r, menu).view.tree()).contains(w) }
/// A real click in the middle of something.
fn hit(r: &mut Rig, on: Place, p: ui::Px) {
    let (x, y, at) = ((p.l + p.r) / 2, (p.t + p.b) / 2, 1_000_000 * N.fetch_add(1, SeqCst));
    for what in [Mouse::Move { x, y }, Mouse::Down { x, y, button: Button::Left, at }, Mouse::Up { x, y, button: Button::Left, at }] { r.tell(Event::Mouse { on, what }); }
}
/// Where what does this is, in a menu that was torn off.
fn spot(r: &Rig, menu: Menu, action: &menus::MenuAction) -> ui::Px { torn(r, menu).view.rect_doing(action).unwrap_or_else(|| panic!("no {action:?}")) }
fn field(r: &Rig, menu: Menu, name: &str) -> ui::Px { let v = &torn(r, menu).view; let id = v.tree().unwrap().all().iter().find_map(|e| match &e.kind { ui::Kind::Field(f) if f.id.0 == name => Some(f.id), _ => None }).unwrap(); v.rect_of(id).unwrap() }

#[test]
fn every_menu_is_dragged_off_and_stays() {
    let mut r = rig();
    for menu in MENUS { r.press(menu); drag_off(&mut r); }
    assert_eq!((r.core.torn.len(), r.desk.torn.len()), (MENUS.len(), MENUS.len()), "all of them at once");
    r.tell(Event::Shown(false));
    r.tell(Event::Shown(true));
    r.read();
    assert_eq!(r.desk.torn.len(), MENUS.len(), "they stay without the app");
    for menu in MENUS {
        if matches!(menu, Menu::Usage | Menu::Logistics) { continue; }
        // The cross, and then again with the button.
        let p = spot(&r, menu, &menus::MenuAction::PutAway);
        hit(&mut r, Place::Menu(id_of(menu) + TORN), p);
        assert!(!r.core.is_torn(menu) && !r.core.state.torn.contains(&menu) && !r.desk.torn.iter().any(|t| t.0 == id_of(menu) + TORN), "{menu:?}: its cross puts it away");
        r.press(menu);
        assert_eq!(r.menu(), Some(menu));
        drag_off(&mut r);
        r.press(menu);
        assert!(r.menu().is_none() && !r.core.is_torn(menu), "{menu:?}: its button puts it away");
    }
    r.click(Part::Right, ui::row_of(Menu::Usage, r.core.shown(), &r.core.order()).1, Button::Right);
    let (id, y) = (CONTEXT, r.desk.picture.h - 3);
    for what in [Mouse::Move { x: 9, y }, Mouse::Down { x: 9, y, button: Button::Left, at: 5 }, Mouse::Move { x: 90, y: 90 }] { r.tell(Event::Mouse { on: Place::Menu(id), what }); }
    assert_eq!(r.desk.torn.len(), 2, "the menu of the right mouse button is no button's");
}

#[test]
fn a_menu_that_was_dragged_off_works() {
    let mut r = rig();
    r.press(Menu::New);
    let new = drag_off(&mut r);
    r.press(Menu::Sync);
    let sync = drag_off(&mut r);
    // What is typed in one stays while another is used.
    let p = field(&r, Menu::Sync, "link");
    hit(&mut r, sync, p);
    assert!(r.desk.is_typed, "it takes the keyboard");
    r.tell(Event::Key { menu: id_of(Menu::Sync) + TORN, key: Key::Letter('A'), held: Held { ctrl: true, ..Default::default() } });
    r.tell(Event::Text { menu: id_of(Menu::Sync) + TORN, text: "github.com/some".into() });
    let p = spot(&r, Menu::New, &menus::MenuAction::Pick(menus::Pick::Detail, "Long".into()));
    hit(&mut r, new, p);
    assert_eq!(r.core.state.choices.detail, "Long");
    assert!(says(&r, Menu::New, "Your last 60 requests"), "it shows what was picked");
    r.press(Menu::Walk);
    r.choose("Deep");
    assert_eq!(r.core.state.link_box.as_ref().map(|l| l.1.as_str()), Some("github.com/some"), "half a link is still there");
    // Enter in a box of many lines makes a line; Esc gives the keyboard back, and keeps the words.
    let id = id_of(Menu::New) + TORN;
    let p = field(&r, Menu::New, "new-extra");
    hit(&mut r, new, p);
    r.tell(Event::Text { menu: id, text: "in".into() });
    r.tell(Event::Key { menu: id, key: Key::Enter, held: Held::default() });
    assert!(r.desk.is_typed);
    r.tell(Event::Text { menu: id, text: "Dutch".into() });
    r.tell(Event::Key { menu: id, key: Key::Escape, held: Held::default() });
    assert!(!r.desk.is_typed && r.core.is_torn(Menu::New));
    let kept = actions::Choices::new(&r.core.paths.choices()).new_extra;
    assert_eq!(kept.split_whitespace().collect::<Vec<_>>(), ["in", "Dutch"]);
    // Its work starts, and it stays.
    let p = spot(&r, Menu::New, &menus::MenuAction::StartNew);
    hit(&mut r, new, p);
    r.until("the note", |r| r.core.says.new == "Press Enter there");
    assert!(r.core.is_torn(Menu::New));
}

#[test]
fn a_gallery_walk_menu_that_was_dragged_off_works() {
    use menus::{MenuAction as A, Pick};
    let mut r = rig();
    fs::create_dir(r.folder.join("gallery-walk")).unwrap();
    fs::write(r.folder.join("gallery-walk/ideas.jsonl"), ["Bells", "Tea"].iter().enumerate().map(|(i, n)| format!("{{\"walk\":\"Monday\",\"n\":{},\"name\":\"{n}\",\"what\":\"About {n}\"}}\n", i + 1)).collect::<String>()).unwrap();
    r.chats(|c| c.can_take_prompts = true);
    r.read();
    r.press(Menu::Walk);
    let on = drag_off(&mut r);
    let id = id_of(Menu::Walk) + TORN;
    let tap = |r: &mut Rig, a: A| { let p = spot(r, Menu::Walk, &a); hit(r, on, p); };

    // The guess comes while it is off its button, and again for what is chosen.
    let ask = Ask { count: 50, level: "normal".into(), helpers: 0, is_ready_made: true, is_light: false };
    *r.walked.lock().unwrap() = Found { walks: vec![overlay_claude::walks::Walk { ask, at: 0, ms: 6 * time::MINUTE, steps: 10, own: 50_000, own_cost: 1e6, again: 0.0, chat: 20_000 }], chat: None };
    r.core.walked_for.1 = 0;
    r.read();
    r.until("the guess", |r| says(r, Menu::Walk, "About 250k tokens"));
    tap(&mut r, A::Count("100".into()));
    assert!(says(&r, Menu::Walk, "About 275k tokens"));

    // Looks, extras and advanced settings.
    tap(&mut r, A::Pick(Pick::Look, "Minimal".into()));
    tap(&mut r, A::Pick(Pick::Extra, "No big words".into()));
    tap(&mut r, A::Advanced);
    tap(&mut r, A::Pick(Pick::Helpers, "2".into()));
    tap(&mut r, A::Pick(Pick::Model, "Haiku".into()));
    assert!(says(&r, Menu::Walk, "2 Haiku helpers brainstorm"));
    let kept = actions::Choices::new(&r.core.paths.choices());
    assert_eq!((kept.look.as_str(), kept.is_plain, kept.help[1].count.as_str(), kept.help[1].model.as_str()), ("Minimal", true, "2", "Haiku"));
    tap(&mut r, A::Pick(Pick::Helpers, "0".into()));

    // The box, and its words in the walk.
    let p = field(&r, Menu::Walk, "walk-extra");
    hit(&mut r, on, p);
    r.tell(Event::Text { menu: id, text: "only birds".into() });
    tap(&mut r, A::StartWalk);
    assert!(r.core.is_torn(Menu::Walk));
    assert!(fs::read_to_string(r.dir.join("home/.claude/usage-button/request.json")).unwrap().contains("only birds"));
    mod_answers(&mut r, true);
    r.tick(4000);

    // Picks that wait show there, and go once they are sent.
    let code = page_settings(&r)["code"].as_str().unwrap().to_string();
    picked(&mut r, &code, "abcdefgh1");
    mod_answers(&mut r, false);
    assert!(says(&r, Menu::Walk, "Send my picks"));
    tap(&mut r, A::SendPicks);
    mod_answers(&mut r, true);
    assert!(r.core.says.walk == "Picks sent" && !says(&r, Menu::Walk, "Send my picks"));

    // Old ideas: the search stays while other menus open and the chats are read, and marks show.
    tap(&mut r, A::WalkTab { is_past: true });
    let p = field(&r, Menu::Walk, "past-find");
    hit(&mut r, on, p);
    r.tell(Event::Text { menu: id, text: "tea".into() });
    assert!(says(&r, Menu::Walk, "2  Tea") && !says(&r, Menu::Walk, "Bells"));
    r.press(Menu::Sync);
    r.read();
    assert!(!says(&r, Menu::Walk, "Bells"));
    tap(&mut r, A::OpenIdea { number: 2, name: "Tea".into() });
    assert!(says(&r, Menu::Walk, "About Tea") && !says(&r, Menu::Walk, "Bells"));
    tap(&mut r, A::MarkIdea { number: 2, name: "Tea".into(), mark: "built" });
    assert!(says(&r, Menu::Walk, "built") && fs::read_to_string(r.folder.join("gallery-walk/marks.json")).unwrap().contains("built"));
}

#[test]
fn a_menu_that_was_dragged_off_follows_the_chat() {
    let mut r = rig();
    let other = r.dir.join("projects").join("Garden");
    fs::create_dir_all(&other).unwrap();
    { let mut s = r.shot.lock().unwrap(); let mut c = s.chats[0].clone(); (c.id, c.title, c.folder) = ("def".into(), "Tulips".into(), Some(other.to_string_lossy().into_owned())); s.known.push(c.clone()); s.chats.push(c); }
    r.read();
    r.press(Menu::Saves);
    let saves = drag_off(&mut r);
    assert!(says(&r, Menu::Saves, "Save points: Shop"));
    let p = spot(&r, Menu::Saves, &menus::MenuAction::MakeSave);
    hit(&mut r, saves, p);
    r.until("the save point", |r| r.core.says.save.starts_with("Saved"));
    assert!(says(&r, Menu::Saves, "Put back"), "the new one shows by itself");
    let file = SavePoint::list(&r.core.paths, &r.folder.to_string_lossy())[0].file.to_string_lossy().into_owned();
    let back = menus::MenuAction::PutBack(file);
    let p = spot(&r, Menu::Saves, &back);
    hit(&mut r, saves, p);
    assert!(says(&r, Menu::Saves, "Sure? Click again"));
    r.look("Tulips");
    assert!(says(&r, Menu::Saves, "Save points: Garden") && !says(&r, Menu::Saves, "Put back"), "{}", words(torn(&r, Menu::Saves).view.tree()));
    r.look("Holiday plan");
    assert!(says(&r, Menu::Saves, "Put back") && !says(&r, Menu::Saves, "Sure?"), "it asks again");
}

#[test]
fn new_ideas_show_in_the_gallery_walk_that_was_dragged_off() {
    let mut r = rig();
    r.press(Menu::Walk);
    drag_off(&mut r);
    r.click(Part::Middle, "bar walk", Button::Left);
    assert!(!says(&r, Menu::Walk, "Past ideas ("));
    fs::write(r.walk().join("ideas.json"), r#"{"title":"T","ideas":[["One"],["Two"]]}"#).unwrap();
    r.read();
    assert!(says(&r, Menu::Walk, "Past ideas (2)"));
}

#[test]
fn a_menu_that_was_dragged_off_never_holds_up_an_update() {
    let mut r = rig();
    r.press(Menu::Mine);
    let mine = drag_off(&mut r);
    assert!(!r.core.is_in_hand(true));
    let p = spot(&r, Menu::Mine, &menus::MenuAction::OwnTab { is_keys: true });
    hit(&mut r, mine, p);
    let p = field(&r, Menu::Mine, "key");
    hit(&mut r, mine, p);
    assert!(r.desk.is_typed && r.desk.is_paused && r.core.is_in_hand(true), "but while something is typed in it, it does");
    r.tell(Event::Key { menu: id_of(Menu::Mine) + TORN, key: Key::Letter('K'), held: Held { ctrl: true, alt: true, ..Default::default() } });
    assert!(!r.desk.is_typed && !r.desk.is_paused && !r.core.is_in_hand(true));
    assert_eq!(r.core.state.choices.keys.chosen[0], "Ctrl+Alt+K");
    // At the end the words that are still being typed are kept.
    r.press(Menu::Walk);
    let walk = drag_off(&mut r);
    let p = field(&r, Menu::Walk, "walk-extra");
    hit(&mut r, walk, p);
    r.tell(Event::Text { menu: id_of(Menu::Walk) + TORN, text: "only birds".into() });
    r.tell(Event::Scale(1.5));
    assert!(says(&r, Menu::Walk, "GalleryWalk") && r.core.is_in_hand(true), "another scaling changes nothing");
    r.tell(Event::AppEnded);
    assert!(r.desk.is_over);
    assert_eq!(actions::Choices::new(&r.core.paths.choices()).walk_extra, "only birds");
}

#[test]
fn what_went_wrong_shows_in_the_menu_that_was_dragged_off() {
    let mut r = rig();
    *r.update.lock().unwrap() = Err(Trouble::new("There is a newer version"));
    r.press(Menu::Sync);
    drag_off(&mut r);
    r.click(Part::Left, "bar sync", Button::Left);
    r.until("the answer", |r| r.core.says.sync == "Didn't work");
    assert!(r.menu().is_none() && r.core.is_torn(Menu::Sync) && says(&r, Menu::Sync, "There is a newer version"));
}

#[test]
fn a_max_stops_the_chat_until_it_is_raised() {
    for app in [App::Claude, App::Antigravity] {
        let mut r = rig_for(app, None);
        r.chats(|c| { c.window_cost = 5.0; c.window_tokens = 400_000; c.project_id = Some("p1".into()); });
        r.read();
        let file = actions::caps::stops_file(&actions::Paths::below(&r.dir), app);
        r.press(Menu::Usage);
        assert!(r.all().contains("Set a max") && !r.all().contains("No max"));
        let Some(Body::List(d)) = r.core.sheet.as_ref().map(|s| &s.body) else { panic!() };
        let fold = d.view.tree().unwrap().click("Set a max").unwrap();
        r.core.side.lists.act(fold, &r.core.side.shot);
        r.core.redraw_sheet();
        assert!(r.all().contains("used ~20%, 400k"), "{}", r.all());
        let id = id_of(Menu::Usage);
        let told = |file: &Path| actions::caps::read_stops(file).into_iter().map(|s| (s.chat, s.is_project)).collect::<Vec<_>>();
        let at = |r: &Rig, name: &'static str, n: u32| { let Some(Body::List(d)) = r.core.sheet.as_ref().map(|s| &s.body) else { panic!() }; d.view.rect_of(ui::Id(name, n)).unwrap() };
        // Where the knob is at a value: it stays 8 from both ends.
        let knob = |r: &Rig, n: u32, to: i32| { let p = at(r, "max slider", n); let k = 8.0 * r.core.scale; (p.l + (k + (p.w() as f32 - 2.0 * k) * to as f32 / 100.0).round() as i32, (p.t + p.b) / 2) };
        let go = |r: &mut Rig, what| r.tell(Event::Mouse { on: Place::Menu(id), what });
        let down = |r: &mut Rig, p: (i32, i32)| { go(r, Mouse::Move { x: p.0, y: p.1 }); go(r, Mouse::Down { x: p.0, y: p.1, button: Button::Left, at: 1 }); };
        let up = |r: &mut Rig, p: (i32, i32)| go(r, Mouse::Up { x: p.0, y: p.1, button: Button::Left, at: 2 });

        // Dragged over 5% on its way to 40: nothing happens until it is let go.
        let (from, low, high) = (knob(&r, 0, 0), knob(&r, 0, 5), knob(&r, 0, 40));
        down(&mut r, from);
        go(&mut r, Mouse::Move { x: low.0, y: low.1 });
        assert!(r.all().contains("5%") && r.all().contains("as soon as you let go") && r.core.side.caps.all.is_empty() && !file.exists(), "{}", r.all());
        go(&mut r, Mouse::Move { x: high.0, y: high.1 });
        up(&mut r, high);
        assert_eq!((r.core.side.caps.all[0].max, r.core.side.caps.stops.len(), file.exists(), r.menu()), (40, 0, false, Some(Menu::Usage)));
        assert!(r.all().contains("can't be stopped yet"), "nothing in this chat can stop it");
        // A click beside the knob brings it there.
        let low = knob(&r, 0, 10);
        down(&mut r, low); up(&mut r, low);
        assert_eq!((told(&file), r.core.side.caps.all[0].max), (vec![("abc".into(), false)], 10));
        assert!(r.all().contains("stopped until"), "{}", r.all());
        let none = knob(&r, 0, 0);
        down(&mut r, none); up(&mut r, none);
        assert!(told(&file).is_empty() && r.core.side.caps.all.is_empty() && !r.all().contains("stopped until"));

        // In tokens: typed for the project, and only set by Enter or the button.
        let p = at(&r, "max tokens", 1);
        let p = ((p.l + p.r) / 2, (p.t + p.b) / 2);
        down(&mut r, p); up(&mut r, p);
        for c in "300".chars() { r.tell(Event::Text { menu: id, text: c.into() }); }
        assert!(r.core.side.caps.all.is_empty() && r.all().contains("Set") && r.all().contains("as soon as you set it"), "{}", r.all());
        r.tell(Event::Text { menu: id, text: "kk".into() });
        r.tell(Event::Key { menu: id, key: Key::Enter, held: Held::default() });
        assert!(r.core.side.caps.all.is_empty() && r.all().contains("Write it like"), "{}", r.all());
        r.tell(Event::Key { menu: id, key: Key::Backspace, held: Held::default() });
        r.tell(Event::Key { menu: id, key: Key::Enter, held: Held::default() });
        assert_eq!((r.core.side.caps.all[0].tokens, r.core.side.caps.all[0].is_project, told(&file)), (300_000, true, vec![("abc".into(), true)]));
        assert!(r.all().contains("max 300k tokens") || r.all().contains("max of 300k tokens"), "{}", r.all());
        // Its knob taken and let go where it was leaves the tokens.
        let same = knob(&r, 1, 0);
        down(&mut r, same); up(&mut r, same);
        assert_eq!(r.core.side.caps.all[0].tokens, 300_000);
        let half = knob(&r, 1, 50);
        down(&mut r, half); up(&mut r, half);
        assert_eq!((r.core.side.caps.all.len(), r.core.side.caps.all[0].max, r.core.side.caps.all[0].tokens), (1, 50, 0), "one or the other");
        assert!(told(&file).is_empty());

        // Torn off, it has the keyboard only while something is typed.
        down(&mut r, (150, 6));
        go(&mut r, Mouse::Move { x: 200, y: 40 });
        let on = Place::Menu(id + TORN);
        r.tell(Event::Mouse { on, what: Mouse::Up { x: 150, y: 6, button: Button::Left, at: 3 } });
        let Body::List(d) = &r.core.torn[0].body else { panic!() };
        let p = d.view.rect_of(ui::Id("max tokens", 0)).unwrap();
        let (x, y) = ((p.l + p.r) / 2, (p.t + p.b) / 2);
        r.tell(Event::Mouse { on, what: Mouse::Down { x, y, button: Button::Left, at: 5000 } });
        r.tell(Event::Mouse { on, what: Mouse::Up { x, y, button: Button::Left, at: 5001 } });
        assert!(r.desk.is_typed);
        r.tell(Event::Text { menu: id + TORN, text: "2M".into() });
        r.tell(Event::Key { menu: id + TORN, key: Key::Enter, held: Held::default() });
        assert!(!r.desk.is_typed && r.core.side.caps.all.iter().any(|c| c.tokens == 2_000_000 && !c.is_project));
    }
}

#[test]
fn cut_copy_and_paste_with_the_right_button() {
    let mut r = rig();
    let go = |r: &mut Rig, on, what| r.tell(Event::Mouse { on, what });
    let right = |r: &mut Rig, on, (x, y): (i32, i32)| { go(r, on, Mouse::Down { x, y, button: Button::Right, at: 1 }); go(r, on, Mouse::Up { x, y, button: Button::Right, at: 2 }); };
    let left = |r: &mut Rig, on, (x, y): (i32, i32)| { go(r, on, Mouse::Down { x, y, button: Button::Left, at: 9000 }); go(r, on, Mouse::Up { x, y, button: Button::Left, at: 9001 }); };
    let mid = |p: ui::Px| ((p.l + p.r) / 2, (p.t + p.b) / 2);

    r.press(Menu::New);
    let (id, on) = (id_of(Menu::New), Place::Menu(id_of(Menu::New)));
    let field = |r: &Rig| { let Some(Body::Menu(d)) = r.core.sheet.as_ref().map(|s| &s.body) else { panic!() }; d.view.tree().unwrap().all().iter().find_map(|e| match &e.kind { ui::Kind::Field(f) if f.has_lines => d.view.rect_of(f.id), _ => None }).unwrap() };
    let word = |r: &Rig, w: &str| { let Some(Body::Menu(d)) = r.core.sheet.as_ref().map(|s| &s.body) else { panic!() }; mid(d.view.popup_word(w).unwrap()) };
    r.desk.pasteboard = Some("in Dutch".into());
    let at = mid(field(&r));
    right(&mut r, on, at);
    let at = word(&r, "Paste");
    left(&mut r, on, at);
    assert_eq!(r.core.state.choices.new_extra, "in Dutch");
    r.tell(Event::Key { menu: id, key: Key::Letter('A'), held: Held { ctrl: true, ..Default::default() } });
    let p = field(&r);
    right(&mut r, on, (p.l + 20, p.t + 12));
    let at = word(&r, "Cut");
    left(&mut r, on, at);
    assert_eq!((r.desk.copied.as_str(), r.core.state.choices.new_extra.as_str(), r.menu()), ("in Dutch", "", Some(Menu::New)));
    let at = mid(field(&r));
    right(&mut r, on, at);
    r.tell(Event::Key { menu: id, key: Key::Escape, held: Held::default() });
    assert_eq!(r.menu(), Some(Menu::New), "the first Esc closes only the small menu");
    r.tell(Event::Key { menu: id, key: Key::Escape, held: Held::default() });
    assert_eq!(r.menu(), None);

    // A list that was dragged off its button.
    r.press(Menu::Usage);
    let (fold, w) = { let Some(Body::List(d)) = r.core.sheet.as_ref().map(|s| &s.body) else { panic!() }; (d.view.tree().unwrap().click("Set a max").unwrap(), r.desk.picture.w) };
    r.core.side.lists.act(fold, &r.core.side.shot);
    r.core.redraw_sheet();
    let on = Place::Menu(id_of(Menu::Usage));
    go(&mut r, on, Mouse::Move { x: w / 2, y: 6 });
    go(&mut r, on, Mouse::Down { x: w / 2, y: 6, button: Button::Left, at: 20_000 });
    go(&mut r, on, Mouse::Move { x: w / 2 + 40, y: 40 });
    let on = Place::Menu(id_of(Menu::Usage) + TORN);
    go(&mut r, on, Mouse::Up { x: w / 2, y: 6, button: Button::Left, at: 20_001 });
    let view = |r: &Rig, f: &dyn Fn(&ui::View<ListAction>) -> ui::Px| { let Body::List(d) = &r.core.torn[0].body else { panic!() }; mid(f(&d.view)) };
    r.desk.pasteboard = Some("2M".into());
    let at = view(&r, &|v| v.rect_of(ui::Id("max tokens", 0)).unwrap());
    right(&mut r, on, at);
    assert!(r.desk.is_typed, "it takes the keyboard");
    r.tell(Event::Key { menu: id_of(Menu::Usage) + TORN, key: Key::Escape, held: Held::default() });
    assert!(r.desk.is_typed, "Esc closed only the small menu");
    right(&mut r, on, at);
    let at = view(&r, &|v| v.popup_word("Paste").unwrap());
    left(&mut r, on, at);
    r.tell(Event::Key { menu: id_of(Menu::Usage) + TORN, key: Key::Enter, held: Held::default() });
    assert!(!r.desk.is_typed && r.core.side.caps.all.iter().any(|c| c.tokens == 2_000_000));
}
