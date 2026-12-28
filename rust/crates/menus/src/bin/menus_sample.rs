//! Draws every menu with made-up data to a picture, laid out as the C# program's `--sample file.png`: menus_sample file.png [light] [more]
//! With "more": the states that picture does not have. With "project": only that menu, drawn as the program does, where long words scroll.
use overlay_menus::*;
use overlay_ui::{picture, sample, Clock, El, Text, Theme};

fn part(key: &str, files: usize, is_taken: bool, names: &[&str]) -> Part { Part { key: key.into(), files, is_taken, is_new: false, names: names.iter().map(|n| n.to_string()).collect() } }

/// The menus in the order of the C# picture.
fn menus(theme: &Theme) -> Vec<El<MenuAction>> {
    let here = Here { title: "Holiday plan".into(), can_take_prompts: true, ..Default::default() };
    let facts = Facts { version: 26, here: Some(here.clone()), ..Default::default() };
    let shop = Facts { version: 26, here: Some(Here { folder: "C:\\Made up\\Shop".into(), ..here }), ..Default::default() };
    let with = |change: &dyn Fn(&mut MenuState)| { let mut s = MenuState::default(); change(&mut s); s };
    let own = |name: &str, n: usize, text: &str| OwnButton { name: name.into(), icon: GLYPHS[n].into(), text: text.into() };
    let url = "https://github.com/someone/web-shop";
    let folder = shop.folder().unwrap().to_string();
    let parts = vec![
        part(".claude/skills", 5, false, &["deploy", "tidy-up"]), part(".claude/commands", 1, false, &["release"]), part("CLAUDE.md", 1, true, &["CLAUDE.md"]),
        part("images/", 24, true, &["images/logo.png"]), part("src/", 61, true, &["src/shop.js"]), part("", 3, true, &["index.html", "package.json", "README.md"]),
    ];
    let see = |m, s: MenuState, f: &Facts| draw(m, &s, f, theme);
    vec![
        see(Menu::Walk, with(&|s| s.choices.count = "33".into()), &Facts { guess: "About 2.1M tokens, 4% of your 5-hour limit, 6 minutes".into(), ..facts.clone() }),
        see(Menu::Walk, with(&|s| { s.is_on_advanced = true; s.choices.level = "Deep".into(); s.choices.help[2].model = "Haiku".into(); s.choices.is_plain = true; }), &facts),
        see(Menu::Walk, with(&|s| s.is_on_past = true), &facts),
        see(Menu::New, with(&|_| {}), &facts),
        see(Menu::Project, with(&|_| {}), &facts),
        see(Menu::Report, with(&|_| {}), &facts),
        see(Menu::Report, with(&|s| { s.choices.report = "Checklist".into(); s.choices.often = "2".into(); s.choices.unit = "Hours".into(); }), &Facts { local_now: 20_000 * 86_400_000 + 50_000_000, asks: vec![
            Asks { chat: "a".into(), title: "Holiday plan".into(), every: 1_800_000, next: 20_000 * 86_400_000 + 51_000_000, is_here: true, ..Default::default() },
            Asks { chat: "b".into(), title: "A web shop with quite a long name that has to be cut".into(), every: 86_400_000, waits: "waits for your limit to reset".into(), ..Default::default() }], ..facts.clone() }),
        see(Menu::Report, with(&|s| s.is_on_todo = true), &facts),
        see(Menu::Report, with(&|s| s.is_on_todo = true), &Facts { todo: Some(Todo { chat: "a".into(), is_coming: false, tasks: ["Pick the dates", "Book the flights and check what the bags cost on the way back too", "Find a hotel near the beach", "Ask the neighbors to feed the cat"].iter().zip(1..).map(|(n, i)| Task { number: i, name: (*n).into(), is_done: i == 1 || i == 3 }).collect() }), ..facts.clone() }),
        see(Menu::Mine, with(&|_| {}), &facts),
        see(Menu::Mine, with(&|s| s.choices.own = vec![own("Explain", 1, "x"), own("Test it", 2, "x")]), &facts),
        see(Menu::Mine, with(&|s| s.is_on_keys = true), &facts),
        see(Menu::Mine, with(&|s| s.is_on_quiet = true), &facts),
        see(Menu::Mine, with(&|s| s.is_on_quiet = true), &Facts { linking: Some(Linking { name: "Web shop".into(), is_asked: true, has_url: true, ..Default::default() }), linked: vec![Linked { project: "a".into(), name: "Quiet test".into() }], ..facts.clone() }),
        see(Menu::Mine, with(&|s| s.editing = Some(Editing { draft: own("Explain", 1, "Explain what you just did"), ..Default::default() })), &facts),
        see(Menu::Settings, with(&|s| s.choices.hidden = vec!["Logistics".into()]), &facts),
        see(Menu::Saves, with(&|_| {}), &shop),
        see(Menu::Sync, with(&|s| s.synced = Synced { folder: Some(folder.clone()), words: "You already have the latest version of the overlay.".into(), ..Default::default() }), &shop),
        see(Menu::Sync, with(&|s| s.choice = Some(Choice { folder: folder.clone(), url: url.into(), parts: parts.clone() })), &Facts { link: url.into(), ..shop.clone() }),
        see(Menu::Sync, with(&|s| s.is_on_pcs = true), &Facts { pcs: Pcs { name: "MY-LAPTOP".into(), here: "192.168.1.20".into(), ..Default::default() }, ..shop.clone() }),
    ]
}

/// Lists with something in them, questions and complaints.
fn more(theme: &Theme) -> Vec<El<MenuAction>> {
    let here = Here { title: "Holiday plan with quite a long name that has to be cut somewhere".into(), folder: "C:\\Made up\\Shop".into(), has_agents: true, ..Default::default() };
    let folder = here.folder.clone();
    let idea = |walk: &str, n, name: &str, page: &str| Idea { walk: walk.into(), name: name.into(), what: "What it does".into(), page: page.into(), number: n, mark: ["", "picked", "", "built", "no"][n as usize % 5].into() };
    let day = 86_400_000;
    let mut facts = Facts {
        version: 26,
        here: Some(here), has_picks: true, link: "https://github.com/someone/web-shop".into(), left_out: Some(vec!["Claude skills".into(), "images".into()]), has_new: true, local_now: 20_000 * day + 60_000_000,
        past: (1..=16).map(|n| if n < 14 { idea("Monday, colors", n, "Dark mode", "https://claude.ai/x/1") } else { idea("Tuesday, sounds", n, "A bell when it is done, and quite a few more words than fit on one line", "gallery-walk/t.html") }).collect(),
        saves: (0..8).map(|n| SavePoint { file: n.to_string(), label: if n % 3 == 1 { "before sync".into() } else { String::new() }, local: 20_000 * day - n * day + 50_000_000 }).collect(),
        pcs: Pcs { name: "MY-LAPTOP".into(), here: "192.168.1.20".into(), code: "ABCDE-FGHJK-MNPQR-STUVW".into(), all: vec![Pc { id: 1, address: "HOME".into(), name: "HOME".into(), is_near: true }, Pc { id: 2, address: "192.168.1.9".into(), ..Default::default() }], is_tailscale_on: true, found: vec!["WORK-PC".into()] },
        ..Default::default()
    };
    let mut s = MenuState { is_on_past: true, open_idea: Some((16, "A bell when it is done, and quite a few more words than fit on one line".into())), pc_words: "Connected to HOME. It shows your chats too.".into(), asked: Some(Asked::Save("1".into())), ..Default::default() };
    let mut out = vec![draw(Menu::Walk, &s, &facts, theme), draw(Menu::Saves, &s, &facts, theme), draw(Menu::New, &s, &facts, theme)];
    s.asked = Some(Asked::TakeAll);
    s.synced = Synced { folder: Some(folder.clone()), words: "2 new, 1 changed, 0 removed.".into(), kept: (0..12).map(|n| format!("src/page{n}.html")).collect(), unsafes: vec![".mcp.json".into(), ".claude/settings.json".into()] };
    out.push(draw(Menu::Sync, &s, &facts, theme));
    s.asked = Some(Asked::Code);
    s.is_on_pcs = true;
    out.push(draw(Menu::Sync, &s, &facts, theme));
    s.is_on_pcs = false;
    s.choice = Some(Choice { folder, url: facts.link.clone(), parts: vec![Part { is_new: true, ..part("CLAUDE.md", 0, false, &[]) }, part(".claude/skills", 0, false, &[])] });
    out.push(draw(Menu::Sync, &s, &facts, theme));
    s.choices.own = vec![OwnButton { name: "Explain".into(), icon: GLYPHS[1].into(), text: "x".into() }];
    s.editing = Some(Editing { at: Some(0), draft: OwnButton { text: "A longer prompt that goes on for more than one line, as most of them do.\nAnd a second line.".into(), ..s.choices.own[0].clone() }, is_missing: true });
    out.push(draw(Menu::Mine, &s, &facts, theme));
    s.is_on_keys = true;
    s.choices.keys.taken[1] = true;
    s.choices.keys.typing[2] = true;
    s.choices.keys.set(4, "");
    out.push(draw(Menu::Mine, &s, &facts, theme));
    facts.app = overlay_model::App::Antigravity;
    facts.caps = Caps { walk: false, project: false, pcs: false, projects: false, ..Caps::ALL };
    out.push(draw(Menu::Settings, &s, &facts, theme));
    out.push(draw(Menu::Sync, &MenuState::default(), &facts, theme));
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let theme = Theme::of(args.iter().any(|a| a == "light"));
    let all = if args.iter().any(|a| a == "more") { more(&theme) } else { menus(&theme) };
    let page = sample::page(&theme, &Clock::system(), all.into_iter().map(El::drop_actions).collect());
    let (w, h, mut px) = if args.iter().any(|a| a == "project") { picture(&Text::new(), &draw(Menu::Project, &MenuState::default(), &Facts::default(), &theme), 2.0) } else { picture(&Text::new(), &page, 2.0) };
    for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
    let to = args.first().map_or("menus.png", |a| a);
    let mut png = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(to).expect("a place to write to")), w as u32, h as u32);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(&px)).expect("written");
    println!("{to}: {w} x {h}");
}
