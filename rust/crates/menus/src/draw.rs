//! The menus themselves.
use crate::{act::MenuAction as A, act::*, state::*};
use overlay_model::time;
use overlay_ui::{boxed, check, chip, clickable, column, ends, field, go, icon, key_box, line, line_box, long_box, menu, number_chip, pick, ring, room, row, scroll, sign, small, strong, switch, tab, text, text_box, topped, wrap, wrapped, Align, Color, El, Icon, Id, Keyed, KeyTold, Skin, Theme, Told, BLUE, GREEN, PICKED, RED};

type E = El<MenuAction>;

/// The tree of a menu, for how things are now. Usage and Logistics are drawn by `overlay_ui::usage` and `logistics`: here they are empty.
pub fn draw(which: Menu, state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let all = match which {
        Menu::Walk => walk(state, facts, theme),
        Menu::New => new(state, facts, theme),
        Menu::Project => project(state, facts, theme),
        Menu::Report => report(state, facts, theme),
        Menu::Saves => saves(state, facts, theme),
        Menu::Mine => mine(state, facts, theme),
        Menu::Settings => settings(state, facts, theme),
        Menu::Usage | Menu::Logistics => column(vec![]),
        Menu::Sync => if state.is_on_pcs && facts.caps.pcs { my_pcs(state, facts, theme) } else { sync(state, facts, theme) },
    };
    let name = match which { Menu::Walk => "GalleryWalk", Menu::New => "Continue with New", Menu::Project => "New project", Menu::Report => "Progress report", Menu::Saves => "Save points", Menu::Mine => "My overlay buttons", Menu::Sync => "Sync", Menu::Settings => "Settings", Menu::Usage | Menu::Logistics => return all };
    topped(all, name, state.torn.contains(&which).then_some(A::PutAway), theme)
}

fn told() -> Told<A> { Told::new(|id, words| A::Typed(Slot::of(id), words)).left(|id| A::Left(Slot::of(id))) }
fn dim(words: impl Into<String>, theme: &Theme) -> E { text(words, theme.dim, 11.0) }
fn centered(words: impl Into<String>, theme: &Theme) -> E { dim(words, theme).across(Align::Middle).gap(6.0) }

fn chips(label: &str, options: &[&str], now: &str, theme: &Theme, what: Pick) -> E {
    pick(label, options.iter().map(|o| chip(o, *o == now, theme, A::Pick(what, (*o).into()))).collect(), theme)
}

// ---- GalleryWalk ----

fn walk(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let c = &state.choices;
    let past = if facts.past.is_empty() { "Past ideas".to_string() } else { format!("Past ideas ({})", facts.past.len()) };
    let mut all = vec![row(vec![tab("New walk", !state.is_on_past, theme, A::WalkTab { is_past: false }), tab(&past, state.is_on_past, theme, A::WalkTab { is_past: true })])];
    if facts.has_picks {
        all.push(wrapped("Your picks are not in the chat yet. Try again, or paste them there.", theme.dim).gap(9.0));
        all.push(go("Send my picks", A::SendPicks));
    }
    if state.is_on_past {
        all.push(past_list(state, facts, theme));
        return menu(column(all), 360.0, theme);
    }
    // The usual numbers, and a box for any other.
    let own = state.count_box.clone().unwrap_or_else(|| if c.has_usual_count() { String::new() } else { c.count.clone() });
    let mut counts: Vec<E> = COUNTS.iter().map(|n| chip(n, own.is_empty() && c.count == *n, theme, A::Count((*n).into()))).collect();
    counts.push(number_chip(Slot::Count.name(), &own, "Custom", 3, theme, told()).tip(format!("Your own number, up to {MOST_IDEAS}")));
    all.push(pick("How many ideas", counts, theme));
    all.push(chips("Level", &LEVELS, &c.level, theme, Pick::Level));
    let help = c.help();
    all.push(dim(match (help.count.as_str(), c.level.as_str()) {
        ("0", "Quick") => "Short ideas, without looking around. Uses the least of your limit.".to_string(),
        ("0", "Deep") => "Looks at your project, and in many directions.".into(),
        ("0", _) => "Looks at your project first.".into(),
        (n, level) => format!("{n} {}helpers brainstorm. {}", if help.model == "Same" { String::new() } else { format!("{} ", help.model) }, if level == "Deep" && help.model == "Same" { "Uses the most of your limit." } else { "Uses more of your limit." }),
    }, theme).gap(4.0));
    let styles = STYLES.iter().map(|(name, what)| {
        let what = what[..1].to_uppercase() + &what[1..];
        chip(name, c.picked.iter().any(|p| p == name), theme, A::Pick(Pick::Style, (*name).into())).quick_tip(what)
    });
    all.push(pick("Style, pick as many as you like", styles.collect(), theme));
    if c.picked.is_empty() { all.push(dim(format!("Nothing picked, so {} surprises you", facts.app.name()), theme).gap(4.0)); }
    all.push(chips("Gallery look", &LOOKS, &c.look, theme, Pick::Look));
    all.push(dim(match c.look.as_str() { "Minimal" => "No drawings or mixing. Uses the least of your limit.", "Slide show" => "One idea at a time, with drawings.", _ => "All ideas side by side, with drawings." }, theme).gap(4.0));
    let extras = [(SHORT_FIRST, c.is_short, "Only a name and one line first. Ideas you pick get the full story later. Uses less of your limit."), (PLAIN, c.is_plain, "Every card is written for someone who does not write code."), (COLORS, c.has_colors, "The gallery gets the colors of your project.")];
    all.push(pick("Extras", extras.iter().map(|(name, is_on, tip)| chip(name, *is_on, theme, A::Pick(Pick::Extra, (*name).into())).quick_tip(*tip)).collect(), theme));
    all.push(text_box(Slot::WalkExtra.name(), "Add to the prompt", &c.walk_extra, 58.0, theme, told()));
    all.push(check("remember", c.is_remembering, "Remember ideas, so they don't come back", theme, A::Remember).high(15.0).gap(11.0));
    all.push(clickable(text(if state.is_on_advanced { "Hide advanced settings" } else { "Advanced settings" }, BLUE, 11.0), theme, "", A::Advanced).margin(-7.0, 6.0, -7.0, 0.0));
    if state.is_on_advanced {
        let counts = HELPERS.iter().map(|n| chip(if *n == "0" { "None" } else { n }, help.count == *n, theme, A::Pick(Pick::Helpers, (*n).into()))).collect();
        all.push(pick(&format!("Helpers on {}", c.level), counts, theme));
        if help.count != "0" {
            let models = MODELS.iter().map(|m| chip(if *m == "Same" { "Same as chat" } else { m }, help.model == *m, theme, A::Pick(Pick::Model, (*m).into()))).collect();
            all.push(pick("Helpers run on", models, theme));
            all.push(dim("Haiku is the lightest on your limit, then Sonnet", theme).gap(4.0));
        }
    }
    all.push(go("Start GalleryWalk", A::StartWalk));
    if !facts.guess.is_empty() { all.push(centered(&facts.guess, theme)); }
    all.push(centered(match &facts.here { Some(h) if h.can_take_prompts => format!("Sends to: {}", h.title), None if facts.app == overlay_model::App::Claude => "Sends to the project on screen".into(), _ => "Opens a new chat, then press Enter there".into() }, theme));
    menu(column(all), 360.0, theme)
}

/// The ideas of earlier walks, the last walk first.
fn past_list(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    if facts.past.is_empty() { return dim("Ideas show here after a walk with \"Remember\" ticked", theme).gap(11.0); }
    let find = state.past_find.trim().to_lowercase();
    let only = MARKS.iter().find(|m| m.0 == state.past_show).map(|m| m.1);
    let mut walks: Vec<(&str, Vec<&Idea>)> = vec![];
    for idea in &facts.past {
        // By any of its words, its walk's, or its number.
        let is_found = find.is_empty() || idea.number.to_string() == find || [&idea.name, &idea.what, &idea.walk].iter().any(|w| w.to_lowercase().contains(&find));
        if !is_found || only.is_some_and(|m| m != idea.mark) { continue; }
        match walks.iter_mut().find(|w| w.0 == idea.walk) { Some(w) => w.1.push(idea), None => walks.push((&idea.walk, vec![idea])) }
    }
    let mut list = vec![];
    if walks.is_empty() { list.push(dim("Nothing found", theme)); }
    for (name, ideas) in walks.iter().rev() {
        let page = &ideas[0].page;
        let head = strong(format!("{name} ({})", ideas.len()), theme.text, 12.0);
        list.push(if page.is_empty() { head } else {
            let folder = facts.here.as_ref().map_or(String::new(), |h| h.folder.clone());
            clickable(ends(head, text(if page.starts_with("http") { "open gallery" } else { "show file" }, BLUE, 11.0)), theme, "", A::OpenPage { page: page.clone(), folder })
        });
        for idea in ideas {
            let words = if idea.number > 0 { format!("{}  {}", idea.number, idea.name) } else { idea.name.clone() };
            let is_open = state.open_idea.as_ref().is_some_and(|(n, name)| *n == idea.number && *name == idea.name);
            let line = text(words, if is_open { theme.text } else { theme.dim }, 12.0);
            let mark = MARKS.iter().find(|m| m.1 == idea.mark);
            let line = match mark { Some((_, m)) => ends(line, text(match *m { "no" => "not for me", m => m }, match *m { "built" => GREEN, "no" => theme.dim, _ => BLUE }, 11.0)), None => line };
            let row = clickable(line, theme, "", A::OpenIdea { number: idea.number, name: idea.name.clone() }).pad(7.0, 1.0, 7.0, 2.0);
            list.push(if is_open { row } else { row.tip(idea.what.clone()).tip_width(300.0) });
            if is_open {
                if !idea.what.is_empty() { list.push(wrapped(&idea.what, theme.text)); }
                // A second click takes it away again.
                let marks = MARKS.iter().map(|(name, m)| chip(name, idea.mark == *m, theme, A::MarkIdea { number: idea.number, name: idea.name.clone(), mark: if idea.mark == *m { "" } else { m } })).collect();
                list.push(wrap(marks).margin(0.0, 5.0, 0.0, 0.0));
            }
        }
        list.push(room(9.0));
    }
    let shows = ["All"].into_iter().chain(MARKS.iter().map(|m| m.0)).map(|name| chip(name, if state.past_show.is_empty() { name == "All" } else { name == state.past_show }, theme, A::Pick(Pick::Past, name.into()))).collect();
    column(vec![
        line_box(Slot::PastFind.name(), "Search", &state.past_find, 60, theme, told()),
        wrap(shows).margin(0.0, 9.0, 0.0, 0.0),
        scroll("past", column(list), 330.0).gap(4.0),
    ])
}

// ---- Continue with New ----

fn new(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let c = &state.choices;
    let app = facts.app.name();
    let mut all = vec![
        strong(facts.here.as_ref().map_or(format!("Open {} first", facts.a_chat()), |h| format!("Continue: {}", h.title)), theme.text, 12.0),
        chips("HANDOFF.md, what we did and what is next", &SIZES, &c.detail, theme, Pick::Detail),
        dim(match c.detail.as_str() { "Short" => "Your last 3 requests and the files", "Long" => "Your last 60 requests, and where to find the rest", _ => "Your last 10 requests, the answers and the files" }, theme).gap(4.0),
    ];
    match facts.here.as_ref().filter(|h| !h.folder.is_empty() && h.has_agents) {
        Some(h) => all.push(dim(format!("AGENTS.md is already there, and stays as it is{}", if h.has_claude { "" } else { ". Adds CLAUDE.md" }), theme).gap(11.0)),
        None => {
            all.push(chips("AGENTS.md, what the project is", &SIZES, &c.agents, theme, Pick::Agents));
            all.push(dim(match c.agents.as_str() { "Short" => "The basics and main folders. Best for your limit", "Long" => "Every folder and file that matters. Uses the most", _ => "Also what each main folder is for" }, theme).gap(4.0));
        }
    }
    all.push(chips(&format!("How much {app} should do"), &ACTIONS, &c.action, theme, Pick::Action));
    all.push(dim(match c.action.as_str() { "Just catch up" => "Tells you where things are, then waits", "Keep going" => "Works through everything that is left", _ => "Does one step, then shows you" }, theme).gap(4.0));
    all.push(text_box(Slot::NewExtra.name(), "What to focus on", &c.new_extra, 58.0, theme, told()));
    all.push(go("Continue with New", A::StartNew));
    all.push(centered(format!("OK the folder in {app}, then press Enter"), theme));
    menu(column(all), 360.0, theme)
}

// ---- New project ----

fn project(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let c = &state.choices;
    let app = facts.app.name();
    let prompt = if c.project_prompt.is_empty() { overlay_model::PROJECT_PROMPT } else { &c.project_prompt };
    let all = vec![
        strong("Start a new project", theme.text, 12.0),
        line_box(Slot::ProjectName.name(), "Project name, or leave it empty", &c.project_name, 60, theme, told()),
        text_box(Slot::Idea.name(), "What you want to make, or leave it empty", &c.idea, 44.0, theme, told()),
        chips("Put it on GitHub", &GITHUBS, &c.github, theme, Pick::GitHub),
        wrapped(match c.github.as_str() {
            "Yes" => "Private at first. Each feature gets its own branch and goes into main when its tests pass.".into(), "No" => "Stays on your PC.".into(), "Ask me" => format!("{app} asks you before it makes anything there."),
            _ => "Nothing picked, so the prompt says nothing about it.".into(),
        }, theme.dim).gap(4.0),
        ends(dim(if c.project_prompt.is_empty() { "Prompt, click in it to change it" } else { "Prompt, your own version" }, theme).down(Align::Middle), small("Reset", BLUE, A::ResetPrompt).tip("Brings the default prompt back")).gap(9.0),
        field(Slot::ProjectPrompt.name(), prompt, theme, told()).lines(1500).high(194.0).margin(0.0, 3.0, 0.0, 0.0),
        wrapped("What you fill in and pick above is always added to it.", theme.dim).gap(4.0),
        chips("Where it goes", &STARTS, &c.start, theme, Pick::Start),
        wrapped(match (c.start.as_str(), &facts.here) {
            ("Copy", _) => "Copies the prompt, to paste it yourself.".into(),
            ("Open chat", Some(h)) => format!("Sends to: {}", h.title),
            ("Open chat", None) => format!("Open {} first", facts.a_chat()),
            _ => format!("Makes a new project in {app} and starts its first chat with the prompt."),
        }, theme.dim).gap(4.0),
        go("Start new project", A::StartProject),
    ];
    menu(column(all), 360.0, theme)
}

// ---- Progress report ----

fn report(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let c = &state.choices;
    let templates = TEMPLATES.iter().map(|(name, what)| chip(name, c.report == *name, theme, A::Pick(Pick::Report, (*name).into())).quick_tip(*what)).collect();
    let what = TEMPLATES.iter().find(|t| t.0 == c.report).map_or("", |t| t.1);
    let left = facts.todo.as_ref().map_or(0, Todo::left);
    let tabs = row(vec![tab("Report", !state.is_on_todo, theme, A::ReportTab { is_todo: false }), tab(&if left > 0 { format!("To-do list ({left})") } else { "To-do list".into() }, state.is_on_todo, theme, A::ReportTab { is_todo: true })]);
    if state.is_on_todo { return menu(column(vec![tabs, todo(state, facts, theme)]), 340.0, theme); }
    let is_own = c.report == OWN;
    let mut all = vec![
        tabs,
        strong("Ask for a progress report", theme.text, 12.0).gap(11.0),
        wrapped(if is_own { "In your own words, just as you type them." } else { "In plain words, with no code or big words." }, theme.dim).gap(3.0),
        pick("How it looks", templates, theme),
        dim(what, theme).gap(4.0),
        if is_own { text_box(Slot::ReportOwn.name(), "Your prompt. While it is empty, Sorted is sent.", &c.report_own, 88.0, theme, told()) } else { text_box(Slot::ReportExtra.name(), "Add to the prompt", &c.report_extra, 44.0, theme, told()) },
        go("Ask once now", A::AskReport),
        centered(facts.here.as_ref().map_or("Open a Code chat or a project first".to_string(), |h| format!("Sends to: {}", h.title)), theme),
        line(theme).gap(11.0),
    ];
    // A number, and what it counts.
    let often = state.often_box.as_ref().unwrap_or(&c.often);
    let mut parts = vec![number_chip(Slot::Often.name(), often, "30", 3, theme, told())];
    parts.extend(UNITS.iter().map(|(name, _)| chip(name, c.unit == *name, theme, A::Pick(Pick::Unit, (*name).into()))));
    all.push(pick("Or ask again and again, every", parts, theme));
    let (picked, every_ms) = (c.picked_every(), c.every());
    if picked != every_ms { all.push(dim(format!("The {} is {}", if picked < every_ms { "shortest" } else { "longest" }, every(every_ms).replace("every ", "")), theme).gap(4.0)); }
    // The person's own words say themselves what they want.
    let is_new_only = c.is_new_only && !is_own;
    if !is_own { all.push(check("new-only", c.is_new_only, "Tell only what's new", theme, A::NewOnly).high(15.0).gap(11.0)); }
    // The overlay can't read the main chat of a project, so it can't tell there.
    if facts.here.is_some() { all.push(check("skipping", c.is_skipping, "Skip a turn when nothing happened", theme, A::Skipping).high(15.0).gap(if is_own { 11.0 } else { 7.0 })); }
    all.push(chips("Wait when this much of the 5-hour limit is used", &WAITS, &c.wait_at, theme, Pick::WaitAt));
    let has_one = facts.asks.iter().any(|a| a.is_here);
    // The overlay can't tell before it looks whether a project is on screen. Only Claude has them.
    let is_maybe_project = facts.here.is_none() && facts.app == overlay_model::App::Claude;
    if facts.here.is_some() || is_maybe_project { all.push(go(&format!("{} {}", if has_one { "Change it to" } else { "Ask" }, every(every_ms)), A::StartAsking)); }
    if is_maybe_project {
        all.push(wrapped("In a project's main chat, the overlay types one line each time. It can only do that while that chat is on screen and nothing is typed in it. Until then it waits.", theme.dim).gap(7.0));
        if is_new_only { all.push(wrapped("The first report is whole. The ones after it tell only what changed.", theme.dim).gap(4.0)); }
    } else {
        if is_new_only { all.push(wrapped(format!("No whole report each time: {} only names what is done, and the To-do list page shows it.", facts.app.name()), theme.dim).gap(7.0)); }
        all.push(wrapped(format!("{} Each report uses a little of your limit.", if has_one { "" } else { "The first one comes now." }).trim_start(), theme.dim).gap(7.0));
    }
    if !facts.asks.is_empty() {
        all.push(strong("On a schedule", theme.text, 12.0).gap(11.0));
        let list = facts.asks.iter().map(|a| {
            let next = if a.is_by_claude { "kept by Claude".into() } else if a.waits.is_empty() { format!("next {}", when(a.next, facts.local_now).replace("Today ", "at ")) } else { a.waits.clone() };
            let words = column(vec![text(if a.title.is_empty() { "New chat" } else { &a.title }, theme.text, 12.0), dim(format!("{}, {next}", every(a.every)), theme)]);
            let stop = small("Stop", RED, A::StopAsking(a.chat.clone()));
            if !a.is_by_claude { return ends(words, stop.down(Align::Middle)).gap(5.0); }
            let hide = small("Hide", theme.dim, A::HideAsking(a.chat.clone())).tip("Takes it off this list, for when you already stopped it in Claude. It does not stop it.");
            ends(words, row(vec![hide, stop.tip("Open that project's main chat first. One line goes in it to stop the reports.")]).down(Align::Middle)).gap(5.0)
        });
        all.push(scroll("asks", column(list.collect()), 170.0));
    }
    menu(column(all), 340.0, theme)
}

/// The page with the list the overlay keeps. Claude is asked for the whole list once, and after that only for numbers.
fn todo(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let app = facts.app.name();
    let Some(here) = &facts.here else { return column(vec![strong(format!("Open {} first", facts.a_chat()), theme.text, 12.0).gap(11.0), wrapped("The list is for one chat on this PC. The overlay can't read the main chat of a project.", theme.dim).gap(4.0)]) };
    let mut all = vec![strong(if here.title.is_empty() { "New chat" } else { &here.title }, theme.text, 12.0).gap(11.0)];
    let list = facts.todo.as_ref().filter(|t| !t.tasks.is_empty());
    let is_coming = facts.todo.as_ref().is_some_and(|t| t.is_coming);
    let Some(list) = list else {
        all.push(wrapped(format!("{app} writes down once what has to be done, and the overlay keeps it. After that {app} only names what is done, so it never writes the list again. That uses far less of your limit."), theme.dim).gap(4.0));
        if is_coming { all.push(wrapped(format!("{app} was asked. The list shows here once it is written."), theme.text).gap(9.0)); }
        all.push(go(if is_coming { "Ask again" } else { "Make the list" }, A::AskTodo { is_whole: true }));
        return column(all);
    };
    let done = list.tasks.len() - list.left();
    all.push(dim(format!("{done} of {} done", list.tasks.len()), theme).gap(2.0));
    // A row does not cut its words with dots itself. The tip has them all.
    let short = |name: &str| if name.chars().count() > 46 { name.chars().take(44).collect::<String>().trim_end().to_string() + "..." } else { name.into() };
    // What is left goes first.
    let (left, over): (Vec<_>, Vec<_>) = list.tasks.iter().partition(|t| !t.is_done);
    let rows = left.into_iter().chain(over).map(|t| check(("task", t.number as usize), t.is_done, &short(&t.name), theme, A::TurnTask(list.chat.clone(), t.number)).tip(t.name.clone()).tip_width(300.0).gap(6.0)).collect();
    all.push(scroll("tasks", column(rows), 260.0));
    if is_coming { all.push(wrapped(format!("{app} was asked for a new list. It takes the place of this one once it is written."), theme.text).gap(9.0)); }
    all.push(go("Ask what's done", A::AskTodo { is_whole: false }));
    all.push(wrapped(format!("{app} ticks things off by itself when it finishes them, for almost nothing. Asking makes it read the chat again, which uses more. You can tick them yourself, too."), theme.dim).gap(7.0));
    let is_sure = state.asked == Some(Asked::Todo(list.chat.clone()));
    all.push(row(vec![small("Write a new list", BLUE, A::AskTodo { is_whole: true }).tip(format!("{app} writes the whole list again")), small(if is_sure { "Sure? Click again" } else { "Remove" }, RED, A::DropTodo(list.chat.clone()))]).margin(-6.0, 6.0, 0.0, 0.0));
    column(all)
}

// ---- Save points ----

/// "Today 14:05" or "3 Dec 09:12".
fn when(at: time::Ms, now: time::Ms) -> String {
    let t = time::text(at);
    if at.div_euclid(time::DAY) == now.div_euclid(time::DAY) { return format!("Today {}", &t[11..16]); }
    let month = t[5..7].parse::<usize>().unwrap_or(1);
    let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {} {}", t[8..10].trim_start_matches('0'), names[(month - 1) % 12], &t[11..16])
}

fn saves(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let title = facts.here.as_ref().map_or(format!("Open {} first", facts.a_chat()), |h| format!("Save points: {}", last_name(&h.folder)));
    let mut all = vec![strong(title, theme.text, 12.0)];
    if facts.folder().is_none() { return menu(column(all), 340.0, theme); }
    if facts.saves.is_empty() { all.push(dim("None yet. This overlay button saves a copy of the whole project.", theme).gap(5.0)); }
    let list = facts.saves.iter().map(|s| {
        let mut left = text(when(s.local, facts.local_now), theme.text, 12.0);
        if !s.label.is_empty() { left = left.and(format!("  {}", s.label), theme.dim, 11.0); }
        let is_asked = state.asked == Some(Asked::Save(s.file.clone()));
        ends(left, small(if is_asked { "Sure? Click again" } else { "Put back" }, if is_asked { RED } else { BLUE }, A::PutBack(s.file.clone()))).gap(2.0)
    });
    all.push(column(vec![scroll("saves", column(list.collect()), 230.0)]).gap(5.0));
    all.push(wrapped("Putting one back saves how things are now first, so you can undo it. Keeps the last 8. Leaves out files over 100 MB and folders like node_modules.", theme.dim).gap(8.0));
    all.push(go("Make a save point", A::MakeSave));
    menu(column(all), 340.0, theme)
}

// ---- Sync and My PCs ----

fn sync_tabs(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let on_pcs = state.is_on_pcs && facts.caps.pcs;
    let mut tabs = vec![tab("Sync", !on_pcs, theme, A::SyncTab { is_pcs: false })];
    if facts.caps.pcs { tabs.push(tab("My PCs", on_pcs, theme, A::SyncTab { is_pcs: true })); }
    // Which version runs, and the way to send in ideas.
    let logo = clickable(icon(Icon::GitHub, theme.text), theme, "Send in an idea or report a problem on GitHub", A::OpenIssues).id("issues").pad(5.0, 3.0, 5.0, 3.0).margin(5.0, -3.0, -5.0, 2.0);
    ends(row(tabs), row(vec![dim(format!("Version {}", facts.version), theme).margin(0.0, 0.0, 0.0, 5.0), logo]))
}

fn sync(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let folder = facts.folder();
    if facts.caps.projects { if let Some(choice) = state.choice.as_ref().filter(|c| state.has_choice(folder, &c.url) && c.url == facts.link) { return parts(choice, theme); } }
    let app = facts.app.name();
    // Which of the two it is goes by the saved link, so the words stand still while a new one is typed.
    let is_home = !facts.caps.projects || is_home(MenuState::saved_link(facts));
    let mut all = vec![sync_tabs(state, facts, theme)];
    if facts.has_new { all.push(ends(strong("The latest version of the overlay is ready", theme.text, 12.0), small("Update", BLUE, A::Update)).gap(10.0)); }
    let is_auto = state.choices.is_auto_sync;
    all.push(ends(text("Auto sync", theme.text, 12.0), switch(is_auto, theme, A::AutoSync)).gap(11.0));
    all.push(wrapped(if is_auto { format!("Each time you open {app}, the latest version of the overlay is installed by itself.") } else { format!("Turn it on to get the latest version of the overlay by itself each time you open {app}.") }, theme.dim));
    all.push(line(theme).gap(11.0));
    all.push(strong(if is_home { "Sync the overlay".into() } else { format!("Sync from GitHub: {}", last_name(folder.unwrap_or_default())) }, theme.text, 12.0).gap(10.0));
    if facts.caps.projects { all.push(line_box((Slot::Link.name(), state.turn), "GitHub link", state.link(facts), 300, theme, told())); }
    if let (false, Some(out), Some(f)) = (is_home, &facts.left_out, folder) {
        let words = if out.is_empty() { "Takes everything".into() } else { format!("Leaves out: {}", out.join(", ")) };
        all.push(ends(dim(words, theme), small("Choose parts", BLUE, A::ChooseParts(f.into()))).gap(7.0));
    }
    let here = folder.map(String::from);
    let last = &state.synced;
    if last.folder == here {
        if !last.words.is_empty() { all.push(wrapped(&last.words, theme.text).gap(9.0)); }
        if !last.kept.is_empty() {
            let is_asked = state.asked == Some(Asked::TakeAll);
            let take = small(if is_asked { "Sure? Click again" } else { "Use GitHub's" }, if is_asked { RED } else { BLUE }, A::TakeAll(here.clone()));
            all.push(ends(text(format!("Not updated, yours is different ({})", last.kept.len()), theme.text, 12.0), take).gap(9.0));
            all.push(column(vec![scroll("kept", column(last.kept.iter().take(100).map(|at| dim(at, theme)).collect()), 110.0)]).gap(3.0));
        }
        if !last.unsafes.is_empty() { all.push(wrapped(format!("Left out for safety: {}", last.unsafes[..last.unsafes.len().min(5)].join(", ")), theme.dim).gap(6.0)); }
    }
    all.push(go("Sync now", A::SyncNow(here)));
    all.push(wrapped(
        if !facts.caps.projects { "Gets the latest version of the overlay." }
        else if is_home { "Gets the latest version of the overlay. To sync this chat's project instead, paste its GitHub link here." }
        else { "Lets you choose what to take, makes a save point first, and leaves files you changed alone. Public projects only. Empty the link to go back to the overlay." },
        theme.dim).gap(7.0));
    menu(column(all), 340.0, theme)
}

/// Shown before anything is taken from a project that is not the overlay's own.
fn parts(choice: &Choice, theme: &Theme) -> E {
    let repo = parse_link(&choice.url).unwrap_or_default();
    let mut all = vec![
        strong("This isn't the overlay's own project", theme.text, 13.0),
        wrapped(format!("The link goes to {}/{}. Choose what Sync may put in your folder \"{}\".", repo[0], repo[1], last_name(&choice.folder)), theme.text).gap(4.0),
    ];
    if choice.parts.iter().any(|p| p.is_new) { all.push(wrapped("It has something new since you last chose.", BLUE).gap(4.0)); }
    let mut list: Vec<E> = vec![];
    for (is_claude, title, words) in [
        (true, "Things Claude acts on", "These can make Claude run things on your PC, so skills, agents and commands start off. Only take them from people you trust."),
        (false, "The project's files", "Everything else in the project."),
    ] {
        let mine: Vec<&Part> = choice.parts.iter().filter(|p| p.is_for_claude() == is_claude).collect();
        if mine.is_empty() { continue; }
        list.push(strong(title, theme.text, 12.0).gap(if list.is_empty() { 0.0 } else { 12.0 }));
        list.push(wrapped(words, theme.dim).gap(1.0));
        list.extend(mine.into_iter().map(|p| part_row(p, theme)));
    }
    all.push(column(vec![scroll("parts", column(list), 330.0)]).gap(11.0));
    if !choice.is_known() { all.push(wrapped("GitHub doesn't show me what is in this project, so I can only ask about these. All its other files come along.", theme.dim).gap(9.0)); }
    all.push(wrapped("Never taken: Claude settings, hooks and .mcp.json. What you leave out stays as it is in your folder.", theme.dim).gap(9.0));
    all.push(go(if choice.can_sync() { "Sync what is on" } else { "Turn on at least one" }, A::TakeParts { folder: choice.folder.clone(), url: choice.url.clone() }));
    all.push(small("Cancel, get nothing", theme.dim, A::CancelParts).across(Align::Middle).gap(7.0));
    menu(column(all), 340.0, theme)
}

fn part_row(part: &Part, theme: &Theme) -> E {
    let mut head = text(part.name(), if part.is_taken { theme.text } else { theme.dim }, 12.0);
    if part.files > 0 { head = head.and(format!("  {} file{}", part.files, if part.files == 1 { "" } else { "s" }), theme.dim, 11.0); }
    if part.is_new { head = head.and("  New", BLUE, 11.0); }
    let some = |most: usize, between: &str, more: &str| part.names[..part.names.len().min(most)].join(between) + if part.names.len() > most { more } else { "" };
    let mut name = vec![head];
    if !part.names.is_empty() && (part.is_for_claude() || part.key.is_empty()) { name.push(dim(some(12, ", ", ", ..."), theme)); }
    let turn = A::TurnPart(part.key.clone());
    let tip = if part.files > 0 { some(30, "\n", "\n...") } else { String::new() };
    clickable(ends(column(name).down(Align::Middle), switch(part.is_taken, theme, turn.clone())), theme, &tip, turn).pad(7.0, 5.0, 7.0, 5.0).margin(-7.0, 2.0, -7.0, 0.0)
}

fn my_pcs(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let pcs = &facts.pcs;
    let on = pcs.is_tailscale_on;
    let code = state.code_box.as_deref().unwrap_or(&pcs.code);
    let is_asked = state.asked == Some(Asked::Code);
    let mut under = vec![];
    if !pcs.code.is_empty() { under.push(small("Copy", BLUE, A::CopyCode)); }
    under.push(small(if pcs.code.is_empty() { "Make a code" } else if is_asked { "Sure? The old one stops working" } else { "New code" }, if is_asked { RED } else { BLUE }, A::NewCode));
    let mut all = vec![
        sync_tabs(state, facts, theme),
        wrapped("See the chats and tokens from all your PCs in one list. They share chat and project names, tokens, status and limits, never what is in a chat, and only with each other.", theme.dim).gap(10.0),
        ends(text("Find them with Tailscale", theme.text, 12.0), switch(on, theme, A::Tailscale)).gap(11.0),
        wrapped(if !on { "For PCs on your own Tailscale. Nothing to fill in.".into() } else if pcs.found.is_empty() { "On, for PCs signed in to the same Tailscale account. None found yet.".into() } else { format!("Found: {}", pcs.found.join(", ")) }, theme.dim),
        line(theme).gap(11.0),
        text("Or connect them yourself", theme.text, 12.0).gap(9.0),
        wrapped("On the same home network, or your own VPN.", theme.dim),
        line_box((Slot::Code.name(), state.turn), "1. Code, the same one on all your PCs", code, 40, theme, told()),
        row(under).across(Align::End),
        line_box((Slot::Address.name(), state.turn), "2. The other PC's name or address, on one of them only", &state.address_box, 253, theme, told()),
        go("Connect", A::Connect),
    ];
    if !state.pc_words.is_empty() { all.push(wrapped(&state.pc_words, theme.text).gap(8.0)); }
    for pc in &pcs.all {
        let name = if pc.name.is_empty() { &pc.address } else { &pc.name };
        let words = text(format!("{name}{}", if pc.is_near { ", connected" } else { ", not reached now" }), if pc.is_near { theme.text } else { theme.dim }, 12.0);
        all.push(ends(words, small("remove", theme.dim, A::RemovePc(pc.id))).gap(7.0));
    }
    all.push(wrapped(format!("This PC is {}{}", pcs.name, if pcs.here.is_empty() { String::new() } else { format!(", {}", pcs.here) }), theme.dim).gap(9.0));
    menu(column(all), 340.0, theme)
}

// ---- The three dots: what shows in the title bar ----

fn settings(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let c = &state.choices;
    // Dragged off its button, it has its name at the top already.
    let mut all = if state.torn.contains(&Menu::Settings) { vec![] } else { vec![strong("Settings", theme.text, 12.0)] };
    all.push(dim("Show in the title bar", theme).gap(3.0));
    for (i, part) in PARTS.iter().filter(|p| facts.caps.has(p)).enumerate() {
        let is_shown = c.shows(part);
        let color = if is_shown { theme.text } else { theme.dim };
        let picture = match *part {
            "Sync" => icon(Icon::Arrows, color),
            "GalleryWalk" => icon(Icon::Frames, color),
            "Continue with New" => icon(Icon::Baton, color),
            "New project" => icon(Icon::Folder, color),
            "Progress report" => icon(Icon::Report, color),
            "Save point" => icon(Icon::Disk, color),
            "Logistics" => icon(Icon::Road, color),
            "Usage" => ring(35.0, if is_shown { BLUE } else { Color::rgb(0x808080) }, 14.0),
            _ => sign("\u{E710}", color, 12.0),
        };
        let name = row(vec![boxed(picture.across(Align::Start), Skin::default()).wide(24.0), text(*part, color, 12.0)]).down(Align::Middle);
        // The whole row can be clicked, and a line sets it apart from the next.
        let turn = A::TurnShown((*part).into());
        if i > 0 { all.push(line(theme)); }
        all.push(clickable(ends(name, switch(is_shown, theme, turn.clone())), theme, "", turn).pad(7.0, 6.0, 7.0, 6.0).margin(-7.0, 2.0, -7.0, 2.0));
    }
    all.push(line(theme));
    if facts.caps.keys { all.push(wrapped("Hidden ones still work with their keys.", theme.dim).gap(9.0)); }
    all.push(wrapped("Drag the buttons in the title bar to put them in any order.", theme.dim).gap(if facts.caps.keys { 3.0 } else { 9.0 }));
    if !c.order.is_empty() { all.push(small("Back to the first order", BLUE, A::FirstOrder).across(Align::Start).margin(-6.0, 2.0, 0.0, 0.0)); }
    if !c.hidden.is_empty() { all.push(go("Show all", A::ShowAll)); }
    all.push(line(theme).gap(11.0));
    let icons = column(vec![text("Icons only", theme.text, 12.0), dim("Point at a button to see its name", theme).gap(2.0)]);
    all.push(clickable(ends(icons, switch(c.is_icons, theme, A::IconsOnly)), theme, "", A::IconsOnly).pad(7.0, 6.0, 7.0, 6.0).margin(-7.0, 2.0, -7.0, 0.0));
    menu(column(all), 270.0, theme)
}

// ---- The person's own buttons, and keys ----

fn mine(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let c = &state.choices;
    // Only Claude has projects.
    let on_quiet = state.is_on_quiet && facts.caps.project;
    let on_keys = !on_quiet && facts.caps.keys && (state.is_on_keys || !facts.caps.own);
    let mut tabs = vec![];
    if facts.caps.own { tabs.push(tab("My overlay buttons", !on_keys && !on_quiet, theme, A::OwnTab { is_keys: false })); }
    if facts.caps.keys { tabs.push(tab("Keys", on_keys, theme, A::OwnTab { is_keys: true })); }
    // An extra that few need: the buttons type in a project's chat without any setup. So the tab is there only once it was asked for.
    if on_quiet { tabs.push(tab("Projects", true, theme, A::QuietTab)); }
    let mut all = vec![row(tabs)];
    if on_quiet { all.push(quiet(state, facts, theme)); return menu(column(all), 340.0, theme); }
    if on_keys { all.push(key_list(c, facts, theme)); return menu(column(all), 340.0, theme); }
    if let Some(e) = &state.editing { all.extend(edit(e, theme)); return menu(column(all), 340.0, theme); }

    let named = |icon: &str, name: &str| row(vec![sign(icon, theme.text, 14.0), text(name, theme.text, 12.0).margin(9.0, 0.0, 0.0, 0.0)]);
    let list = c.own.iter().enumerate().map(|(i, own)| {
        let mut right = vec![];
        if i > 0 { right.push(small("up", theme.dim, A::Up(i))); }
        right.push(small("change", BLUE, A::Change(i)));
        clickable(ends(named(&own.icon, &own.name), row(right)), theme, &own.text, A::PressOwn(i))
    });
    all.push(column(list.collect()).gap(8.0));
    all.push(dim(if c.own.is_empty() { "Prompts you use a lot, as an overlay button:" } else { "The first two also show in the title bar" }, theme).gap(5.0));
    if c.own.is_empty() {
        for (i, (name, icon, words)) in STARTERS.iter().enumerate() {
            all.push(column(vec![clickable(ends(named(icon, name), text("add", BLUE, 11.0)), theme, words, A::AddStarter(i))]).gap(2.0));
        }
    }
    if c.own.len() < MOST_OWN { all.push(go("Make an overlay button", A::MakeOwn)); }
    all.push(centered(facts.here.as_ref().map_or(if facts.caps.project { "Sends to the project on screen".into() } else { format!("Open {} to use them", facts.a_chat()) }, |h| format!("Sends to: {}", h.title)), theme));
    if facts.caps.project { all.push(row(vec![small("Send without typing (advanced)", theme.dim, A::QuietTab)]).margin(-7.0, 6.0, -7.0, 0.0)); }
    menu(column(all), 340.0, theme)
}

/// Sending to a project's main chat without typing in it.
fn quiet(state: &MenuState, facts: &Facts, theme: &Theme) -> E {
    let mut all = vec![
        strong("Send quietly to a project", theme.text, 12.0),
        wrapped("The overlay buttons reach the project's main chat without typing in it, also when it isn't on screen. Claude gets it as passed on by your overlay, not as your own message, and each send uses a bit more of your limit.", theme.dim).gap(3.0),
    ];
    if let Some(l) = &facts.linking {
        let step = |n: &str, words: &str| wrapped(format!("{n}. {words}"), theme.text).gap(10.0);
        let mark = |name: &str, is: bool| row(vec![sign(if is { "\u{E8FB}" } else { "\u{E739}" }, if is { GREEN } else { theme.dim }, 11.0), text(format!("{name}{}", if is { ", got it" } else { ", waiting for you to copy it" }), if is { theme.text } else { theme.dim }, 11.0).margin(7.0, 0.0, 0.0, 0.0)]).gap(4.0);
        all.push(strong(format!("Setting up: {}", l.name), theme.text, 12.0).gap(11.0));
        all.push(step("1", "Claude makes a scheduled task for it. Keep the project's main chat open for this."));
        all.push(if l.is_asked { dim("Asked. Wait until Claude says it's there.", theme).gap(4.0) } else { go("Ask Claude to make it", A::AskTask).gap(6.0) });
        all.push(step("2", "On Claude's page, open that task and press Edit. Press + at Trigger and pick API."));
        all.push(small("Open the page", BLUE, A::OpenTasks).across(Align::Start).margin(-6.0, 2.0, 0.0, 0.0));
        all.push(step("3", "Copy the Fire URL there. Then press Generate token and copy that. The overlay picks up both by itself."));
        all.push(mark("Fire URL", l.has_url));
        all.push(mark("Token", l.has_token));
        all.push(line_box((Slot::Fire.name(), state.fire_turn), "If it doesn't, paste them here", "", 2000, theme, told()));
        all.push(wrapped("Only while this is open, for 30 minutes at most, the overlay looks at what you copy, and takes only these two. Never paste the token in a chat.", theme.dim).gap(8.0));
        if !state.quiet_words.is_empty() { all.push(wrapped(&state.quiet_words, theme.text).gap(8.0)); }
        all.push(small("Cancel", theme.dim, A::StopLinking).across(Align::Middle).gap(7.0));
        return column(all).gap(8.0);
    }
    let list: Vec<E> = facts.linked.iter().map(|l| {
        let is_asked = state.asked == Some(Asked::Unlink(l.project.clone()));
        let right = row(vec![small("Send a test", BLUE, A::TryLink(l.project.clone())), small(if is_asked { "Sure? Click again" } else { "Remove" }, if is_asked { RED } else { theme.dim }, A::Unlink(l.project.clone()))]);
        ends(text(&l.name, theme.text, 12.0), right).gap(4.0)
    }).collect();
    if !list.is_empty() { all.push(line(theme).gap(11.0)); all.push(scroll("linked", column(list), 170.0).gap(5.0)); }
    if !state.quiet_words.is_empty() { all.push(wrapped(&state.quiet_words, theme.text).gap(8.0)); }
    all.push(go("Set up the project on screen", A::LinkProject));
    all.push(wrapped("You don't need this: without it, or when it fails, the buttons type in the chat.", theme.dim).gap(7.0));
    column(all).gap(8.0)
}

fn edit(e: &Editing, theme: &Theme) -> Vec<E> {
    let icons = GLYPHS.iter().map(|g| {
        let is_on = e.draft.icon == *g;
        let skin = Skin { back: if is_on { PICKED } else { theme.raised }, round: [7.0; 4], ..Skin::default() };
        boxed(sign(g, if is_on { Color::WHITE } else { theme.text }, 14.0), skin).pad(7.0, 6.0, 7.0, 6.0).margin(0.0, 0.0, 3.0, 3.0).on(A::OwnIcon((*g).into()))
    });
    let delete = if e.at.is_some() { small("Delete", RED, A::DeleteOwn) } else { row(vec![]) };
    vec![
        line_box(Slot::OwnName.name(), "Name", &e.draft.name, LONGEST_NAME, theme, told()),
        column(vec![dim("Icon", theme), wrap(icons.collect()).gap(4.0)]).gap(11.0),
        long_box(Slot::OwnText.name(), "Prompt it sends", &e.draft.text, LONGEST_TEXT, 110.0, theme, told()),
        text(if e.is_missing { "Give it a name and a prompt first" } else { "" }, RED, 11.0).gap(5.0),
        go("Save", A::SaveOwn).gap(6.0),
        ends(small("Back", theme.dim, A::BackOwn).across(Align::Start), delete).gap(6.0),
    ]
}

fn key_list(c: &Choices, facts: &Facts, theme: &Theme) -> E {
    let keyed = Keyed { turned: |id: Id, told| A::KeyTurned(id.1 as usize, told == KeyTold::Start), pressed: |id: Id, combo| A::KeyPressed(id.1 as usize, combo) };
    let mut all = vec![];
    for (i, action) in KEY_ORDER.iter().map(|i| (*i, &KEY_ACTIONS[*i])).filter(|(_, a)| facts.caps.has(a)) {
        let own = if (6..9).contains(&i) { c.own.get(i - 6) } else { None };
        let mut left = text(own.map_or(*action, |o| o.name.as_str()), theme.text, 12.0);
        let why = if c.keys.typing[i] { "types a sign on your keyboard" } else if c.keys.taken[i] { "used by another app" } else { "" };
        if !why.is_empty() { left = left.and(format!("\n{why}"), RED, 11.0); }
        all.push(ends(left.across(Align::Start), key_box(("key", i), &Keys::show(&c.keys.chosen[i]), theme, keyed)).gap(5.0));
    }
    all.push(wrapped(format!("Click one and press new keys, such as Ctrl+Alt+K. Backspace turns it off. They only work while {} is in front.", facts.app.name()), theme.dim).gap(9.0));
    column(all).gap(6.0)
}
