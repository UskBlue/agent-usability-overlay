//! What each menu says and does.
use crate::{Effect as E, MenuAction as A, *};
use overlay_model::{time, App};
use overlay_ui::{El, Theme};

fn theme() -> Theme { Theme::DARK }
fn here() -> Here { Here { title: "Holiday plan".into(), folder: "C:\\Projects\\Shop\\".into(), can_take_prompts: true, ..Default::default() } }
fn facts() -> Facts { Facts { here: Some(here()), ..Default::default() } }
fn tree(m: Menu, s: &MenuState, f: &Facts) -> El<A> { draw(m, s, f, &theme()) }
fn words(m: Menu, s: &MenuState, f: &Facts) -> Vec<String> { tree(m, s, f).all().iter().filter_map(|e| e.words()).collect() }
fn has(m: Menu, s: &MenuState, f: &Facts, w: &str) -> bool { words(m, s, f).iter().any(|x| x == w) }
/// As a person: a click on these words in the menu as it is now.
fn press(m: Menu, s: &mut MenuState, f: &Facts, w: &str) -> Vec<E> {
    let a = tree(m, s, f).click(w).unwrap_or_else(|| panic!("nothing to click says {w:?}: {:?}", words(m, s, f)));
    s.act(a, f)
}
fn kinds(f: impl Fn(&El<A>) -> bool, t: &El<A>) -> usize { t.all().into_iter().filter(|e| f(e)).count() }

#[test]
fn my_pcs_makes_a_code_and_asks_before_replacing_it() {
    let (mut s, mut f) = (MenuState { is_on_pcs: true, ..Default::default() }, facts());
    assert_eq!(press(Menu::Sync, &mut s, &f, "Make a code"), [E::NewCode, E::Redraw]);
    assert!(has(Menu::Sync, &s, &f, "Windows may ask about your network. Press Allow for private networks."));
    f.pcs.code = "ABCDE-FGHJK-MNPQR-STUVW".into();
    assert!(has(Menu::Sync, &s, &f, &f.pcs.code), "the new code shows");
    assert_eq!(press(Menu::Sync, &mut s, &f, "New code"), [E::Redraw], "asks first");
    assert_eq!(press(Menu::Sync, &mut s, &f, "Sure? The old one stops working"), [E::NewCode, E::Redraw]);
    assert!(has(Menu::Sync, &s, &f, "New code"));
    assert_eq!(press(Menu::Sync, &mut s, &f, "Connect"), [E::AddPc("".into()), E::Redraw], "Connect passes on what was typed");
    assert_eq!(press(Menu::Sync, &mut s, &f, "Connect"), [], "not twice at the same time");
    s.pc_words = "Couldn't reach it".into();
    s.act(A::Typed(Slot::Address, "MY-PC".into()), &f);
    let turn = s.turn;
    assert_eq!(press(Menu::Sync, &mut s, &f, "Connect"), [E::AddPc("MY-PC".into()), E::Redraw]);
    assert!(s.turn != turn && s.address_box.is_empty(), "the box is empty again");
    s.act(A::Typed(Slot::Code, "ABC".into()), &f);
    assert_eq!(press(Menu::Sync, &mut s, &f, "Connect"), [E::Redraw]);
    assert_eq!(s.pc_words, "That code isn't complete. Copy it from your other PC.");
    assert_eq!(press(Menu::Sync, &mut s, &f, "Copy"), [E::CopyCode, E::Redraw]);
    s.copied(true);
    assert!(has(Menu::Sync, &s, &f, "Copied. Paste it here on the other PC, under Sync, My PCs."));
}

#[test]
fn sending_quietly() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(!has(Menu::Mine, &s, &f, "Projects"), "out of sight until it is asked for");
    press(Menu::Mine, &mut s, &f, "Send without typing (advanced)");
    assert!(has(Menu::Mine, &s, &f, "Projects"));
    assert_eq!(press(Menu::Mine, &mut s, &f, "Set up the project on screen"), [E::LinkProject]);
    f.linking = Some(Linking { name: "Shop".into(), ..Default::default() });
    assert_eq!(press(Menu::Mine, &mut s, &f, "Ask Claude to make it"), [E::AskTask]);
    assert_eq!(press(Menu::Mine, &mut s, &f, "Open the page"), [E::OpenTasks]);
    let turn = s.fire_turn;
    assert_eq!(s.act(A::Typed(Slot::Fire, "both".into()), &f), [E::Pasted("both".into())]);
    assert!(!format!("{s:?}").contains("both"), "it is not kept here");
    s.act(A::Left(Slot::Fire), &f);
    assert!(s.fire_turn != turn && !has(Menu::Mine, &s, &f, "both"), "the box is empty again");
    s.closed(Menu::Mine, &f);
    assert!(has(Menu::Mine, &s, &f, "Setting up: Shop"), "still there after a look at Claude's page");
    f.linking.as_mut().unwrap().has_url = true;
    assert!(has(Menu::Mine, &s, &f, "Fire URL, got it") && has(Menu::Mine, &s, &f, "Token, waiting for you to copy it"));
    assert_eq!(press(Menu::Mine, &mut s, &f, "Cancel"), [E::StopLinking, E::Redraw]);
    f.linking = None;
    f.linked = vec![Linked { project: "p1".into(), name: "Shop".into() }];
    assert_eq!(press(Menu::Mine, &mut s, &f, "Send a test"), [E::TryLink("p1".into())]);
    assert_eq!(press(Menu::Mine, &mut s, &f, "Remove"), [E::Redraw], "asks first");
    assert_eq!(press(Menu::Mine, &mut s, &f, "Sure? Click again"), [E::Unlink("p1".into()), E::Redraw]);
    s.closed(Menu::Mine, &f);
    assert!(!has(Menu::Mine, &s, &f, "Projects") && has(Menu::Mine, &s, &f, "Send without typing (advanced)"));
    f.caps.project = false;
    assert!(!has(Menu::Mine, &s, &f, "Send without typing (advanced)"), "only where there are projects");
}

#[test]
fn my_pcs_lists_the_others() {
    let (mut s, mut f) = (MenuState { is_on_pcs: true, ..Default::default() }, facts());
    f.pcs = Pcs { name: "MY-LAPTOP".into(), here: "192.168.1.20".into(), all: vec![Pc { id: 7, address: "10.0.0.2".into(), name: "HOME".into(), is_near: true }, Pc { id: 8, address: "10.0.0.3".into(), ..Default::default() }], is_tailscale_on: true, found: vec!["A".into(), "B".into()], ..Default::default() };
    for w in ["HOME, connected", "10.0.0.3, not reached now", "Found: A, B", "This PC is MY-LAPTOP, 192.168.1.20"] { assert!(has(Menu::Sync, &s, &f, w), "{w}"); }
    assert_eq!(press(Menu::Sync, &mut s, &f, "remove"), [E::RemovePc(7), E::Redraw]);
    assert_eq!(s.act(A::Tailscale, &f), [E::SetTailscale(false), E::Redraw]);
    f.pcs.found.clear();
    assert!(has(Menu::Sync, &s, &f, "On, for PCs signed in to the same Tailscale account. None found yet."));
}

#[test]
fn links_are_understood() {
    for (link, is) in [("https://github.com/me/shop", "me/shop/HEAD"), ("github.com/me/shop.git", "me/shop/HEAD"), ("https://www.github.com/me/my.shop/", "me/my.shop/HEAD"), (" https://github.com/me/shop/tree/dev/new ", "me/shop/dev/new"), ("https://github.com/me/shop?tab=readme#x", "me/shop/HEAD")] {
        assert_eq!(parse_link(link).map(|l| l.join("/")).as_deref(), Some(is), "{link}");
    }
    for link in ["", "hello", "https://evil.com/github.com/me/shop", "https://github.com.evil.com/me/shop", "https://github.com/me", "https://github.com/me/..", "https://github.com/me/shop/tree/../../x", "https://github.com/me/shop/issues/4", "é", "github.com/me/é"] { assert_eq!(parse_link(link), None, "{link}"); }
    assert!(is_home(HOME) && is_home("github.com/uskblue/Claude-Usability-Overlay/") && !is_home("https://github.com/UskBlue/claude-usability-overlay/tree/dev"));
    let code = "ABCDE-FGHJK-MNPQR-STUVW";
    assert!(is_code(code) && is_code(&code.to_lowercase()) && ["", "1234", "password", &code[1..], &code.replace('A', "0")].iter().all(|c| !is_code(c)));
}

#[test]
fn keys() {
    let mut k = Keys::default();
    k.set(5, "Ctrl+Alt+G");
    assert_eq!((k.chosen[5].as_str(), k.chosen[0].as_str()), ("Ctrl+Alt+G", ""), "one key, one job");
    assert_eq!([Keys::show("Ctrl+Shift+D1"), Keys::show("Ctrl+Alt+D"), Keys::show("")], ["Ctrl+Shift+1", "Ctrl+Alt+D", "off"]);

    let (mut s, f) = (MenuState::default(), facts());
    s.choices.own.push(OwnButton { name: "Explain".into(), icon: GLYPHS[1].into(), text: "x".into() });
    press(Menu::Mine, &mut s, &f, "Keys");
    s.choices.keys.taken[0] = true;
    s.choices.keys.typing[1] = true;
    let all = words(Menu::Mine, &s, &f);
    for w in ["GalleryWalk\nused by another app", "Continue with New\ntypes a sign on your keyboard", "Explain", "My overlay button 2", "Ctrl+Shift+F1"] { assert!(all.iter().any(|x| x == w), "{w}"); }
    assert_eq!(s.act(A::KeyTurned(2, true), &f), [E::KeysChanged]);
    assert_eq!(s.picking, Some(2));
    assert_eq!(s.act(A::KeyPressed(2, "Ctrl+Alt+U".into()), &f), [E::Save, E::KeysChanged, E::Redraw]);
    assert_eq!(s.act(A::KeyTurned(2, false), &f), []);
    assert_eq!((s.picking, s.choices.keys.chosen[2].as_str(), s.choices.keys.chosen[5].as_str()), (None, "Ctrl+Alt+U", ""));
    s.act(A::KeyTurned(3, true), &f);
    assert_eq!(s.closed(Menu::Mine, &f), [E::KeysChanged], "closed while waiting: the keys work again");
}

#[test]
fn how_many_ideas() {
    let (mut s, f) = (MenuState::default(), facts());
    for (typed, count, shown) in [("7", "7", "7"), ("250", "200", "250"), ("0", "50", ""), ("33", "33", "33"), ("abc", "50", "")] {
        s.act(A::Typed(Slot::Count, typed.into()), &f);
        assert_eq!((s.choices.count.as_str(), s.count_box.as_deref()), (count, Some(shown)), "{typed}");
    }
    s.act(A::Typed(Slot::Count, "250".into()), &f);
    assert!(s.act(A::Left(Slot::Count), &f).contains(&E::Save));
    assert!(has(Menu::Walk, &s, &f, "200"), "shows what it became");
    assert_eq!(press(Menu::Walk, &mut s, &f, "25"), [E::Save, E::Redraw]);
    assert!(!has(Menu::Walk, &s, &f, "200"));
    s.act(A::Typed(Slot::Count, "9".into()), &f);
    assert_eq!(s.closed(Menu::Walk, &f), [E::Save], "kept when the menu closes");
    assert_eq!(s.closed(Menu::Walk, &f), []);
}

#[test]
fn gallery_walk() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(has(Menu::Walk, &s, &f, "Looks at your project first.") && has(Menu::Walk, &s, &f, "Sends to: Holiday plan"));
    press(Menu::Walk, &mut s, &f, "Deep");
    assert!(has(Menu::Walk, &s, &f, "4 helpers brainstorm. Uses the most of your limit."));
    assert!(!has(Menu::Walk, &s, &f, "Helpers on Deep"));
    assert_eq!(press(Menu::Walk, &mut s, &f, "Advanced settings"), [E::Redraw]);
    press(Menu::Walk, &mut s, &f, "Haiku");
    assert!(has(Menu::Walk, &s, &f, "4 Haiku helpers brainstorm. Uses more of your limit.") && s.choices.help[1].model == "Same");
    press(Menu::Walk, &mut s, &f, "None");
    assert!(!has(Menu::Walk, &s, &f, "Haiku") && has(Menu::Walk, &s, &f, "Helpers on Deep"));
    assert_eq!(press(Menu::Walk, &mut s, &f, "Slide show"), [E::Save, E::Redraw]);
    for extra in ["Short first", "No big words", "Project colors", "Short first"] { press(Menu::Walk, &mut s, &f, extra); }
    assert_eq!((s.choices.look.as_str(), s.choices.is_short, s.choices.is_plain, s.choices.has_colors), ("Slide show", false, true, true));
    press(Menu::Walk, &mut s, &f, "Visual");
    press(Menu::Walk, &mut s, &f, "Motion");
    assert_eq!(s.choices.picked, ["Function", "Motion"]);
    press(Menu::Walk, &mut s, &f, "Function");
    press(Menu::Walk, &mut s, &f, "Motion");
    assert!(has(Menu::Walk, &s, &f, "Nothing picked, so Claude surprises you"));
    let t = tree(Menu::Walk, &s, &f);
    assert!(t.all().iter().any(|e| e.tip.as_ref().is_some_and(|t| t.text == "How it looks: colors, shapes, icons, type" && t.after_ms == 200)));
    press(Menu::Walk, &mut s, &f, "Remember ideas, so they don't come back");
    assert!(!s.choices.is_remembering);
    s.act(A::Typed(Slot::WalkExtra, "only small ones".into()), &f);
    assert_eq!(press(Menu::Walk, &mut s, &f, "Start GalleryWalk"), [E::Save, E::Walk]);
    f.guess = "About 2.0M tokens".into();
    assert!(has(Menu::Walk, &s, &f, "About 2.0M tokens"));
    f.here.as_mut().unwrap().can_take_prompts = false;
    assert!(has(Menu::Walk, &s, &f, "Opens a new chat, then press Enter there") && has(Menu::Walk, &s, &f, "only small ones"));
    let here = f.here.take();
    assert!(has(Menu::Walk, &s, &f, "Sends to the project on screen"));
    f.here = here;
}

#[test]
fn picks_that_wait() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(!has(Menu::Walk, &s, &f, "Send my picks"));
    f.has_picks = true;
    assert_eq!(press(Menu::Walk, &mut s, &f, "Send my picks"), [E::SendPicks]);
}

#[test]
fn earlier_walks() {
    let idea = |walk: &str, n, name: &str, page: &str| Idea { walk: walk.into(), name: name.into(), what: "What it does".into(), page: page.into(), number: n, ..Default::default() };
    let (mut s, mut f) = (MenuState::default(), facts());
    press(Menu::Walk, &mut s, &f, "Past ideas");
    assert!(has(Menu::Walk, &s, &f, "Ideas show here after a walk with \"Remember\" ticked"));
    f.past = vec![idea("Monday", 1, "Dark mode", "https://claude.ai/x/1"), idea("Monday", 2, "Big text", "https://claude.ai/x/1"), idea("Tuesday", 0, "Sounds", "gallery-walk/t.html"), idea("Friday", 4, "Plain", "")];
    assert_eq!(words(Menu::Walk, &s, &f), ["New walk", "Past ideas (4)", "Search", "", "All", "Picked", "Built", "Not for me", "Friday (1)", "4  Plain", "show file", "Tuesday (1)", "Sounds", "open gallery", "Monday (2)", "1  Dark mode", "2  Big text"]);
    assert_eq!(press(Menu::Walk, &mut s, &f, "show file"), [E::OpenPage { page: "gallery-walk/t.html".into(), folder: here().folder }]);
    assert!(tree(Menu::Walk, &s, &f).click("Friday (1)").is_none());

    // What the person thinks of one.
    assert_eq!(press(Menu::Walk, &mut s, &f, "2  Big text"), [E::Redraw]);
    assert!(has(Menu::Walk, &s, &f, "What it does"));
    f.past[1].mark = "no".into();
    assert!(has(Menu::Walk, &s, &f, "not for me"));
    let t = tree(Menu::Walk, &s, &f);
    // "Picked" and the like are also above the list: those that mark come last.
    let marks: Vec<A> = ["Picked", "Built", "Not for me"].iter().map(|m| t.all().iter().rev().find_map(|e| e.click(m)).unwrap()).collect();
    let mark = |m: &'static str| A::MarkIdea { number: 2, name: "Big text".into(), mark: m };
    assert_eq!(marks, [mark("picked"), mark("built"), mark("")], "a second click takes it away");
    assert_eq!(s.act(mark("built"), &f), [E::MarkIdea { number: 2, name: "Big text".into(), mark: "built", folder: here().folder }, E::Redraw]);
    assert_eq!(press(Menu::Walk, &mut s, &f, "2  Big text"), [E::Redraw]);
    assert!(!has(Menu::Walk, &s, &f, "What it does"));

    // Looking for one.
    let found = |s: &MenuState| words(Menu::Walk, s, &f).into_iter().skip(8).collect::<Vec<_>>();
    for (find, want) in [("DARK", "1  Dark mode"), ("4", "4  Plain"), (" tuesday ", "Sounds"), ("nothing like it", "Nothing found")] {
        assert_eq!(s.act(A::Typed(Slot::PastFind, find.into()), &f), [E::Redraw]);
        assert!(found(&s).contains(&want.to_string()) && found(&s).len() <= 3, "{find}: {:?}", found(&s));
    }
    s.act(A::Typed(Slot::PastFind, String::new()), &f);
    s.act(A::Pick(Pick::Past, "Not for me".into()), &f);
    assert_eq!(found(&s), ["open gallery", "Monday (1)", "not for me", "2  Big text"].map(String::from));
    s.act(A::Pick(Pick::Past, "All".into()), &f);
    s.act(A::Typed(Slot::PastFind, "dark".into()), &f);
    press(Menu::Walk, &mut s, &f, "1  Dark mode");
    assert_eq!((s.past_find.as_str(), s.open_idea.as_ref().map(|i| i.0)), ("dark", Some(1)), "the search stays while one is opened");
    s.opened(Menu::Sync);
    assert!(s.past_find == "dark" && s.open_idea.is_some(), "another menu leaves it alone");
    s.opened(Menu::Walk);
    assert!(s.past_find.is_empty() && s.past_show.is_empty() && s.open_idea.is_none());
}

#[test]
fn continue_with_new() {
    let (mut s, mut f) = (MenuState::default(), facts());
    for (chip, note) in [("Short", "Your last 3 requests and the files"), ("Long", "Your last 60 requests, and where to find the rest"), ("Just catch up", "Tells you where things are, then waits"), ("Keep going", "Works through everything that is left")] {
        press(Menu::New, &mut s, &f, chip);
        assert!(has(Menu::New, &s, &f, note), "{note}");
    }
    assert!(has(Menu::New, &s, &f, "Continue: Holiday plan") && has(Menu::New, &s, &f, "OK the folder in Claude, then press Enter"));
    f.here.as_mut().unwrap().has_agents = true;
    assert!(has(Menu::New, &s, &f, "AGENTS.md is already there, and stays as it is. Adds CLAUDE.md") && !has(Menu::New, &s, &f, "AGENTS.md, what the project is"));
    f.here.as_mut().unwrap().has_claude = true;
    assert!(has(Menu::New, &s, &f, "AGENTS.md is already there, and stays as it is"));
    assert_eq!(press(Menu::New, &mut s, &f, "Continue with New"), [E::Save, E::New]);
    f.here = None;
    assert!(has(Menu::New, &s, &f, "Open a Code chat first"));
}

#[test]
fn new_project() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(has(Menu::Project, &s, &f, "Claude asks you before it makes anything there.") && has(Menu::Project, &s, &f, "Makes a new project in Claude and starts its first chat with the prompt."));
    for (chip, note) in [("Yes", "Private at first. Each feature gets its own branch and goes into main when its tests pass."), ("No", "Stays on your PC."), ("No", "Nothing picked, so the prompt says nothing about it."), ("Copy", "Copies the prompt, to paste it yourself."), ("Open chat", "Sends to: Holiday plan")] {
        assert_eq!(press(Menu::Project, &mut s, &f, chip), [E::Save, E::Redraw]);
        assert!(has(Menu::Project, &s, &f, note), "{note}");
    }
    assert_eq!((s.choices.github.as_str(), s.choices.start.as_str()), ("", "Open chat"));
    // The default prompt can be read there, changed, and brought back. The choices are not in it.
    let usual = overlay_model::PROJECT_PROMPT;
    assert!(has(Menu::Project, &s, &f, usual) && has(Menu::Project, &s, &f, "Prompt, click in it to change it"));
    s.act(A::Typed(Slot::ProjectPrompt, "Mine".into()), &f);
    assert_eq!(s.act(A::Left(Slot::ProjectPrompt), &f), [E::Save]);
    assert!(has(Menu::Project, &s, &f, "Mine") && has(Menu::Project, &s, &f, "Prompt, your own version") && !has(Menu::Project, &s, &f, usual));
    s.act(A::Typed(Slot::ProjectName, "Shop".into()), &f);
    assert_eq!(press(Menu::Project, &mut s, &f, "Reset"), [E::Save, E::Redraw]);
    assert!(has(Menu::Project, &s, &f, usual) && s.choices.project_prompt.is_empty() && s.choices.project_name == "Shop", "only the prompt goes back");
    s.act(A::Typed(Slot::ProjectPrompt, format!("{usual} ")), &f);
    assert!(s.choices.project_prompt.is_empty(), "the default typed again is the default");
    assert_eq!((A::ResetPrompt.menu(), Slot::of(overlay_ui::Id("project-prompt", 0))), (Some(Menu::Project), Slot::ProjectPrompt));
    s.act(A::Typed(Slot::Idea, "a shop".into()), &f);
    assert_eq!(s.closed(Menu::Project, &f), [E::Save], "kept when the menu closes");
    assert!(has(Menu::Project, &s, &f, "a shop"));
    assert_eq!(press(Menu::Project, &mut s, &f, "Start new project"), [E::Save, E::Project]);
    f.here = None;
    assert!(has(Menu::Project, &s, &f, "Open a Code chat first"));
    assert!(tree(Menu::Settings, &s, &f).click("New project") == Some(A::TurnShown("New project".into())));
    let keys = words(Menu::Mine, &MenuState { is_on_keys: true, ..Default::default() }, &f);
    let at = |w: &str| keys.iter().position(|k| k == w).unwrap();
    assert!(at("Continue with New") < at("New project") && at("New project") < at("Progress report") && at("Progress report") < at("Save point") && keys[at("New project") - 1] == "Ctrl+Alt+P", "{keys:?}");
    f.caps.project = false;
    assert!(!has(Menu::Settings, &s, &f, "New project"));
}

#[test]
fn progress_report() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(has(Menu::Report, &s, &f, "Sends to: Holiday plan") && !has(Menu::Report, &s, &f, "On a schedule"));
    for (name, what) in TEMPLATES {
        assert_eq!(press(Menu::Report, &mut s, &f, name), [E::Save, E::Redraw]);
        assert!(s.choices.report == name && has(Menu::Report, &s, &f, what), "{name}");
    }
    // The last one is the person's own prompt, and then only what goes with it shows.
    let own = "Your prompt. While it is empty, Sorted is sent.";
    assert!(has(Menu::Report, &s, &f, own) && !has(Menu::Report, &s, &f, "Tell only what's new") && !has(Menu::Report, &s, &f, "Add to the prompt"));
    s.act(A::Typed(Slot::ReportOwn, "Mine".into()), &f);
    press(Menu::Report, &mut s, &f, "Table");
    assert!(s.choices.report_own == "Mine" && !has(Menu::Report, &s, &f, own) && has(Menu::Report, &s, &f, "Tell only what's new"));
    for w in WAITS { assert_eq!(press(Menu::Report, &mut s, &f, w), [E::Save, E::Redraw]); assert_eq!(s.choices.wait_at, w); }
    assert_eq!(press(Menu::Report, &mut s, &f, "Skip a turn when nothing happened"), [E::Save, E::Redraw]);
    assert!(!s.choices.is_skipping);
    assert_eq!(press(Menu::Report, &mut s, &f, "Ask once now"), [E::Save, E::Report]);
    assert_eq!(press(Menu::Report, &mut s, &f, "Ask every 30 minutes"), [E::Save, E::StartAsking(1_800_000), E::Redraw]);
    s.act(A::Typed(Slot::Often, "2".into()), &f);
    assert!(has(Menu::Report, &s, &f, "Ask every 2 minutes"));
    press(Menu::Report, &mut s, &f, "Hours");
    assert_eq!(press(Menu::Report, &mut s, &f, "Ask every 2 hours"), [E::Save, E::StartAsking(7_200_000), E::Redraw]);
    press(Menu::Report, &mut s, &f, "Days");
    s.act(A::Typed(Slot::Often, "90".into()), &f);
    assert!(has(Menu::Report, &s, &f, "The longest is 30 days") && has(Menu::Report, &s, &f, "Ask every 30 days"));
    s.act(A::Typed(Slot::Often, "1".into()), &f);
    assert!(has(Menu::Report, &s, &f, "Ask every day"));
    // Emptied, or nonsense: the last good number stands.
    for odd in ["", "0", "000", "x"] { s.act(A::Typed(Slot::Often, odd.into()), &f); assert_eq!(s.choices.often, "1", "{odd}"); }
    assert_eq!(s.act(A::Left(Slot::Often), &f), [E::Save, E::Redraw]);
    assert!(s.often_box.is_none());
    s.act(A::Typed(Slot::ReportExtra, "in Dutch".into()), &f);
    assert_eq!(s.closed(Menu::Report, &f), [E::Save], "kept when the menu closes");

    f.asks = vec![Asks { chat: "x".into(), title: "Holiday plan".into(), every: 3_600_000, next: 50_400_000, is_here: true, ..Default::default() }, Asks { chat: "y".into(), every: 1_800_000, waits: "waits for your answer".into(), ..Default::default() }];
    for w in ["On a schedule", "every hour, next at 14:00", "New chat", "every 30 minutes, waits for your answer", "Change it to every day"] { assert!(has(Menu::Report, &s, &f, w), "{w}: {:?}", words(Menu::Report, &s, &f)); }
    assert_eq!(press(Menu::Report, &mut s, &f, "Stop"), [E::StopAsking("x".into()), E::Redraw]);
    f.here = None;
    f.asks.clear();
    assert!(has(Menu::Report, &s, &f, "Open a Code chat or a project first") && has(Menu::Report, &s, &f, "Ask every day") && words(Menu::Report, &s, &f).iter().any(|w| w.contains("the overlay types one line each time")) && !has(Menu::Report, &s, &f, "Skip a turn when nothing happened"), "it may be a project");
    press(Menu::Report, &mut s, &f, "Minutes");
    assert_eq!(press(Menu::Report, &mut s, &f, "Ask every minute"), [E::Save, E::StartAsking(60_000), E::Redraw]);
    f.asks = vec![Asks { chat: "p".into(), title: "Shop".into(), every: 7_200_000, is_by_claude: true, ..Default::default() }];
    assert!(has(Menu::Report, &s, &f, "every 2 hours, kept by Claude"));
    assert_eq!(press(Menu::Report, &mut s, &f, "Stop"), [E::StopAsking("p".into()), E::Redraw]);
    assert_eq!(press(Menu::Report, &mut s, &f, "Hide"), [E::HideAsking("p".into()), E::Redraw]);
    f.caps.report = false;
    assert!(!has(Menu::Settings, &s, &f, "Progress report"));
}

#[test]
fn to_do_list() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert_eq!(press(Menu::Report, &mut s, &f, "Tell only what's new"), [E::Save, E::Redraw]);
    assert!(!s.choices.is_new_only);
    assert_eq!(press(Menu::Report, &mut s, &f, "To-do list"), [E::Redraw]);
    assert!(s.is_on_todo && !has(Menu::Report, &s, &f, "Ask once now"));
    assert_eq!(press(Menu::Report, &mut s, &f, "Make the list"), [E::AskTodo { is_whole: true }, E::Redraw]);
    f.todo = Some(Todo { chat: "x".into(), is_coming: true, tasks: vec![] });
    assert!(has(Menu::Report, &s, &f, "Ask again") && words(Menu::Report, &s, &f).iter().any(|w| w.contains("Claude was asked")));
    let task = |number, name: &str, is_done| Task { number, name: name.into(), is_done };
    f.todo = Some(Todo { chat: "x".into(), is_coming: false, tasks: vec![task(1, "Door", true), task(2, "Lock", false), task(3, "Bell", false)] });
    let all = words(Menu::Report, &s, &f);
    let at = |w: &str| all.iter().position(|a| a == w).unwrap_or_else(|| panic!("{w}: {all:?}"));
    assert!(at("Lock") < at("Bell") && at("Bell") < at("Door") && at("1 of 3 done") < at("Lock") && at("To-do list (2)") < at("Lock"), "what is left goes first");
    assert_eq!(press(Menu::Report, &mut s, &f, "Lock"), [E::TurnTask("x".into(), 2), E::Redraw]);
    assert_eq!(press(Menu::Report, &mut s, &f, "Ask what's done"), [E::AskTodo { is_whole: false }, E::Redraw]);
    assert_eq!(press(Menu::Report, &mut s, &f, "Write a new list"), [E::AskTodo { is_whole: true }, E::Redraw]);
    assert_eq!(press(Menu::Report, &mut s, &f, "Remove"), [E::Redraw]);
    s.opened(Menu::Report);
    assert!(has(Menu::Report, &s, &f, "Remove"), "asked anew after it was closed");
    press(Menu::Report, &mut s, &f, "Remove");
    assert_eq!(press(Menu::Report, &mut s, &f, "Sure? Click again"), [E::DropTodo("x".into()), E::Redraw]);
    f.here = None;
    assert!(has(Menu::Report, &s, &f, "Open a Code chat first") && !has(Menu::Report, &s, &f, "Ask what's done"));
    assert_eq!(press(Menu::Report, &mut s, &f, "Report"), [E::Redraw]);
    assert!(!s.is_on_todo);
}

#[test]
fn save_points() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(has(Menu::Saves, &s, &f, "Save points: Shop") && has(Menu::Saves, &s, &f, "None yet. This overlay button saves a copy of the whole project."));
    let at = |t| time::parse(t).unwrap();
    f.local_now = at("2026-12-24T15:00:00Z");
    f.saves = vec![SavePoint { file: "b.zip".into(), label: "before sync".into(), local: at("2026-12-24T09:05:00Z") }, SavePoint { file: "a.zip".into(), label: String::new(), local: at("2026-12-03T23:59:00Z") }];
    assert!(has(Menu::Saves, &s, &f, "Today 09:05  before sync") && has(Menu::Saves, &s, &f, "3 Dec 23:59"));
    assert_eq!(press(Menu::Saves, &mut s, &f, "Put back"), [E::Redraw]);
    assert_eq!(press(Menu::Saves, &mut s, &f, "Sure? Click again"), [E::PutBack("b.zip".into())]);
    press(Menu::Saves, &mut s, &f, "Put back");
    s.opened(Menu::Saves);
    assert!(!has(Menu::Saves, &s, &f, "Sure? Click again"), "asked anew once it opens again");
    assert_eq!(press(Menu::Saves, &mut s, &f, "Make a save point"), [E::MakeSave]);
    f.here = None;
    assert_eq!(words(Menu::Saves, &s, &f), ["Open a Code chat first"]);
}

#[test]
fn sync_the_overlay_or_a_project() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(has(Menu::Sync, &s, &f, "Sync the overlay") && has(Menu::Sync, &s, &f, HOME));
    let folder = here().folder;
    assert_eq!(press(Menu::Sync, &mut s, &f, "Sync now"), [E::RunSync { folder: Some(folder.clone()), takes_all: false }]);
    s.act(A::Typed(Slot::Link, "hello".into()), &f);
    assert_eq!(press(Menu::Sync, &mut s, &f, "Sync now"), [E::Redraw]);
    assert!(has(Menu::Sync, &s, &f, "That isn't a GitHub project link. It looks like github.com/name/project"));
    let link = "https://github.com/me/shop";
    s.act(A::Typed(Slot::Link, link.into()), &f);
    assert_eq!(press(Menu::Sync, &mut s, &f, "Sync now"), [E::SetLink { folder: folder.clone(), url: link.into() }, E::RunSync { folder: Some(folder.clone()), takes_all: false }]);
    f.link = link.into();
    f.left_out = Some(vec!["Claude skills".into(), "images".into()]);
    s.synced = Synced { folder: Some(folder.clone()), words: "2 new, 0 changed, 0 removed.".into(), kept: vec!["a.txt".into()], unsafes: vec![".mcp.json".into()] };
    for w in ["Sync from GitHub: Shop", "Leaves out: Claude skills, images", "2 new, 0 changed, 0 removed.", "Not updated, yours is different (1)", "a.txt", "Left out for safety: .mcp.json"] { assert!(has(Menu::Sync, &s, &f, w), "{w}"); }
    assert_eq!(press(Menu::Sync, &mut s, &f, "Use GitHub's"), [E::Redraw]);
    assert_eq!(press(Menu::Sync, &mut s, &f, "Sure? Click again"), [E::RunSync { folder: Some(folder.clone()), takes_all: true }]);
    assert_eq!(press(Menu::Sync, &mut s, &f, "Choose parts"), [E::PickParts(folder.clone())]);
    // Back to the overlay: its own link is never kept for a folder.
    s.act(A::Typed(Slot::Link, HOME.into()), &f);
    assert_eq!(s.closed(Menu::Sync, &f), [E::SetLink { folder: folder.clone(), url: "".into() }]);
    s.act(A::Typed(Slot::Link, "https://github.com/me/two".into()), &f);
    assert_eq!(s.act(A::SyncTab { is_pcs: true }, &f), [E::SetLink { folder: folder.clone(), url: "https://github.com/me/two".into() }, E::Redraw], "a good link is kept when the menu is drawn anew");
    s.act(A::SyncTab { is_pcs: false }, &f);
    // Typed for one chat, and another one is open now.
    s.act(A::Typed(Slot::Link, "https://github.com/me/other".into()), &f);
    f.here.as_mut().unwrap().folder = "C:\\Else".into();
    assert_eq!(s.closed(Menu::Sync, &f), []);
    f.here = None;
    f.link.clear();
    s.act(A::Typed(Slot::Link, link.into()), &f);
    assert_eq!(press(Menu::Sync, &mut s, &f, "Sync now"), [E::Redraw]);
    assert!(has(Menu::Sync, &s, &f, "Open a Code chat first, so I know which folder it goes in."));
}

#[test]
fn auto_sync_and_a_new_version() {
    let (mut s, mut f) = (MenuState::default(), facts());
    assert!(has(Menu::Sync, &s, &f, "Each time you open Claude, the latest version of the overlay is installed by itself."));
    assert_eq!(s.act(A::AutoSync, &f), [E::Save, E::Redraw]);
    assert!(!s.choices.is_auto_sync && s.choices.touched_auto_sync);
    assert!(has(Menu::Sync, &s, &f, "Turn it on to get the latest version of the overlay by itself each time you open Claude."));
    f.has_new = true;
    assert!(has(Menu::Sync, &s, &f, "The latest version of the overlay is ready"));
    assert_eq!(press(Menu::Sync, &mut s, &f, "Update"), [E::UpdateNow]);
    assert_eq!(s.act(A::AutoSync, &f), [E::Save, E::UpdateNow], "turned on with a new one there: installed at once");
}

#[test]
fn the_version_and_the_way_to_send_ideas() {
    let f = Facts { version: 26, ..facts() };
    let logo = |t: &El<A>| t.all().into_iter().find(|e| e.id == Some("issues".into())).map(|e| (e.on.clone(), e.tip.as_ref().map(|t| t.text.clone())));
    for is_on_pcs in [false, true] {
        let s = MenuState { is_on_pcs, ..Default::default() };
        assert!(has(Menu::Sync, &s, &f, "Version 26"));
        assert_eq!(logo(&tree(Menu::Sync, &s, &f)), Some((Some(A::OpenIssues), Some("Send in an idea or report a problem on GitHub".into()))));
    }
    let lacks = Facts { caps: Caps { pcs: false, projects: false, ..Caps::ALL }, ..f.clone() };
    assert!(has(Menu::Sync, &MenuState::default(), &lacks, "Version 26") && logo(&tree(Menu::Sync, &MenuState::default(), &lacks)).is_some());
    let mut h = Hand::new(Menu::Sync, MenuState::default());
    h.click("issues");
    assert_eq!(h.done, [E::OpenIssues]);
    assert_eq!(overlay_model::ISSUES, format!("{HOME}/issues"), "of the project itself, also after another new name");
}

#[test]
fn choosing_parts() {
    let (mut s, mut f) = (MenuState::default(), facts());
    f.link = "https://github.com/someone/web-shop".into();
    let part = |key: &str, files, names: &[&str], is_taken| Part { key: key.into(), files, is_taken, is_new: false, names: names.iter().map(|n| n.to_string()).collect() };
    s.choice = Some(Choice { folder: here().folder, url: f.link.clone(), parts: vec![part(".claude/skills", 5, &["deploy", "tidy-up"], false), part("src/", 61, &["src/shop.js"], true)] });
    for w in ["This isn't the overlay's own project", "The link goes to someone/web-shop. Choose what Sync may put in your folder \"Shop\".", "Claude skills  5 files", "deploy, tidy-up", "src  61 files"] { assert!(has(Menu::Sync, &s, &f, w), "{w}"); }
    assert!(!has(Menu::Sync, &s, &f, "src/shop.js"), "the names of a plain folder are in its tip");
    press(Menu::Sync, &mut s, &f, "src  61 files");
    assert!(has(Menu::Sync, &s, &f, "Turn on at least one"));
    assert_eq!(press(Menu::Sync, &mut s, &f, "Turn on at least one"), []);
    press(Menu::Sync, &mut s, &f, "Claude skills  5 files");
    let is = press(Menu::Sync, &mut s, &f, "Sync what is on");
    assert!(matches!(&is[..], [E::Chosen(c)] if c.parts[0].is_taken && !c.parts[1].is_taken));
    f.link.push('x');
    assert!(!has(Menu::Sync, &s, &f, "Sync what is on"), "only for the link it was asked for");
    f.link.pop();
    press(Menu::Sync, &mut s, &f, "Cancel, get nothing");
    assert!(s.choice.is_none() && has(Menu::Sync, &s, &f, "Sync now"));
    s.choice = Some(Choice { folder: here().folder, url: f.link.clone(), parts: vec![Part { is_new: true, ..part("CLAUDE.md", 0, &[], false) }] });
    assert!(has(Menu::Sync, &s, &f, "Sync what is on") && has(Menu::Sync, &s, &f, "It has something new since you last chose.") && has(Menu::Sync, &s, &f, "Instructions for Claude  New"));
}

#[test]
fn an_own_button_takes_a_long_prompt() {
    let (mut s, f) = (MenuState::default(), facts());
    press(Menu::Mine, &mut s, &f, "Make an overlay button");
    let tree = draw(Menu::Mine, &s, &f, &Theme::DARK);
    let most = tree.all().into_iter().find_map(|e| match &e.kind { overlay_ui::Kind::Field(x) if x.id == Slot::OwnText.name().into() => Some(x.most), _ => None });
    assert_eq!(most, Some(LONGEST_TEXT));
}

#[test]
fn own_buttons() {
    let (mut s, f) = (MenuState::default(), facts());
    press(Menu::Mine, &mut s, &f, "Explain");
    assert_eq!(s.choices.own.len(), 1, "a starter is added");
    press(Menu::Mine, &mut s, &f, "Make an overlay button");
    assert!(s.act(A::SaveOwn, &f) == [E::Redraw] && has(Menu::Mine, &s, &f, "Give it a name and a prompt first"));
    s.act(A::Typed(Slot::OwnName, " Test ".into()), &f);
    s.act(A::Typed(Slot::OwnText, "Test it".into()), &f);
    press(Menu::Mine, &mut s, &f, GLYPHS[4]);
    assert!(s.has_draft());
    s.opened(Menu::Mine);
    assert!(has(Menu::Mine, &s, &f, "Prompt it sends"), "one half made is still there");
    assert_eq!(press(Menu::Mine, &mut s, &f, "Save"), [E::Save, E::Redraw]);
    assert_eq!(s.choices.own[1], OwnButton { name: "Test".into(), icon: GLYPHS[4].into(), text: "Test it".into() });
    assert_eq!(press(Menu::Mine, &mut s, &f, "Test"), [E::Press(1)]);
    press(Menu::Mine, &mut s, &f, "up");
    assert_eq!(s.choices.own[0].name, "Test");
    press(Menu::Mine, &mut s, &f, "change");
    assert!(!s.has_draft());
    press(Menu::Mine, &mut s, &f, "Delete");
    assert_eq!((s.choices.own.len(), s.choices.own[0].name.as_str()), (1, "Explain"));
    press(Menu::Mine, &mut s, &f, "change");
    s.opened(Menu::Mine);
    assert!(s.editing.is_none(), "nothing was changed, so the list shows again");
    s.choices.own = vec![s.choices.own[0].clone(); MOST_OWN];
    assert!(!has(Menu::Mine, &s, &f, "Make an overlay button"));
}

#[test]
fn settings_show_and_hide() {
    let (mut s, f) = (MenuState::default(), facts());
    assert!(!has(Menu::Settings, &s, &f, "Show all"));
    assert_eq!(press(Menu::Settings, &mut s, &f, "Logistics"), [E::Save, E::PartsChanged]);
    assert!(!s.choices.shows("Logistics"));
    assert_eq!(press(Menu::Settings, &mut s, &f, "Show all"), [E::Save, E::PartsChanged]);
    assert!(s.choices.hidden.is_empty());
    assert!(!has(Menu::Settings, &s, &f, "Back to the first order"));
    s.choices.order = vec!["Usage".into(), "|".into(), "Sync".into()];
    assert_eq!(press(Menu::Settings, &mut s, &f, "Back to the first order"), [E::Save, E::PartsChanged]);
    assert!(s.choices.order.is_empty());
}

#[test]
fn icons_only_is_a_switch() {
    let (mut s, f) = (MenuState::default(), facts());
    assert!(!s.choices.is_icons);
    assert_eq!(press(Menu::Settings, &mut s, &f, "Icons only"), [E::Save, E::PartsChanged]);
    assert!(s.choices.is_icons && s.choices.hidden.is_empty());
    s.choices.hidden.push("Usage".into());
    press(Menu::Settings, &mut s, &f, "Show all");
    assert!(s.choices.is_icons, "that is for hidden buttons only");
    press(Menu::Settings, &mut s, &f, "Icons only");
    assert!(!s.choices.is_icons);
}

#[test]
fn what_an_app_lacks_is_not_there() {
    let mut f = facts();
    f.app = App::Antigravity;
    f.caps = Caps { walk: false, pcs: false, projects: false, keys: false, ..Caps::ALL };
    let s = MenuState { is_on_pcs: true, is_on_keys: true, ..Default::default() };
    assert!(!has(Menu::Settings, &s, &f, "GalleryWalk") && !has(Menu::Settings, &s, &f, "Hidden ones still work with their keys."));
    assert!(!has(Menu::Sync, &s, &f, "My PCs") && !has(Menu::Sync, &s, &f, "GitHub link") && has(Menu::Sync, &s, &f, "Sync now"));
    assert!(!has(Menu::Mine, &s, &f, "Keys") && has(Menu::Mine, &s, &f, "My overlay buttons"));
    f.caps = Caps { walk: false, ..Caps::ALL };
    assert!(!has(Menu::Mine, &s, &f, "GalleryWalk") && has(Menu::Mine, &s, &f, "Save point"));
    f.here = None;
    for m in [Menu::Walk, Menu::New, Menu::Report, Menu::Saves, Menu::Mine, Menu::Settings] { for w in words(m, &MenuState::default(), &f) { assert!(!w.contains("Claude"), "{w}"); } }
}

#[test]
fn every_menu_draws_with_odd_contents() {
    let mut f = facts();
    f.here = Some(Here { title: String::new(), folder: "/".into(), ..Default::default() });
    f.past = vec![Idea::default()];
    f.saves = vec![SavePoint { local: i64::MIN / 4, ..Default::default() }];
    let mut s = MenuState { choice: Some(Choice::default()), editing: Some(Editing { at: Some(99), ..Default::default() }), ..Default::default() };
    s.choices.own = vec![OwnButton::default(); 20];
    for page in [false, true] {
        s.is_on_pcs = page; s.is_on_keys = page; s.is_on_past = page;
        for m in [Menu::Walk, Menu::New, Menu::Project, Menu::Report, Menu::Saves, Menu::Sync, Menu::Mine, Menu::Settings] { assert!(kinds(|e| e.words().is_some(), &tree(m, &s, &f)) > 0); }
    }
    for a in [A::SaveOwn, A::DeleteOwn, A::Up(40), A::Change(40), A::AddStarter(9), A::KeyPressed(40, "x".into()), A::TurnPart("none".into())] { s.act(a, &f); }
}

/// Through the drawing engine, with a mouse and keys, as in the app.
struct Hand { text: overlay_ui::Text, view: overlay_ui::View<A>, menu: Menu, s: MenuState, f: Facts, done: Vec<E> }
impl Hand {
    fn new(menu: Menu, s: MenuState) -> Hand {
        let (text, f) = (overlay_ui::Text::new(), facts());
        let mut view = overlay_ui::View::new(1.0);
        view.motion = false;
        view.open(&text, draw(menu, &s, &f, &theme()), 0, false);
        Hand { text, view, menu, s, f, done: vec![] }
    }
    fn redraw(&mut self) { self.view.set(&self.text, draw(self.menu, &self.s, &self.f, &theme()), 0); }
    fn input(&mut self, i: overlay_ui::Input) {
        for a in self.view.input(&self.text, &mut overlay_ui::NoHost, i, 0).actions { let e = self.s.act(a, &self.f); self.done.extend(e); }
        self.redraw();
    }
    fn click(&mut self, slot: impl Into<overlay_ui::Id>) {
        let r = self.view.rect_of(slot).expect("it is there");
        let (x, y) = ((r.l + r.r) / 2, (r.t + r.b) / 2);
        self.input(overlay_ui::Input::Down { x, y, clicks: 1, shift: false });
        self.input(overlay_ui::Input::Up { x, y });
    }
    fn typed(&mut self, words: &str) { for c in words.chars() { self.input(overlay_ui::Input::Text(c.into())); } }
    fn press(&mut self, key: overlay_ui::Key, ctrl: bool, alt: bool) { self.input(overlay_ui::Input::Key(key, overlay_ui::Mods { ctrl, alt, shift: false })); }
    fn shown(&self) -> Vec<String> { self.view.tree().unwrap().all().iter().filter_map(|e| e.words()).collect() }
}

#[test]
fn a_number_and_words_typed_for_real() {
    let mut h = Hand::new(Menu::Walk, MenuState::default());
    h.click("count");
    h.typed("120");
    assert_eq!((h.s.choices.count.as_str(), h.s.count_box.as_deref()), ("120", Some("120")));
    h.press(overlay_ui::Key::Back, false, false);
    assert_eq!(h.s.choices.count, "12");
    h.click("walk-extra");
    h.typed("a\u{e9}");
    assert_eq!((h.s.choices.walk_extra.as_str(), h.s.count_box.as_deref()), ("a\u{e9}", None));
    h.click("remember");
    assert!(!h.s.choices.is_remembering && h.done.contains(&E::Save));
}

#[test]
fn keys_pressed_for_real() {
    let mut h = Hand::new(Menu::Mine, MenuState { is_on_keys: true, ..Default::default() });
    h.click(("key", 1));
    assert_eq!(h.s.picking, Some(1));
    h.press(overlay_ui::Key::Char('K'), true, true);
    assert_eq!((h.s.choices.keys.chosen[1].as_str(), h.s.picking), ("Ctrl+Alt+K", None));
    assert!(h.shown().contains(&"Ctrl+Alt+K".to_string()));
    h.click(("key", 1));
    h.press(overlay_ui::Key::Back, false, false);
    assert!(h.shown().contains(&"off".to_string()) && h.s.picking.is_none());
}

#[test]
fn an_address_typed_for_real() {
    let mut h = Hand::new(Menu::Sync, MenuState { is_on_pcs: true, ..Default::default() });
    h.click(("address", h.s.turn));
    h.typed("MY-PC");
    let a = h.view.tree().unwrap().click("Connect").unwrap();
    assert_eq!(h.s.act(a, &h.f), [E::AddPc("MY-PC".into()), E::Redraw]);
    h.redraw();
    assert!(!h.shown().contains(&"MY-PC".to_string()), "emptied");
}

/// Several menus can be open at once, once they are dragged off their buttons.
#[test]
fn one_menu_leaves_the_boxes_of_another_alone() {
    let (mut s, f) = (MenuState::default(), facts());
    s.act(A::Typed(Slot::Link, "github.com/me".into()), &f);
    s.act(A::Typed(Slot::Address, "MY-PC".into()), &f);
    s.act(A::Typed(Slot::Count, "7".into()), &f);
    let turn = s.turn;
    press(Menu::New, &mut s, &f, "Long");
    press(Menu::Settings, &mut s, &f, "Usage");
    s.opened(Menu::Saves);
    s.closed(Menu::Project, &f);
    assert_eq!((s.link(&f), s.address_box.as_str(), s.count_box.as_deref(), s.typing, s.turn), ("github.com/me", "MY-PC", Some("7"), Some(Slot::Count), turn));
    s.act(A::KeyTurned(1, true), &f);
    s.closed(Menu::New, &f);
    assert_eq!(s.picking, Some(1), "the box for keys still waits");
    press(Menu::Walk, &mut s, &f, "Deep");
    assert_eq!((s.count_box.as_deref(), s.link(&f)), (None, "github.com/me"));
    press(Menu::Sync, &mut s, &f, "My PCs");
    assert!(s.link_box.is_none() && s.address_box.is_empty());
}

#[test]
fn every_menu_has_a_handle_or_a_cross() {
    let all = [Menu::Walk, Menu::New, Menu::Project, Menu::Report, Menu::Saves, Menu::Mine, Menu::Settings, Menu::Sync];
    let (mut s, f) = (MenuState::default(), facts());
    let crosses = |m, s: &MenuState| kinds(|e| e.on == Some(A::PutAway), &tree(m, s, &f));
    for m in all { assert_eq!(crosses(m, &s), 0, "{m:?}"); }
    s.torn = all.to_vec();
    for m in all { assert_eq!(crosses(m, &s), 1, "{m:?}"); assert_eq!(tree(m, &s, &f).all().into_iter().filter_map(|e| e.on.as_ref()).filter_map(A::menu).find(|x| *x != m), None, "{m:?}: all it does is its own"); }
    assert_eq!(words(Menu::Settings, &s, &f).iter().filter(|w| *w == "Settings").count(), 1);
}
