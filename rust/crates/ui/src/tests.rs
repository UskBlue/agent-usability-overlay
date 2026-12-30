//! The parts of FoldTest, GlowTest, ProjectTest, FlickerTest and ExtraTests that are about drawing, and input as a person gives it.
use crate::*;
use overlay_model::{time::{Ms, HOUR, MINUTE}, *};
use std::collections::HashMap;

const NOW: Ms = 1_798_134_755_024;
fn clock() -> Clock { Clock { now: NOW, short: |_| "14:06".into() } }
const T: Theme = Theme::DARK;
fn chat(id: &str, title: &str) -> Chat { Chat { id: id.into(), title: title.into(), color: "#4C8DF6".into(), ..Default::default() } }
fn words<A>(e: &El<A>) -> Vec<String> { e.all().iter().filter_map(|e| e.words()).collect() }
fn has(w: &[String], one: &str) -> bool { w.iter().any(|x| x == one) }
fn list(s: &Snapshot, l: &Lists) -> El<ListAction> { usage(s, l, &T, &clock()) }

struct Pasteboard(String);
impl Host for Pasteboard { fn copy(&mut self, w: &str) -> bool { self.0 = w.into(); true } fn paste(&mut self) -> Option<String> { Some(self.0.clone()) } }

// ---- The usage button ----

fn busy_pill(is_busy: bool, pc: Option<&str>) -> El<()> {
    let mut s = Snapshot::default();
    s.chats.push(Chat { percent: Some(22), is_open: true, ..chat("a", "Made up") });
    s.chats.push(Chat { percent: Some(9), is_busy, pc: pc.map(Into::into), ..chat("b", "Made up too") });
    pill(&s, &T, false, false)
}
fn lights<A>(e: &El<A>) -> usize { e.all().iter().filter(|e| matches!(e.kind, Kind::Shape(Shape::Glow { .. }))).count() }

#[test]
fn glow() {
    let t = Text::new();
    let mut v = View::new(1.0);
    v.open(&t, busy_pill(true, None), 0, false);
    assert_eq!(lights(v.tree().unwrap()), 1, "a chat at work: one light behind the ring");
    let (w, h) = v.size();
    let mut px = vec![0; (w * h * 4) as usize];
    assert!(v.draw(&t, &mut px, true, 1000).is_some());
    let first = px.clone();
    for now in [1300, 1600, 9000] { v.set(&t, busy_pill(true, None), now); assert_eq!((v.draw(&t, &mut px, false, now), v.next(now)), (None, None), "nothing in the button moves by itself"); }
    assert_eq!(lights(&busy_pill(false, None)), 0, "no chat at work: no light");
    v.set(&t, busy_pill(false, None), 9000);
    assert!(v.draw(&t, &mut px, false, 9000).is_some() && px != first, "and that can be seen");
    assert_eq!(lights(&busy_pill(true, Some("OtherPC"))), 0, "a chat at work on another PC: no light");
}

#[test]
fn pill_words() {
    let mut s = Snapshot::default();
    let w = |s: &Snapshot| words(&pill::<()>(s, &T, false, false)).join("");
    assert_eq!(w(&s), "Usage");
    s.chats.push(Chat { percent: Some(22), is_open: true, ..chat("a", "Made up") });
    assert_eq!(w(&s), "~22%");
    s.limits.push(Limit { kind: "five_hour".into(), percent: 80.0, resets_at: Some(time::now() - 5000) });
    assert_eq!(w(&s), "Fresh 5 hours");
    s.chats[0].is_waiting = true;
    assert_eq!(w(&s), "1 waiting");
}

#[test]
fn the_ring_unwinds_once() {
    let t = Text::new();
    let mut s = Snapshot::default();
    s.limits.push(Limit { kind: "five_hour".into(), percent: 80.0, resets_at: Some(time::now() - 5000) });
    let mut v = View::new(1.0);
    v.set(&t, pill::<()>(&s, &T, false, false), 0);
    let mut px = vec![0; (v.size().0 * v.size().1 * 4) as usize];
    v.draw(&t, &mut px, true, 0);
    let green = |px: &[u8]| px.chunks(4).filter(|p| p[1] > 150 && p[2] < 90).count();
    let full = green(&px);
    assert_eq!(v.next(10), Some(15));
    let d = v.draw(&t, &mut px, false, 700).unwrap();
    assert!(d.w() < 30, "only the ring is drawn again: {d:?}");
    let half = green(&px);
    // A click on it in the meantime does not start it anew.
    v.set(&t, pill::<()>(&s, &T, true, false), 800);
    v.draw(&t, &mut px, false, 2700);
    assert!(full > half && half > green(&px) && green(&px) == 0, "{full} {half} {}", green(&px));
    assert_eq!((v.next(2800), v.draw(&t, &mut px, false, 2800)), (None, None), "and then it rests");
}

// ---- The usage list ----

#[test]
fn projects_fold_out() {
    let mut s = Snapshot::default();
    s.pcs = HashMap::from([("B".into(), NOW), ("C".into(), NOW)]);
    s.chats.push(Chat { project: Some("Site".into()), project_id: Some("C:\\Site".into()), window_tokens: 1, ..chat("1", "one") });
    s.chats.push(Chat { pc: Some("B".into()), project: Some("Site".into()), window_tokens: 9, is_waiting: true, ..chat("2", "two") });
    s.chats.push(Chat { pc: Some("C".into()), window_tokens: 9, ..chat("3", "three") });
    let mut l = Lists::default();
    let w = words(&list(&s, &l));
    assert!(!has(&w, "one") && !has(&w, "two") && w.iter().filter(|x| *x == "Site").count() == 2 && has(&w, "1 waiting for you"), "folded at first, and still tells that a chat waits");
    let click = |l: &mut Lists| { let a = list(&s, l).click("Chats").unwrap(); assert_eq!(l.act(a, &s), None); words(&list(&s, l)) };
    let w = click(&mut l);
    assert!(has(&w, "three") && !has(&w, "one") && !has(&w, "two"), "a click shows that project's chats alone");
    assert!(!has(&click(&mut l), "three"), "another click hides them");
    for p in s.projects() { l.unfolded.insert(p.key); }
    let w = words(&list(&s, &l));
    assert!(has(&w, "one") && has(&w, "two") && has(&w, "three") && !has(&w, "1 waiting for you"), "all can be open at once");
}

#[test]
fn usage_words() {
    let none = words(&list(&Snapshot::default(), &Lists::default()));
    assert!(has(&none, "No Code chats in the last 24h") && has(&none, "Limits show once a Code chat has replied") && !none.iter().any(|w| w.contains("Cloud chats")));
    let mut s = Snapshot::default();
    s.app = App::Antigravity;
    assert!(!words(&list(&s, &Lists::default())).join("|").contains("Code"), "another app has no Code chats");
    assert!(has(&words(&list(&s, &Lists::default())), "Disconnect Antigravity"));
    for (need, part) in [(LimitsNeed::Wait, "Asking Antigravity"), (LimitsNeed::Program, "install Google's Antigravity CLI"), (LimitsNeed::Answer, "gave no answer"), (LimitsNeed::None, "no limits for this account")] {
        s.limits_need = need;
        assert!(words(&list(&s, &Lists::default())).join("|").contains(part), "{part}");
    }
    s.needs_plugin = true;
    let mut l = Lists::default();
    l.plugin_words = "It is read-only".into();
    let w = words(&list(&s, &l));
    assert!(has(&w, "Connect Antigravity") && has(&w, "It is read-only") && !has(&w, "Disconnect Antigravity"));
    s.needs_plugin = false;
    s.app = App::Claude;
    s.is_reading = true;
    assert!(has(&words(&list(&s, &Lists::default())), "Reading your chats..."));
    let limit = |kind: &str, percent, left: Ms| Limit { kind: kind.into(), percent, resets_at: Some(NOW + left) };
    let mut say = |five: Limit, week: Limit, full, at| { s.limits = vec![five, week]; s.full_at = full; s.limits_at = at; words(&list(&s, &Lists::default())).join("|") };
    let w = say(limit("five_hour", 62.0, 150 * MINUTE), limit("seven_day", 58.0, 84 * HOUR), FullAt::At(NOW + HOUR), NOW);
    for part in ["5-hour", "62%", "resets in 2h 30m", "full around 14:06", "Weekly", "58%", "resets in 3d 12h", "even pace is 50%"] { assert!(w.contains(part), "{part}: {w}"); }
    let w = say(limit("five_hour", 62.0, -5), limit("spend_limit", 158.0, 84 * HOUR), FullAt::Lasts, NOW - 3 * HOUR);
    for part in ["0%|5-hour|has reset", "100%|Spend", "Limits read 3h 0m ago"] { assert!(w.contains(part), "{part}: {w}"); }
    assert!(!w.contains("you'll make it"));
    assert!(say(limit("five_hour", 6.0, 5), limit("seven_day", 1.0, 5), FullAt::Lasts, NOW).contains("you'll make it to the reset"));
    assert!(say(limit("five_hour", 6.0, 5), limit("seven_day", 1.0, 5), FullAt::At(NOW - 1), NOW).contains("about to run out"));
}

#[test]
fn long_names_give_way() {
    let mut s = Snapshot::default();
    s.chats.push(Chat { project: Some("W".repeat(200)), project_id: Some("w".into()), ..chat("1", "t") });
    let t = Text::new();
    let mut v = View::new(1.0);
    v.set(&t, list(&s, &Lists::default()), 0);
    assert_eq!(v.size().0, 420);
    let all = v.tree().unwrap().all();
    let at = |starts: &str| all.iter().find(|e| e.words().is_some_and(|w| w.starts_with(starts))).unwrap().laid.at;
    assert!(at("WWW").w < 200.0 && at("1 chat").w > 20.0, "a very long name is cut, its count stays: {} and {}", at("WWW").w, at("1 chat").w);
    assert!(at("1 chat").x + at("1 chat").w < at("-").x + 48.0);
}

#[test]
fn a_moment_later_nothing_is_drawn() {
    let s = sample::shot(NOW);
    let at = |ms| usage(&s, &sample::lists(), &T, &Clock { now: NOW + ms, short: |_| "14:06".into() });
    assert!(at(200) == at(1200) && at(200) != at(61_000), "only once a minute");
}

#[test]
fn sample_adds_up() { assert!(sample::shot(NOW).projects().iter().all(|p| p.percent == Some(p.chats.iter().filter_map(|c| c.percent).sum()))); }

// ---- Logistics ----

#[test]
fn show_more() {
    let mut s = Snapshot::default();
    s.chats.push(chat("t", "T"));
    for i in 0..35 { s.files.push(FileUse { path: format!("C:\\Shop\\f{i}.txt"), at: NOW, is_made: false, chats: vec!["t".into()] }); }
    let mut l = Lists::default();
    let look = |l: &Lists| { let w = words(&logistics(&s, l, &T, &clock())); format!("{} {}", w.iter().filter(|w| w.contains("  in Shop")).count(), w.iter().find(|w| w.starts_with("Show ")).cloned().unwrap_or_default()) };
    let mut steps = vec![look(&l)];
    for _ in 0..3 { let more = logistics(&s, &l, &T, &clock()).all().iter().find(|e| e.on == Some(ListAction::MoreFiles)).unwrap().on.clone().unwrap(); l.act(more, &s); steps.push(look(&l)); }
    assert_eq!(steps.join(", "), "8 Show more (27), 28 Show more (7), 35 Show less, 8 Show more (27)");
    s.files.truncate(8);
    let e = logistics(&s, &Lists::default(), &T, &clock());
    assert!(!words(&e).iter().any(|w| w.starts_with("Show ")), "no \"Show more\" when all fit");
    assert_eq!(e.click("f3.txt  in Shop"), Some(ListAction::Reveal("C:\\Shop\\f3.txt".into())));
    assert_eq!(Lists::default().act(ListAction::Reveal("x".into()), &s), Some(ListAction::Reveal("x".into())), "that is for the app");
}

// ---- The bar ----

#[test]
fn bar_rows() {
    let mut b = Bar { ideas: "50".into(), own: vec![("Explain".into(), "\u{E82F}".into())], ..Default::default() };
    let tips = |b: &Bar, r: Row| b.row(r, false, &T).all().iter().filter_map(|e| e.tip.as_ref().map(|t| t.text.clone())).collect::<Vec<_>>();
    assert_eq!(tips(&b, Row::Middle), ["GalleryWalk: 50 ideas. Sends to the project on screen", "Open a Code chat first", "Start a new project, with its work sorted from day one", "Open a Code chat or a project first", "Open a Code chat first", "Explain. Sends to the project on screen", "My overlay buttons and keys"]);
    b.here = Some(Chat { can_take_prompts: true, ..chat("h", "Holiday plan") });
    assert_eq!(tips(&b, Row::Middle)[..6], ["GalleryWalk: 50 ideas. Sends to: Holiday plan", "Continue \"Holiday plan\" in a new chat", "Start a new project, with its work sorted from day one", "Ask for a progress report. Sends to: Holiday plan", "Save a copy of this project", "Explain. Sends to: Holiday plan"]);
    assert_eq!(tips(&b, Row::Left), ["Get the latest version of the overlay", "Overlay settings"]);
    assert_eq!(b.row(Row::Middle, false, &T).click("Continue with New"), Some(BarAction::StartNew));
    assert_eq!(b.row(Row::Middle, false, &T).click("New project"), Some(BarAction::StartProject));
    assert_eq!(b.row(Row::Middle, false, &T).click("Progress"), Some(BarAction::StartReport));
    b.asks = "every 2 hours".into();
    assert_eq!(tips(&b, Row::Middle)[3], "Ask for a progress report. Sends to: Holiday plan. Also asks by itself, every 2 hours");
    assert_eq!(b.row(Row::Middle, false, &T).click("Progress"), Some(BarAction::StartReport));
    b.asks = "every 2 hours".into();
    assert_eq!(tips(&b, Row::Middle)[3], "Ask for a progress report. Sends to: Holiday plan. Also asks by itself, every 2 hours");
    assert!(words(&b.row(Row::Middle, true, &T)).iter().all(|w| !w.contains("Gallery")), "without words where there is no room");
    b.says.save = "Saving...".into();
    assert!(has(&words(&b.row(Row::Middle, false, &T)), "Saving...") && !has(&words(&b.row(Row::Left, false, &T)), "Saving..."));
    b.shown.save = false;
    assert!(has(&words(&b.row(Row::Left, false, &T)), "Saving..."), "a hidden button's words show at the dots");
    let o = Order::default();
    assert_eq!((row_of(Menu::Saves, b.shown, &o), row_of(Menu::Walk, b.shown, &o).0), ((Row::Left, anchor(Menu::Settings)), Row::Middle));
    b.shown = Shown { sync: false, walk: false, new: false, project: false, report: false, save: false, own: false, logistics: false, usage: false };
    assert!(b.row(Row::Right, false, &T).all().len() == 1 && b.row(Row::Middle, false, &T).all().len() == 1 && b.row(Row::Left, false, &T).click("nothing").is_none());
    b.open = Some(Menu::Settings);
    assert!(tips(&b, Row::Left).is_empty(), "no tip over an open menu");
}

#[test]
fn an_order_of_ones_own() {
    let of = |s: &str| Order::of(&s.split(',').map(String::from).collect::<Vec<_>>());
    let first = Order::default();
    assert!(Order::of(&[]) == first && first.names().is_empty(), "the first order is not kept");
    assert_eq!(Item::ALL.map(|i| i.name()).join(","), "Sync,GalleryWalk,Continue with New,New project,Progress report,Save point,My overlay buttons,Logistics,Usage", "the names of the settings");
    // Within a row, to its end, and to another row.
    let o = first.moved(Item::Save, Gap { row: Row::Middle, before: Some(Item::Walk) });
    assert_eq!(o.row(Row::Middle), [Item::Save, Item::Walk, Item::New, Item::Project, Item::Report, Item::Own]);
    let o = o.moved(Item::Usage, Gap { row: Row::Left, before: Some(Item::Sync) }).moved(Item::Walk, Gap { row: Row::Right, before: None });
    assert_eq!((o.row(Row::Left), o.row(Row::Right)), (&[Item::Usage, Item::Sync][..], &[Item::Logistics, Item::Walk][..]));
    assert_eq!(Order::of(&o.names()), o, "kept and read again");
    assert_eq!(o.moved(Item::Walk, Gap { row: Row::Right, before: Some(Item::Walk) }), o);
    assert_eq!(o.moved(Item::Walk, Gap { row: Row::Middle, before: Some(Item::New) }).moved(Item::Save, Gap { row: Row::Middle, before: Some(Item::Own) }).moved(Item::Usage, Gap { row: Row::Right, before: None }), first, "and all the way back");
    // Broken lists: every button is there once.
    for broken in ["x", "|,|,|,|,Sync", "Usage,Usage,|,Usage", "Save point,|,,Nonsense", "Logistics"] {
        let o = of(broken);
        let mut all = [o.row(Row::Left), o.row(Row::Middle), o.row(Row::Right)].concat();
        all.sort_by_key(|i| *i as u8);
        assert_eq!(all, Item::ALL, "{broken}");
    }
    assert_eq!(of("Sync,|,Save point,GalleryWalk,Continue with New,Progress report,My overlay buttons,|,Logistics,Usage").row(Row::Middle), [Item::Save, Item::Walk, Item::New, Item::Project, Item::Report, Item::Own], "one of a newer version comes after its neighbour");
}

#[test]
fn a_dragged_button() {
    let t = Text::new();
    let mut b = Bar { ideas: "50".into(), ..Default::default() };
    let size = |b: &Bar, row, is_tight| { let mut v = View::new(1.0); v.set(&t, b.row(row, is_tight, &T), 0); v.size() };
    let places = |b: &Bar, row| { let mut v = View::new(1.0); v.set(&t, b.row(row, false, &T), 0); b.items(row).iter().map(|i| v.rect_of(i.id()).unwrap()).collect::<Vec<_>>() };
    let was = [Row::Left, Row::Middle, Row::Right].map(|r| (size(&b, r, false), size(&b, r, true), places(&b, r)));
    for (row, before) in [(Row::Left, Some(Item::Sync)), (Row::Left, None), (Row::Middle, Some(Item::Walk)), (Row::Middle, Some(Item::Save)), (Row::Middle, None), (Row::Right, Some(Item::Usage)), (Row::Right, None)] {
        b.drag = Some((Item::New, Some(Gap { row, before })));
        assert_eq!([Row::Left, Row::Middle, Row::Right].map(|r| (size(&b, r, false), size(&b, r, true), places(&b, r))), was, "the mark moves nothing: {row:?} {before:?}");
        for r in [Row::Left, Row::Middle, Row::Right] { assert_eq!(b.row(r, false, &T).all().iter().filter(|e| e.id == Some("bar mark".into())).count(), (r == row) as usize); }
    }
    // The same buttons in another row do the same, and their menus go along.
    (b.drag, b.order) = (None, Order::default().moved(Item::Walk, Gap { row: Row::Left, before: None }));
    assert_eq!(b.row(Row::Left, false, &T).click("GalleryWalk"), Some(BarAction::StartWalk));
    assert_eq!((b.row(Row::Middle, false, &T).click("GalleryWalk"), row_of(Menu::Walk, b.shown, &b.order)), (None, (Row::Left, anchor(Menu::Walk))));
    // A row that has become empty is out of sight, but can be dragged to.
    for i in Item::ALL { b.order = b.order.moved(i, Gap { row: Row::Left, before: None }); }
    assert_eq!((size(&b, Row::Middle, false).0, size(&b, Row::Right, false).0), (0, 0));
    b.drag = Some((Item::Save, None));
    assert_eq!((size(&b, Row::Middle, false), size(&b, Row::Right, false)), ((64, 26), (64, 26)));
}

#[test]
fn icons_only() {
    let mut b = Bar { is_icons: true, shot: sample::shot(NOW), own: vec![("Explain".into(), "\u{E82F}".into()), ("No sign".into(), String::new())], ..Default::default() };
    let say = |b: &Bar, r: Row| words(&b.row(r, false, &T)).into_iter().filter(|w| w.chars().any(|c| c.is_ascii_alphanumeric())).collect::<Vec<_>>();
    let tips = |b: &Bar, r: Row| b.row(r, false, &T).all().iter().filter_map(|e| e.tip.as_ref().map(|t| t.text.clone())).collect::<Vec<_>>();
    assert_eq!(say(&b, Row::Middle), ["No sign"], "a button without an icon keeps its name, or nothing would be left of it");
    assert_eq!((say(&b, Row::Right), say(&b, Row::Left)), (vec!["1".to_string()], vec![]), "how many chats wait stays");
    // Every button can still be told apart by pointing at it.
    let all = tips(&b, Row::Middle);
    for (i, name) in ["GalleryWalk", "Continue with New. ", "Start a new project", "Progress. ", "Save point. ", "Explain", "No sign", "My overlay buttons"].into_iter().enumerate() { assert!(all[i].starts_with(name), "{name}: {all:?}"); }
    assert_eq!(tips(&b, Row::Right), ["Logistics. 1 file changed by more than one chat", "Usage. 1 chat waits for you. Essay help"]);
    b.says.save = "Saving...".into();
    assert_eq!(say(&b, Row::Middle), ["Saving...", "No sign"], "how it goes still shows");
    for c in &mut b.shot.chats { c.is_waiting = false; }
    assert_eq!(say(&b, Row::Right), ["~22%"]);
    b.shot = Snapshot::default();
    assert!(say(&b, Row::Right).is_empty());
    assert_eq!(tips(&b, Row::Right)[1], "Usage");
    b.is_icons = false;
    assert_eq!(say(&b, Row::Right), ["Logistics", "Usage"]);
}

/// Pressed again and again: each click does one thing, and nothing is drawn that did not change.
#[test]
fn quick_clicks() {
    let t = Text::new();
    let mut b = Bar { shot: sample::shot(NOW), ..Default::default() };
    let mut v = View::new(1.0);
    v.set(&t, b.row(Row::Right, false, &T), 0);
    let mut px = vec![0; (v.size().0 * v.size().1 * 4) as usize];
    v.draw(&t, &mut px, true, 0);
    let r = v.rect_of(anchor(Menu::Usage)).unwrap();
    let (x, y) = ((r.l + r.r) / 2, (r.t + r.b) / 2);
    let mut turns = 0;
    for i in 0..26 {
        let now = i * 50;
        assert!(v.input(&t, &mut NoHost, Input::Down { x, y, clicks: 1, shift: false }, now).actions.is_empty());
        // The list is read anew in the middle of a click.
        v.set(&t, b.row(Row::Right, false, &T), now);
        let a = v.input(&t, &mut NoHost, Input::Up { x, y }, now + 5).actions;
        assert_eq!(a, [BarAction::Turn(Menu::Usage)]);
        turns += 1;
        b.open = if b.open.is_some() { None } else { Some(Menu::Usage) };
        v.set(&t, b.row(Row::Right, false, &T), now + 5);
        assert!(v.draw(&t, &mut px, false, now + 5).is_some());
        assert_eq!(v.draw(&t, &mut px, false, now + 6), None);
        assert_eq!(v.rect_of(anchor(Menu::Usage)), Some(r), "it stays in its place");
    }
    assert_eq!(turns, 26);
    v.input(&t, &mut NoHost, Input::Down { x, y, clicks: 1, shift: false }, 9000);
    assert!(v.input(&t, &mut NoHost, Input::Up { x: 3, y }, 9000).actions.is_empty(), "let go on another button: nothing");
    v.input(&t, &mut NoHost, Input::Leave, 9001);
    v.draw(&t, &mut px, false, 9001);
    v.input(&t, &mut NoHost, Input::Move { x, y }, 9002);
    let d = v.draw(&t, &mut px, false, 9002).unwrap();
    assert!(d.l > 3, "only what the pointer came to is drawn: {d:?}");
}

/// The picture after any changes is the same as one drawn anew: no part is forgotten.
#[test]
fn small_changes_leave_nothing_behind() {
    let t = Text::new();
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        let mut l = Lists::default();
        let s = sample::shot(NOW);
        let mut v = View::new(scale);
        v.open(&t, list(&s, &l), 0, true);
        let mut px = vec![0; (v.size().0 * v.size().1 * 4) as usize];
        let mut size = v.size();
        let mut is_new = true;
        for i in 0..40i32 {
            let now = i as Ms * 60;
            let (x, y) = (i * 37 % size.0, i * 91 % size.1);
            let mut a = v.input(&t, &mut NoHost, Input::Move { x, y }, now).actions;
            if i % 3 == 0 { a.extend(v.input(&t, &mut NoHost, Input::Down { x, y, clicks: 1, shift: false }, now).actions); }
            if i % 3 == 1 { a.extend(v.input(&t, &mut NoHost, Input::Up { x, y }, now).actions); }
            for a in a { l.act(a, &s); }
            if i % 5 == 0 { l.act(ListAction::Fold("|Holiday".into()), &s); }
            v.set(&t, list(&s, &l), now);
            if v.size() != size { size = v.size(); px = vec![0; (size.0 * size.1 * 4) as usize]; is_new = true; }
            v.draw(&t, &mut px, is_new, now);
            is_new = false;
            if now > 400 && i % 2 == 1 - i / 15 % 2 {
                let mut again = vec![0; px.len()];
                let mut w = View::new(scale);
                w.motion = false;
                w.set(&t, list(&s, &l), now);
                w.input(&t, &mut NoHost, Input::Move { x, y }, now);
                if i % 3 == 0 { w.input(&t, &mut NoHost, Input::Down { x, y, clicks: 1, shift: false }, now); }
                w.draw(&t, &mut again, true, now);
                assert!(px == again, "at {scale}, step {i}");
            }
        }
    }
}

// ---- Folding ----

#[test]
fn a_menu_slides_down() {
    let t = Text::new();
    let s = sample::shot(NOW);
    let mut v = View::new(1.0);
    v.open(&t, list(&s, &Lists::default()), 1000, true);
    let (w, h) = v.size();
    let mut px = vec![0; (w * h * 4) as usize];
    v.draw(&t, &mut px, true, 1000);
    assert!(px.iter().all(|b| *b == 0), "clear at first");
    let at = |px: &[u8]| px[((h / 2 * w + w / 2) * 4 + 3) as usize];
    let mut last = 0;
    for ms in [20, 60, 120] { v.draw(&t, &mut px, false, 1000 + ms); let a = at(&px); assert!(a > last && a < 255, "{a}"); last = a; }
    let mut now = 1000;
    while let Some(n) = v.next(now) { now += n.max(1); v.draw(&t, &mut px, false, now); assert!(now < 1500, "it comes to rest"); }
    let (_, _, rest) = picture(&t, &list(&s, &Lists::default()), 1.0);
    assert!(px == rest && at(&px) == 255);
    v.motion = false;
    v.open(&t, list(&s, &Lists::default()), 5000, true);
    v.draw(&t, &mut px, true, 5000);
    assert!(px == rest && v.next(5000).is_none(), "at once where motion is off");
    v.close();
    assert_eq!((v.size(), v.draw(&t, &mut px, true, 5000)), ((0, 0), None));
}

#[test]
fn a_high_menu_scrolls() {
    let t = Text::new();
    let tall = |n: usize| menu(column((0..n).map(|i| clickable(text(format!("row {i}"), T.text, 12.0), &T, "", i)).collect()), 200.0, &T);
    let mut v = View::new(1.0);
    v.open(&t, tall(100), 0, false);
    let whole = v.size();
    v.max_height(&t, 400);
    assert_eq!(v.size(), (whole.0 + 9, 400));
    for _ in 0..100 { v.input(&t, &mut NoHost, Input::Wheel { x: 50, y: 50, by: -1.0 }, 0); }
    let click = |v: &mut View<usize>, y| { v.input(&t, &mut NoHost, Input::Down { x: 50, y, clicks: 1, shift: false }, 0); v.input(&t, &mut NoHost, Input::Up { x: 50, y }, 0).actions };
    assert_eq!(click(&mut v, 380), [99], "the end can be reached");
    // The thumb goes along with the pointer, and its track does nothing by itself.
    v.input(&t, &mut NoHost, Input::Down { x: 204, y: 390, clicks: 1, shift: false }, 0);
    v.input(&t, &mut NoHost, Input::Move { x: 300, y: -500 }, 0);
    v.input(&t, &mut NoHost, Input::Up { x: 300, y: -500 }, 0);
    assert_eq!(click(&mut v, 20), [0]);
    // A list in a list: the inner one first, then the outer.
    let inner = |_| menu(column(vec![scroll("in", column((0..50).map(|i| text::<()>(format!("{i}"), T.text, 12.0)).collect()), 100.0), room(500.0)]), 200.0, &T);
    let mut v = View::new(1.0);
    v.set(&t, inner(0), 0);
    v.max_height(&t, 300);
    v.input(&t, &mut NoHost, Input::Wheel { x: 50, y: 50, by: -1.0 }, 0);
    assert_eq!(v.scrolled("in"), 48.0);
    v.set(&t, inner(1), 0);
    assert_eq!(v.scrolled("in"), 48.0, "and it stays there in the next tree");
    for _ in 0..30 { v.input(&t, &mut NoHost, Input::Wheel { x: 50, y: 50, by: -1.0 }, 0); }
    assert!(v.scrolled("in") > 600.0 && v.scrolled(Id("overlay-ui panel", 0)) > 0.0);
    v.open_keeping(&t, inner(1), 0, false, &["in".into()]);
    assert!(v.scrolled("in") > 600.0);
    v.open(&t, inner(1), 0, false);
    assert_eq!(v.scrolled("in"), 0.0, "opened again: from the top");
}

// ---- Fields, switches and tips ----

#[derive(Debug, Clone, PartialEq)]
enum Do { Typed(Id, String), Left(Id), Got(Id), Turned(Id, KeyTold), Pressed(Id, String), Row, Switch, Check }
fn form(name: &str, many: &str, count: &str) -> El<Do> {
    let told = Told::new(Do::Typed).left(Do::Left).got(Do::Got);
    menu(column(vec![
        line_box("name", "Name", name, 18, &T, told), text_box("many", "Prompt", many, 58.0, &T, told), number_chip("count", count, "Custom", 3, &T, told), key_box(("key", 2), "Ctrl+Alt+G", &T, Keyed { turned: Do::Turned, pressed: Do::Pressed }),
        clickable(ends(text("a row", T.text, 12.0), switch(true, &T, Do::Switch)), &T, "what the row does", Do::Row), check("check", true, "Remember", &T, Do::Check).gap(8.0),
    ]), 300.0, &T)
}
struct Hand { t: Text, v: View<Do>, host: Pasteboard, now: Ms }
impl Hand {
    fn new() -> Hand { let mut h = Hand { t: Text::new(), v: View::new(1.5), host: Pasteboard(String::new()), now: 0 }; h.v.open(&h.t, form("", "", ""), 0, false); h }
    fn put(&mut self, i: Input) -> Vec<Do> { self.now += 1; self.v.input(&self.t, &mut self.host, i, self.now).actions }
    fn click(&mut self, id: impl Into<Id>) -> Vec<Do> { let r = self.v.rect_of(id).unwrap(); self.at(r.l + r.w() / 2, r.t + r.h() / 2) }
    fn at(&mut self, x: i32, y: i32) -> Vec<Do> { let mut a = self.put(Input::Down { x, y, clicks: 1, shift: false }); a.extend(self.put(Input::Up { x, y })); a }
    fn key(&mut self, k: Key) -> Vec<Do> { self.put(Input::Key(k, Mods::default())) }
    fn ctrl(&mut self, c: char) -> Vec<Do> { self.put(Input::Key(Key::Char(c), Mods { ctrl: true, ..Default::default() })) }
    fn typed(&mut self, s: &str) -> Vec<Do> { self.put(Input::Text(s.into())) }
}

#[test]
fn fields() {
    let mut h = Hand::new();
    let name = Id("name", 0);
    assert_eq!(h.click("name"), [Do::Got(name)]);
    assert_eq!(h.typed("å"), [Do::Typed(name, "å".into())]);
    h.v.set(&h.t, form("å", "", ""), 5);
    assert_eq!(h.typed("b"), [Do::Typed(name, "åb".into())], "a new tree takes neither the caret nor the keyboard");
    h.v.set(&h.t, form("åb", "", ""), 5);
    h.v.set(&h.t, form("else", "", ""), 6);
    assert_eq!(h.typed("!"), [Do::Typed(name, "el!se".into())], "another text of the app's own takes its place");
    h.v.set(&h.t, form("el!se", "", ""), 6);
    h.ctrl('A'); h.ctrl('C');
    assert_eq!(h.host.0, "el!se");
    assert_eq!(h.ctrl('X'), [Do::Typed(name, "".into())]);
    h.host.0 = "one\ntwo three four five six".into();
    assert_eq!(h.ctrl('V'), [Do::Typed(name, "onetwo three four ".into())], "on one line, and no longer than it may be");
    assert_eq!(h.ctrl('Z'), [Do::Typed(name, "".into())]);
    // The Tab key goes on, and what is typed goes there.
    assert_eq!(h.key(Key::Tab), [Do::Left(name), Do::Got("many".into())]);
    h.typed("a"); h.key(Key::Enter);
    assert_eq!(h.typed("b"), [Do::Typed("many".into(), "a\nb".into())]);
    h.key(Key::Up); h.key(Key::Home);
    assert_eq!(h.typed("x"), [Do::Typed("many".into(), "xa\nb".into())]);
    // Clicked elsewhere: first what was typed is kept, then the click does its work.
    let r = h.v.rect_of("check").unwrap();
    assert_eq!(h.at(r.l + 5, r.t + 5), [Do::Left("many".into()), Do::Check]);
    h.click("name");
    assert_eq!(h.put(Input::Unfocus), [Do::Left(name)]);
    h.click("name");
    assert_eq!(h.v.close(), [Do::Left(name)], "closing keeps it too");
}

impl Hand {
    fn right(&mut self, id: impl Into<Id>) -> Vec<Do> { let r = self.v.rect_of(id).unwrap(); self.put(Input::Menu { x: r.l + r.w() / 2, y: r.t + r.h() / 2 }) }
    fn word(&mut self, words: &str) -> Vec<Do> { let r = self.v.popup_word(words).unwrap_or_else(|| panic!("no {words}")); self.at(r.l + 2, r.t + 2) }
    fn paint(&mut self, px: &mut Vec<u8>) { let (w, h) = self.v.size(); let is_new = px.len() != (w * h * 4) as usize; if is_new { *px = vec![0; (w * h * 4) as usize]; } self.v.draw(&self.t, px, is_new, self.now); }
}

#[test]
fn right_button_in_a_field() {
    let mut h = Hand::new();
    let name = Id("name", 0);
    h.v.set(&h.t, form("some words", "", ""), 1);
    assert_eq!(h.right("name"), [Do::Got(name)], "the field takes the keyboard");
    assert!(h.v.has_popup());
    // Nothing is marked or copied yet: the words are there, but do nothing.
    for w in ["Cut", "Copy", "Paste"] { assert!(h.word(w).is_empty() && h.v.has_popup() && h.v.cursor() == Cursor::Arrow, "{w}"); }
    let r = h.v.input(&h.t, &mut h.host, Input::Key(Key::Esc, Mods::default()), 9);
    assert!(!r.close && !h.v.has_popup(), "Esc closes the small menu, not the large one");

    h.ctrl('A');
    let r = h.v.rect_of("name").unwrap();
    let on_words = Input::Menu { x: r.l + 20, y: (r.t + r.b) / 2 };
    h.put(on_words.clone());
    assert!(h.word("Copy").is_empty() && h.host.0 == "some words" && !h.v.has_popup());
    h.put(on_words);
    assert_eq!(h.word("Cut"), [Do::Typed(name, "".into())], "what was marked stayed so");
    h.host.0 = "one\ntwo".into();
    h.right("name");
    assert_eq!(h.word("Paste"), [Do::Typed(name, "onetwo".into())]);
    assert_eq!(h.ctrl('Z'), [Do::Typed(name, "".into())], "and can be undone");

    h.host.0 = "12a".into();
    h.right("count");
    assert!(h.word("Paste").is_empty(), "a number field lets in no letters");
    h.right(("key", 2));
    assert!(!h.v.has_popup(), "not where keys are picked");
    // Something else is done: it closes, and that still counts.
    h.right("name");
    let r = h.v.rect_of("check").unwrap();
    assert_eq!((h.at(r.l + 5, r.t + 5), h.v.has_popup()), (vec![Do::Left(name), Do::Check], false));
    h.right("name");
    assert!(!h.typed("x").is_empty() && !h.v.has_popup());
    h.right("name");
    h.v.set(&h.t, menu(room(20.0), 100.0, &T), 10);
    assert!(!h.v.has_popup(), "it goes with its field");
}

#[test]
fn the_small_menu_fits_and_leaves_nothing_behind() {
    let (mut h, mut px) = (Hand::new(), vec![]);
    h.v.motion = false;
    h.v.open(&h.t, form("", "", ""), 0, false);
    h.click("name");
    h.v.set(&h.t, form("", "", ""), h.now);
    h.paint(&mut px);
    let (w, high) = h.v.size();
    for id in ["name", "many", "count"] {
        let r = h.v.rect_of(id).unwrap();
        for x in [r.l + 1, r.r - 2] {
            h.click(id);
            h.put(Input::Leave);
            px.clear();
            h.paint(&mut px);
            let before = px.clone();
            h.put(Input::Menu { x, y: r.b - 2 });
            for words in ["Cut", "Copy", "Paste"] { let p = h.v.popup_word(words).unwrap(); assert!(p.l > 0 && p.t > 0 && p.r < w && p.b < high, "{id} {words} {p:?}"); }
            h.paint(&mut px);
            assert!(px != before, "it can be seen");
            let mut whole = vec![0; px.len()];
            let now = h.now;
            h.v.draw(&h.t, &mut whole, true, now);
            assert!(whole == px, "drawn in part as in whole");
            h.key(Key::Esc);
            h.put(Input::Leave);
            h.paint(&mut px);
            assert!(px == before, "{id}: nothing stays behind");
        }
    }
}

#[test]
fn numbers_keys_and_switches() {
    let mut h = Hand::new();
    let count = Id("count", 0);
    h.click("count");
    assert!(h.typed("a").is_empty() && h.typed("-").is_empty());
    assert_eq!(h.typed("0"), [Do::Typed(count, "0".into())]);
    h.v.set(&h.t, form("", "", ""), 5);
    assert_eq!(h.typed("7"), [Do::Typed(count, "7".into())], "a refused 0 is gone");
    let key = Id("key", 2);
    assert_eq!(h.click(key), [Do::Left(count), Do::Turned(key, KeyTold::Start)]);
    assert!(h.put(Input::Key(Key::Held, Mods { ctrl: true, ..Default::default() })).is_empty() && h.ctrl('C').is_empty(), "no good keys");
    assert_eq!(h.put(Input::Key(Key::Char('K'), Mods { ctrl: true, alt: true, shift: false })), [Do::Pressed(key, "Ctrl+Alt+K".into()), Do::Turned(key, KeyTold::Stop)]);
    h.click(key);
    assert_eq!(h.key(Key::Back), [Do::Pressed(key, "".into()), Do::Turned(key, KeyTold::Stop)]);
    h.click(key);
    let r = h.v.input(&h.t, &mut h.host, Input::Key(Key::Esc, Mods::default()), 9);
    assert_eq!((r.actions, r.close), (vec![Do::Turned(key, KeyTold::Stop)], false));
    assert!(h.v.input(&h.t, &mut h.host, Input::Key(Key::Esc, Mods::default()), 9).close);
    // The field goes away while its keys are awaited: they are told to go on.
    h.click(key);
    h.v.set(&h.t, menu(room(20.0), 100.0, &T), 10);
    assert_eq!(h.put(Input::Leave), [Do::Turned(key, KeyTold::Stop)]);

    let mut h = Hand::new();
    let row = h.v.tree().unwrap().all().iter().find(|e| e.on == Some(Do::Row)).unwrap().laid.at;
    let y = ((row.y + row.h / 2.0) * 1.5) as i32;
    assert_eq!(h.at((row.x * 1.5) as i32 + 9, y), [Do::Row]);
    assert_eq!(h.at(((row.x + row.w - 15.0) * 1.5) as i32, y), [Do::Switch], "the switch gets the click, not the row too");
    assert_eq!(h.v.cursor(), Cursor::Hand);
    h.key(Key::Tab); h.put(Input::Key(Key::Tab, Mods { shift: true, ..Default::default() }));
    assert_eq!(h.key(Key::Space), [Do::Check], "the space bar turns a check box");
}

#[test]
fn key_names() {
    let k = |c: bool, a: bool, s: bool, k: Key| combo(Mods { ctrl: c, alt: a, shift: s }, k);
    assert_eq!(k(true, true, false, Key::Char('K')).as_deref(), Some("Ctrl+Alt+K"));
    assert_eq!(k(true, false, true, Key::Char('1')).as_deref(), Some("Ctrl+Shift+D1"));
    assert_eq!(k(true, true, true, Key::Char('2')).as_deref(), Some("Ctrl+Alt+Shift+D2"));
    assert_eq!(k(false, true, true, Key::F(12)).as_deref(), Some("Alt+Shift+F12"));
    for bad in [k(true, false, false, Key::Char('C')), k(false, false, false, Key::Char('G')), k(false, false, true, Key::Char('G')), k(false, true, false, Key::F(4)), k(true, true, false, Key::Char('2')), k(true, true, false, Key::Char('E')), k(true, true, false, Key::Esc), k(true, true, false, Key::F(13))] { assert_eq!(bad, None); }
}

#[test]
fn tips_come_and_go() {
    let mut h = Hand::new();
    let row = h.v.tree().unwrap().all().iter().find(|e| e.on == Some(Do::Row)).unwrap().laid.at;
    let (x, y) = ((row.x * 1.5) as i32 + 9, (row.y * 1.5) as i32 + 9);
    h.v.motion = false;
    h.v.open(&h.t, form("", "", ""), 0, false);
    let mut px = vec![0; (h.v.size().0 * h.v.size().1 * 4) as usize];
    h.now = 1000;
    h.put(Input::Move { x, y });
    let t0 = h.now;
    h.v.draw(&h.t, &mut px, true, t0);
    assert_eq!((h.v.tip(t0 + 100), h.v.next(t0 + 100)), (None, Some(300)));
    h.put(Input::Move { x: x + 3, y });
    assert_eq!(h.v.tip(t0 + 400).unwrap().text, "what the row does");
    assert_eq!((h.v.tip(t0 + 5400), h.v.next(t0 + 5400)), (None, None), "it goes by itself");
    h.put(Input::Down { x, y, clicks: 1, shift: false });
    h.put(Input::Up { x, y });
    assert_eq!(h.v.tip(h.now + 500), None, "not after a click");
    let (w, high, _) = picture(&h.t, &tip_box::<()>(&"many words ".repeat(20), 200.0, &T), 1.0);
    assert!(w <= 200 && w > 150 && high > 80, "{w} x {high}");
    assert!(picture(&h.t, &tip_box::<()>("short", 200.0, &T), 1.0).0 < 60);
}

/// Any input in any order: nothing panics, and every action is a known one.
#[test]
fn a_cat_on_the_keyboard() {
    let mut seed = 7u32;
    let mut n = |most: i32| { seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345); ((seed >> 16) as i32) % most };
    let mut h = Hand::new();
    let (mut a, mut b, mut c) = (String::new(), String::new(), String::new());
    let mut px = vec![];
    for i in 0..2500 {
        let (w, high) = h.v.size();
        let (x, y) = (n(w + 40) - 20, n(high + 40) - 20);
        let input = match n(13) {
            12 => Input::Menu { x, y },
            0 | 1 => Input::Move { x, y }, 2 | 3 => Input::Down { x, y, clicks: 1 + n(3) as u8, shift: n(2) == 0 }, 4 => Input::Up { x, y }, 5 => Input::Wheel { x, y, by: n(5) as f32 - 2.0 }, 6 => Input::Leave,
            7 | 8 => Input::Text(["a", " ", "é", "👩‍👩‍👧", "שלום", "日本", "7", "0", "long words and more"][n(9) as usize].into()), 9 if n(20) == 0 => Input::Unfocus,
            _ => Input::Key([Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Back, Key::Delete, Key::Enter, Key::Tab, Key::Space, Key::Char('A'), Key::Char('C'), Key::Char('X'), Key::Char('V'), Key::Char('Z'), Key::Char('Y')][n(19) as usize], Mods { ctrl: n(3) == 0, alt: false, shift: n(3) == 0 }),
        };
        for d in h.put(input) { if let Do::Typed(id, t) = d { match id.0 { "name" => a = t, "many" => b = t, _ => c = if t == "0" { String::new() } else { t } } } }
        h.v.set(&h.t, form(&a, &b, &c), h.now);
        if i % 200 == 0 { h.v.max_height(&h.t, 100 + n(500)); h.v.set_scale(&h.t, 1.0 + n(9) as f32 / 4.0); }
        let (w, high) = h.v.size();
        let is_new = px.len() != (w * high * 4) as usize;
        if is_new { px = vec![0; (w * high * 4) as usize]; }
        h.v.draw(&h.t, &mut px, is_new, h.now);
        assert!(a.encode_utf16().count() <= 18 && c.len() <= 3);
    }
}
