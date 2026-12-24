//! The checks of EdgeTest.cs, and looks at pretend windows made of data. No Windows needed.
use overlay_titlebar::*;
use std::{cell::{Cell, RefCell}, rc::Rc};

fn spans(all: &[(i32, i32)]) -> Vec<Span> { all.iter().map(|s| Span::new(s.0, s.1)).collect() }
fn at(l: &Look, w: i32) -> String { l.taken_at(w).iter().map(|s| format!("{}-{}", s.l, s.r)).collect::<Vec<_>>().join(",") }

#[test]
fn icons_go_along() {
    let l = Look { wide: 1000, taken: spans(&[(60, 120), (800, 840)]), ..Look::default() };
    assert_eq!(at(&l, 1000), "60-120,800-840", "same width: as they were");
    assert_eq!(at(&l, 700), "60-120,500-540", "smaller: right ones go along, left ones stay");
    assert_eq!(at(&l, 1900), "60-120,1700-1740", "larger");
    assert_eq!(at(&Look::default(), 900), "");
    assert_eq!(at(&Look { taken: l.taken.clone(), ..Look::default() }, 900), "60-120,800-840", "width not known: nothing moves");
    assert_ne!(Look { wide: 5, ..Look::default() }, Look { wide: 6, ..Look::default() }, "another width is told, also with the same icons");
}

#[test]
fn sync_place() {
    // Chat and Code end at 279, the sidebar's line is the pixel at 287, and Sync is 91 wide with 9 pixels above it.
    let sync = |line: i32, top| { let mut t = spans(&[(211, 245), (245, 279)]); if line != 0 { t.push(Span::new(line, line + 1)); } Span::fit_sync(&t, 286, 1900, 91, top) };
    assert_eq!(sync(287, 9), Some(297), "as much room beside the sidebar's line as above it");
    assert_eq!((sync(0, 9), sync(60, 9)), (Some(288), Some(288)), "no sidebar, or a narrow one: as much room beside Code as above Sync");
    assert_eq!(sync(600, 9), Some(288), "a wide sidebar: stays beside Code");
    assert_eq!(sync(340, 9), Some(350), "a sidebar that ends behind Sync: Sync goes past its line");
}

#[test]
fn places() {
    assert_eq!(Span::fit(&[], 0, 100, 20, 500, 5), Some(80), "as near as the end lets it");
    assert_eq!(Span::fit(&spans(&[(0, 100)]), 0, 100, 20, 50, 5), None, "no room");
    assert_eq!(Span::fit(&[], 0, 10, 20, 0, 5), None, "too wide");
    assert_eq!(Span::fit(&spans(&[(40, 60)]), 0, 100, 20, 40, 5), Some(15), "two as near: the first");
}

#[test]
fn how_often() {
    let most_s = |used| (0..6).map(|n| (most(used, n) / 1000).to_string()).collect::<Vec<_>>().join(" ");
    assert_eq!((most_s(true).as_str(), most_s(false).as_str()), ("5 10 20 30 30 30", "12 24 48 60 60 60"), "whole looks: further apart while nothing changes");
    assert_eq!((1..=6).map(|n| (pause(n) / 1000).to_string()).collect::<Vec<_>>().join(" "), "1 2 4 5 5 5", "no icons to be seen: looks again soon, then every 5 s");
    assert_eq!((pause(100_000), most(true, 100_000), most(false, u32::MAX)), (5000, 30_000, 60_000));
}

// A pretend system.

#[derive(Clone)]
struct Node { kind: Kind, place: Place, name: String, scrolls: bool, address: String, kids: Vec<Node> }
fn n(kind: Kind, l: i32, t: i32, w: i32, h: i32, name: &str, kids: Vec<Node>) -> Node { Node { kind, place: Place::new(l, t, l + w, t + h), name: name.into(), scrolls: false, address: String::new(), kids } }
fn button(l: i32, w: i32, name: &str) -> Node { n(Kind::Button, l, 8, w, 28, name, vec![]) }
fn page(wide: i32, name: &str, address: &str, kids: Vec<Node>) -> Node { Node { address: address.into(), ..n(Kind::Document, 0, 0, wide, 1200, name, kids) } }

type Path = Vec<usize>;
struct Piece { path: Path, live: Rc<Cell<i32>> }
impl Drop for Piece { fn drop(&mut self) { self.live.set(self.live.get() - 1); } }

struct World { root: Node, frame: Option<Place>, title: String, is_used: bool, now: u64, is_busy: bool, asked: u32, checks: u32, after: Option<(u32, Box<dyn FnMut(&mut World)>)> }
#[derive(Clone)]
struct Fake { world: Rc<RefCell<World>>, live: Rc<Cell<i32>> }
impl Fake {
    fn new(wide: i32, title: &str, kids: Vec<Node>) -> Fake {
        let root = n(Kind::Other(0), 0, 0, wide, 1200, title, kids);
        Fake { world: Rc::new(RefCell::new(World { root, frame: Some(Place::new(0, 0, wide, 1200)), title: title.into(), is_used: true, now: 0, is_busy: false, asked: 0, checks: 0, after: None })), live: Rc::new(Cell::new(0)) }
    }
    fn piece(&self, path: Path) -> Piece { self.live.set(self.live.get() + 1); Piece { path, live: self.live.clone() } }
    fn change(&self, act: impl FnOnce(&mut World)) { act(&mut self.world.borrow_mut()) }
    /// Something that happens in the middle of a look, once this many more questions were asked.
    fn later(&self, questions: u32, act: impl FnMut(&mut World) + 'static) { self.change(|w| w.after = Some((questions, Box::new(act)))); }
    fn see(&self, app: &'static TargetApp) -> Seen<Piece> { let w = self.world.borrow(); let (f, t) = (w.frame.unwrap(), w.title.clone()); drop(w); look(self, Target { window: 1, app }, f, 1.0, &t).unwrap() }
}
impl Screen for Fake {
    type Piece = Piece;
    fn frame(&self, _: WindowId) -> Option<Place> { self.world.borrow().frame }
    fn scale(&self, _: WindowId) -> f64 { 1.0 }
    fn title(&self, _: WindowId) -> String { self.world.borrow().title.clone() }
    fn is_used(&self, _: WindowId) -> bool { self.world.borrow().is_used }
    fn now(&self) -> u64 { self.world.borrow().now }
    fn root(&self, _: WindowId) -> Result<Piece, Fail> { Ok(self.piece(vec![])) }
    fn kids(&self, of: &Piece, ask: Ask) -> Result<Vec<Kid<Piece>>, Fail> {
        let mut w = self.world.borrow_mut();
        if ask == Ask::All { w.asked += 1; } else { w.checks += 1; }
        if let Some((left, mut act)) = w.after.take() { if left == 0 { act(&mut w); } else { w.after = Some((left - 1, act)); } }
        if w.is_busy { return Err(Fail::Busy); }
        let mut at = &w.root;
        for i in &of.path { at = at.kids.get(*i).ok_or(Fail::Gone)?; }
        Ok(at.kids.iter().enumerate().map(|(i, k)| Kid {
            piece: self.piece(of.path.iter().copied().chain([i]).collect()), place: k.place, kind: k.kind, scrolls: ask == Ask::All && k.scrolls,
            name: if ask == Ask::Places { String::new() } else { k.name.clone() },
        }).collect())
    }
    fn address(&self, of: &Piece) -> Result<String, Fail> {
        let w = self.world.borrow();
        let mut at = &w.root;
        for i in &of.path { at = at.kids.get(*i).ok_or(Fail::Gone)?; }
        Ok(at.address.clone())
    }
}

/// As the real one was in December 2026.
fn claude(chat: &str) -> Fake {
    let message = Node { scrolls: true, ..n(Kind::Group, 288, 0, 1440, 1226, "", vec![button(600, 90, "Copy")]) };
    Fake::new(2048, &format!("{chat} - Claude"), vec![
        n(Kind::Other(0), 1911, 0, 137, 44, "", vec![n(Kind::Button, 1911, 0, 45, 44, "Minimize", vec![])]),
        page(2048, "", "https://claude.ai/shell", vec![]),
        page(2048, "Claude", "https://claude.ai/chat/1", vec![n(Kind::Group, 0, 0, 2048, 1200, "", vec![
            n(Kind::Group, 12, 8, 28, 28, "", vec![n(Kind::Group, 12, 8, 28, 28, "", vec![button(12, 28, "Menu")])]),
            n(Kind::Group, 210, 8, 70, 28, "Sidebar", vec![n(Kind::RadioButton, 211, 9, 34, 26, "Chat", vec![]), n(Kind::RadioButton, 245, 9, 34, 26, "Code", vec![])]),
            n(Kind::Group, 288, 0, 1575, 44, "", vec![n(Kind::ToolBar, 296, 0, 1567, 44, &format!("{chat} controls"), vec![n(Kind::Text, 296, 8, 204, 28, chat, vec![]), button(1803, 28, "Share"), button(1835, 28, "Panel")])]),
            n(Kind::Group, 0, 0, 288, 1200, "Sidebar", vec![n(Kind::Button, 8, 52, 269, 32, "New", vec![])]),
            n(Kind::Group, 288, 44, 1760, 1156, "", vec![message, n(Kind::Group, 288, 60, 400, 600, "Chat messages", vec![n(Kind::Group, 288, 0, 90, 30, "", vec![button(700, 30, "x")])])]),
        ])]),
        page(900, "Shop", "https://shop.example/", vec![button(1000, 50, "Buy")]),
        page(2048, "Evil chat", "https://claude.ai.evil.example/", vec![button(1100, 50, "Buy")]),
    ])
}

/// The title bar of Antigravity, 1416 wide.
fn antigravity(chat: &str) -> Fake {
    let b = |l: i32, r: i32, name: &str| n(Kind::Button, l, 11, r - l, 28, name, vec![]);
    let mut bar = vec![b(20, 62, "Application Menu"), b(66, 94, "Toggle Sidebar"), b(98, 126, "Go Back"), b(130, 158, "Go Forward"), b(162, 190, "Search Conversations"),
        n(Kind::Link, 273, 11, 81, 28, "Project: Shop", vec![])];
    if !chat.is_empty() { bar.push(b(362, 477, &format!("Conversation: {chat}"))); }
    bar.extend([b(1212, 1240, "More actions"), b(1244, 1272, "Toggle Overview Panel"), b(1276, 1304, "Toggle Side Panel"), b(1312, 1340, "Minimize"), b(1342, 1370, "Maximize"), b(1372, 1400, "Close")]);
    Fake::new(1416, "Antigravity", vec![page(1416, "Antigravity", "", vec![n(Kind::Group, 0, 0, 1416, 50, "Title", bar)])])
}

#[test]
fn a_look_at_claude() {
    let f = claude("Fix the shop");
    let seen = f.see(&CLAUDE);
    let l = &seen.look;
    assert_eq!(l.taken, spans(&[(12, 40), (211, 245), (245, 279), (296, 500), (1803, 1831), (1835, 1863)]), "the app's own icons, and nothing of messages, other sites or Windows");
    assert_eq!((l.line, l.wide, l.is_read), (Some(Span::new(287, 288)), 2048, true));
    assert_eq!(l.names[0], "Fix the shop", "the window goes first");
    assert!(!l.names.iter().any(|n| n == "Shop" || n == "Evil chat"), "{:?}", l.names);
    assert!(seen.can_check() && seen.is_still(&f, f.frame(1).unwrap(), 1.0));
    assert!(f.live.get() < 8, "only what holds icons is kept: {}", f.live.get());
    let whole = f.world.borrow().asked;
    assert!(f.world.borrow().checks * 3 <= whole, "a check asks far less: {} of {whole}", f.world.borrow().checks);
    drop(seen);
    assert_eq!(f.live.get(), 0, "all is given back");
}

#[test]
fn nothing_to_check_by() {
    let f = claude("a");
    let mut seen = f.see(&CLAUDE);
    seen.let_go();
    assert!(!seen.can_check() && !seen.is_still(&f, f.frame(1).unwrap(), 1.0), "one that was let go of says nothing about the icons");
    assert_eq!(f.live.get(), 0);
    let bare = Fake::new(1000, "x - Claude", vec![]).see(&CLAUDE);
    assert!(!bare.can_check() && !bare.look.is_read && bare.look.chat_names().is_none(), "an app that tells nothing names no chat");
}

#[test]
fn small_check_tells_changes() {
    let f = claude("a");
    let seen = f.see(&CLAUDE);
    let still = |f: &Fake| seen.is_still(f, f.frame(1).unwrap(), 1.0);
    f.change(|w| w.root.kids[2].kids[0].kids[2].kids[0].kids[1].place.l += 2);
    assert!(!still(&f), "an icon moved");
    f.change(|w| w.root.kids[2].kids[0].kids[2].kids[0].kids[1].place.l -= 2);
    assert!(still(&f));
    f.change(|w| w.root.kids[2].kids[0].kids[2].kids[0].kids.push(button(900, 30, "New")));
    assert!(!still(&f), "an icon came");
    f.change(|w| { w.root.kids[2].kids[0].kids[2].kids[0].kids.pop(); w.is_busy = true; });
    assert!(!still(&f), "a busy app does not tell");
}

#[test]
fn whose_page() {
    for (address, is_own) in [("https://claude.ai/x", true), ("https://www.claude.ai", true), ("HTTPS://CLAUDE.AI:443/", true), ("file:///C:/app/index.html", true), ("", true), ("app://-/index.html", true),
        ("https://notclaude.ai/", false), ("https://claude.ai.evil.com/", false), ("https://claude.ai@evil.com/", false), ("https://evil.com/claude.ai", false), ("https://evil.com\\.claude.ai", false), ("http://", false)] {
        let f = Fake::new(1000, "", vec![page(1000, "Page", address, vec![])]);
        assert_eq!(f.see(&CLAUDE).look.is_read, is_own, "{address}");
    }
}

#[test]
fn a_look_at_antigravity() {
    let f = antigravity("Fix  the shop - Claude");
    let seen = f.see(&ANTIGRAVITY);
    let l = &seen.look;
    assert_eq!(l.taken, spans(&[(20, 62), (66, 94), (98, 126), (130, 158), (162, 190), (273, 354), (362, 477), (1212, 1240), (1244, 1272), (1276, 1304)]), "all but minimize, maximize and close");
    assert_eq!((l.chat_names().unwrap(), l.project.as_deref()), (&["Fix the shop - Claude".to_string()][..], Some("Shop")), "only the button names the chat, not the window or a pane");
    assert!(seen.is_still(&f, f.frame(1).unwrap(), 1.0));
    f.change(|w| w.root.kids[0].kids[0].kids[6].name = "Conversation: Other".into());
    assert!(!seen.is_still(&f, f.frame(1).unwrap(), 1.0), "another chat whose button is just as wide is seen by the small check");
}

#[test]
fn antigravity_names_no_wrong_chat() {
    let none = antigravity("").see(&ANTIGRAVITY).look;
    assert_eq!(none.chat_names(), Some(&[][..]), "no chat is open");
    let f = antigravity("One");
    f.change(|w| { let mut b = w.root.kids[0].kids[0].kids[6].clone(); b.name = "Conversation: Two".into(); w.root.kids[0].kids[0].kids.push(b); });
    assert_eq!(f.see(&ANTIGRAVITY).look.chat_names(), Some(&[][..]), "two names: none can be trusted");
    let f = antigravity("One");
    f.change(|w| w.root.kids[0].kids[0].kids[6].place = Place::new(362, 300, 477, 328));
    assert_eq!(f.see(&ANTIGRAVITY).look.chat_names(), Some(&[][..]), "a button further down, as in a list of chats, is not the title bar's");
    let f = antigravity("Long");
    f.change(|w| w.root.kids[0].kids[0].kids[6].place.r = 1200);
    let l = f.see(&ANTIGRAVITY).look;
    assert!(l.names == ["Long"] && l.taken.contains(&Span::new(362, 1200)), "a name over half the window counts too");
    // In a box as small as an icon, which itself stays the same.
    let f = antigravity("One");
    f.change(|w| { let k = &mut w.root.kids[0].kids[0].kids; let b = k.remove(6); k.push(n(Kind::Group, 362, 11, 115, 28, "", vec![b])); });
    let seen = f.see(&ANTIGRAVITY);
    f.change(|w| w.root.kids[0].kids[0].kids.last_mut().unwrap().kids[0].name = "Conversation: Two".into());
    assert!(seen.look.names == ["One"] && !seen.is_still(&f, f.frame(1).unwrap(), 1.0));
}

// The rounds, with a pretend clock.

const HERE: Target = Target { window: 1, app: &CLAUDE };
/// Goes on for this long, as the thread does. Gives what was told.
fn run(r: &mut Rounds<Fake>, ms: u64) -> Vec<Look> {
    let end = r.screen.now() + ms;
    let mut told = vec![];
    while r.screen.now() < end {
        let (next, look) = r.round(&|| Some(HERE));
        told.extend(look);
        let wait = match next { Next::Settle => 50, Next::Again => 1, Next::Rest => if r.due > 0 || r.screen.is_used(1) { 1000 } else { 4000 } };
        r.screen.change(|w| w.now += wait);
    }
    told
}

#[test]
fn quiet_rounds() {
    let mut r = Rounds::new(claude("a"));
    let told = run(&mut r, 3000);
    assert_eq!(told.len(), 1);
    assert!(told[0].taken.contains(&Span::new(287, 288)), "the sidebar's line is taken too");
    r.looks = 0;
    assert!(run(&mut r, 60_000).is_empty());
    assert!((3..=4).contains(&r.looks), "in front: whole looks after 5, 10, 20 and 30 s: {}", r.looks);
    r.screen.change(|w| w.is_used = false);
    r.looks = 0;
    run(&mut r, 600_000);
    assert!((8..=11).contains(&r.looks), "not used: once a minute: {}", r.looks);
}

#[test]
fn dragged() {
    let mut r = Rounds::new(claude("a"));
    run(&mut r, 3000);
    r.looks = 0;
    let checks = r.screen.world.borrow().checks;
    for i in 1..60 {
        r.screen.change(|w| w.frame = Some(Place::new(0, i, 2048, 1200 + i)));
        assert_eq!(r.round(&|| Some(HERE)), (Next::Settle, None));
    }
    assert_eq!((r.looks, r.screen.world.borrow().checks), (0, checks), "nothing is asked while the window moves");
    run(&mut r, 2500);
    assert_eq!(r.looks, 2, "and two looks once it stays put");
}

#[test]
fn another_chat_meanwhile() {
    let mut r = Rounds::new(claude("Old"));
    run(&mut r, 3000);
    r.due = 2;
    // Opened in the middle of a look: names of both must never be told.
    r.screen.later(3, |w| { w.title = "New - Claude".into(); w.root.kids[2].kids[0].kids[2].kids[0].name = "New controls".into(); });
    let told = run(&mut r, 3000);
    assert!(told.len() == 1 && told[0].names[0] == "New" && !told[0].names.iter().any(|n| n == "Old"), "{told:?}");
    // A name that never holds: then no chat is told.
    let f = claude("Old");
    let mut r = Rounds::new(f.clone());
    run(&mut r, 3000);
    for i in 0..3 { f.later(2, move |w| w.title = format!("{i} - Claude")); r.due = 2; if let (_, Some(l)) = r.round(&|| Some(HERE)) { assert!(i == 2 && l.chat_names().is_none() && !l.taken.is_empty()); } else { assert!(i < 2); } }
    // The small check is not even asked when the window has another name.
    let mut r = Rounds::new(claude("Old"));
    run(&mut r, 3000);
    r.screen.change(|w| w.title = "New - Claude".into());
    assert_eq!(run(&mut r, 1000)[0].names[0], "New");
}

#[test]
fn another_window_meanwhile() {
    let mut r = Rounds::new(claude("Old"));
    run(&mut r, 1000);
    r.due = 2;
    let asks = Cell::new(0);
    let (next, look) = r.round(&|| { asks.set(asks.get() + 1); Some(Target { window: asks.get(), app: &CLAUDE }) });
    assert_eq!((next, look), (Next::Again, None), "a look at the window before is not told");
    r.round(&|| None);
    assert_eq!(r.screen.live.get(), 0, "out of sight: nothing of the app is held");
}

#[test]
fn busy_or_covered() {
    let mut r = Rounds::new(claude("a"));
    run(&mut r, 3000);
    r.screen.change(|w| w.is_busy = true);
    r.due = 1;
    let told = run(&mut r, 1);
    assert!(told[0].chat_names().is_none() && told[0].taken.contains(&Span::new(1803, 1831)), "no name, but the icons as they last were");
    r.looks = 0;
    assert!(run(&mut r, 60_000).is_empty());
    assert!((11..=16).contains(&r.looks), "soon, then every 5 s: {}", r.looks);
    r.screen.change(|w| w.is_busy = false);
    assert!(run(&mut r, 6000)[0].is_read);
    // Closed in the middle of a look.
    r.due = 1;
    r.screen.later(3, |w| w.frame = None);
    assert!(r.round(&|| Some(HERE)).1.is_none_or(|l| !l.is_read));
}

#[test]
fn what_words_are_sent_to() {
    let read = |chat: &str| Look { window: 1, title: format!("{chat} - Claude"), is_read: true, names: vec![chat.into()], ..Look::default() };
    let unread = Look { window: 1, title: "A - Claude".into(), ..Look::default() };
    let mut r = Recent::default();
    assert_eq!(r.names(&CLAUDE, "A - Claude", 0), None, "nothing read yet");
    r.take(read("A"), 0);
    let a = Some(&["A".to_string()][..]);
    assert_eq!(r.names(&CLAUDE, "A - Claude", 90_000), a);
    assert_eq!(r.names(&CLAUDE, "B - Claude", 90_000), Some(&[][..]), "another name by now: no chat until it is looked at");
    r.take(unread.clone(), 100_000);
    assert_eq!((r.names(&CLAUDE, "A - Claude", 109_000), r.names(&CLAUDE, "A - Claude", 110_000), r.names(&CLAUDE, "B - Claude", 101_000)), (a, Some(&[][..]), Some(&[][..])), "for a moment, what it said last");
    r.take(Look { window: 2, ..unread.clone() }, 101_000);
    assert_eq!(r.names(&CLAUDE, "A - Claude", 101_000), Some(&[][..]), "another window");
    let mut r = Recent::default();
    r.take(read("A"), 0);
    r.take(unread, 1);
    assert_eq!(r.names(&ANTIGRAVITY, "A - Claude", 2), Some(&[][..]), "Antigravity's window does not say which chat it is: no guess");
}

#[test]
fn look_now_is_sure() {
    let f = claude("A");
    assert_eq!(look_now(&f, HERE).unwrap().names[0], "A");
    f.later(3, |w| w.title = "B - Claude".into());
    assert!(look_now(&f, HERE).is_none(), "changed meanwhile");
    f.change(|w| w.is_busy = true);
    assert!(look_now(&f, HERE).is_none());
}

#[test]
fn a_thread_of_its_own() {
    let (tell, told) = std::sync::mpsc::channel();
    let watch = Watch::start(|| Some(claude("a")), move |l| { let _ = tell.send(l); }).unwrap();
    watch.set_target(Some(HERE));
    assert_eq!(told.recv_timeout(std::time::Duration::from_secs(5)).unwrap().names[0], "a");
    assert!(watch.looks() >= 1);
    drop(watch);
    assert!(matches!(told.recv_timeout(std::time::Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected)), "dropped: the thread ends");
}
