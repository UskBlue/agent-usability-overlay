//! The usage list and the Logistics list.
use crate::{bar::percent_text, clock::Clock, el::*, maxes::*, paint::*};
use overlay_model::{parse_tokens, time::{span, DAY, MINUTE}, tokens, App, Cap, Chat, FileUse, FullAt, Limit, LimitsNeed, Project, Snapshot, Stop};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum ListAction {
    /// The app's own id of the chat. It comes from a file: check it before it goes into a link.
    OpenChat(String),
    /// A project's key: folds it out or in.
    Fold(String),
    /// Show a file in its folder, never open it: a file a chat made may be a program.
    Reveal(String),
    MoreShared, MoreFiles,
    /// The knob of a max is dragged there, for the open chat or its project; and is let go.
    Slide(bool, u8), SlideTo(bool, u8),
    /// A max in tokens is typed, and is set.
    TypeTokens(bool, String), SetTokens(bool),
    /// The most a chat or project may use. One without an amount takes it off.
    SetMax(Cap),
    /// Puts the overlay's plugin in Antigravity, or takes it away.
    SetPlugin(bool),
    /// Closes a list that was dragged off its button.
    PutAway,
}

/// What the person has folded out. Lives as long as the overlay.
#[derive(Debug, Clone, Default)]
pub struct Lists { pub unfolded: HashSet<String>, /** Rows more than at first. */ more_shared: usize, more_files: usize, pub caps: Vec<Cap>, pub stops: Vec<Stop>, pub(crate) sliding: Option<(bool, u8)>, /** By whether it is a project, and its id. */ pub(crate) typed: HashMap<(bool, String), String>, /** Dragged off their buttons. */ pub is_usage_torn: bool, pub is_logistics_torn: bool, /** Why the plugin could not be changed. */ pub plugin_words: String }
impl Lists {
    /// Before the Logistics menu opens: it starts short.
    pub fn opened(&mut self) { self.more_shared = 0; self.more_files = 0; }
    /// Before the Usage menu opens: what was only half set is forgotten.
    pub fn usage_opened(&mut self) { self.sliding = None; self.typed.clear(); }
    /// Does what concerns only the lists, and hands back what the app must do.
    pub fn act(&mut self, action: ListAction, shot: &Snapshot) -> Option<ListAction> {
        let turn = |more: &mut usize, first: usize, step: usize, all: usize| *more = if first + *more >= all { 0 } else { (*more + step).min(all - first) };
        match action {
            ListAction::Fold(key) => { if !self.unfolded.remove(&key) { self.unfolded.insert(key); } None }
            ListAction::MoreShared => { turn(&mut self.more_shared, SHARED.0, SHARED.1, shot.files.iter().filter(|f| f.chats.len() > 1).count()); None }
            ListAction::MoreFiles => { turn(&mut self.more_files, FILES.0, FILES.1, shot.files.len()); None }
            ListAction::Slide(is_project, to) => { self.sliding = Some((is_project, to)); None }
            ListAction::SlideTo(is_project, max) => {
                self.sliding = None;
                let cap = targets(shot).into_iter().find(|c| c.is_project == is_project)?;
                // Taken and let go in its place, it changes nothing: also not a max in tokens.
                if self.caps.iter().find(|c| c.is_same(&cap)).map_or(0, |c| c.max) == max { return None; }
                self.typed.remove(&(is_project, cap.id.clone()));
                Some(ListAction::SetMax(Cap { max, ..cap }))
            }
            ListAction::TypeTokens(is_project, words) => { if let Some(c) = targets(shot).into_iter().find(|c| c.is_project == is_project) { self.typed.insert((is_project, c.id), words); } None }
            ListAction::SetTokens(is_project) => {
                let cap = targets(shot).into_iter().find(|c| c.is_project == is_project)?;
                let key = (is_project, cap.id.clone());
                let words = self.typed.get(&key)?.clone();
                // Emptied, and then Enter: a max in tokens is taken off.
                if words.trim().is_empty() { self.typed.remove(&key); return self.caps.iter().any(|c| c.is_same(&cap) && c.tokens > 0).then_some(ListAction::SetMax(cap)); }
                let tokens = parse_tokens(&words)?;
                self.typed.remove(&key);
                Some(ListAction::SetMax(Cap { tokens, ..cap }))
            }
            other => Some(other),
        }
    }
}
/// Rows at first, and how many more each time.
const SHARED: (usize, usize) = (4, 8);
const FILES: (usize, usize) = (8, 20);
/// The usage list keeps its place, also when it was closed in between: give this to `View::open_keeping`.
pub const USAGE_LIST: Id = Id("usage list", 0);

// ---- Usage ----

fn limit_cell(l: &Limit, shot: &Snapshot, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let name = match l.kind.as_str() { "five_hour" => "5-hour", "seven_day" => "Weekly", "spend_limit" => "Spend", other => other };
    let left = l.resets_at.map(|r| r - clock.now);
    let is_over = left.is_some_and(|n| n <= 0);
    let percent = if is_over { 0.0 } else { l.percent.round_ties_even().clamp(0.0, 100.0) as f32 };
    let note = if is_over { "has reset".into() } else { left.map_or(String::new(), |n| format!("resets in {}", span(n))) };
    let part = |percent: f32, e: El<ListAction>| El::new(Kind::Shares(vec![(percent, e), (100.0 - percent, room(0.0))]));
    let round = |back, grows| boxed(room(0.0), Skin { back, round: [2.5; 4], grows, ..Skin::default() }).high(5.0);
    let mut bar = vec![round(theme.line, false), part(percent, round(if percent >= 90.0 { RED } else if percent >= 70.0 { AMBER } else { GREEN }, true))];
    let (mut second, mut color) = (String::new(), theme.dim);
    if let (true, false, Some(left)) = (l.kind == "seven_day", is_over, left) {
        // The mark: where the week would stand if it were used evenly.
        let even = (100.0 * (1.0 - left as f32 / (7 * DAY) as f32)).clamp(0.0, 100.0);
        // In steps too small to see, or the list would be drawn anew all the time.
        bar.push(part((even * 10.0).round() / 10.0, boxed(room(0.0), Skin { back: theme.text, ..Skin::default() }).wide(2.0).across(Align::End)));
        second = format!("even pace is {}%", even.round_ties_even());
        if percent > even + 5.0 { color = AMBER; }
    }
    if l.kind == "five_hour" && !is_over {
        match shot.full_at {
            FullAt::Unknown => {}
            FullAt::Lasts => second = "you'll make it to the reset".into(),
            FullAt::At(at) => { second = if at <= clock.now { "about to run out".into() } else { format!("full around {}", (clock.short)(at)) }; color = AMBER; }
        }
    }
    let mut all = vec![ends(text(name, theme.text, 12.0), strong(format!("{percent}%"), theme.text, 12.0)), layers(bar).high(11.0).gap(1.0), text(note, theme.dim, 11.0)];
    if !second.is_empty() { all.push(text(second, color, 11.0)); }
    column(all)
}

/// The figures of a row, lined up from the right edge.
fn columns<A>(row: &mut Vec<El<A>>, from_right: [El<A>; 4]) { for c in from_right { row.push(c.wide(48.0).right().across(Align::End)); } }
fn figures<A>(theme: &Theme, total: i64, day: i64, window: i64, percent: Option<i32>) -> [El<A>; 4] {
    [text(tokens(total), theme.dim, 12.0), text(tokens(day), theme.dim, 12.0), text(tokens(window), theme.text, 12.0), strong(percent_text(percent), theme.text, 12.0)]
}
fn lit_row(child: El<ListAction>, theme: &Theme) -> El<ListAction> { boxed(child, Skin { over: Some(theme.raised), down: Some(theme.line), round: [6.0; 4], pad: Edges::new(7.0, 4.0, 7.0, 4.0), ..Skin::default() }) }

fn chat_row(c: &Chat, theme: &Theme, lists: &Lists, clock: &Clock) -> El<ListAction> {
    let color = Color::hex(&c.color);
    let mut row = vec![ring(c.percent.unwrap_or(0) as f32, color, 14.0)];
    columns(&mut row, figures(theme, c.total_tokens, c.tokens, c.window_tokens, c.percent));
    row.push(if c.is_open { strong(c.title.as_str(), color, 12.0) } else { text(c.title.as_str(), color, 12.0) }.margin(8.0, 0.0, 0.0, 0.0));
    let mut all = vec![El::new(Kind::Dock(row))];
    for l in &c.doing { all.push(text(l.as_str(), if c.is_waiting { AMBER } else { theme.dim }, 11.0).margin(22.0, 1.0, 0.0, 0.0)); }
    let stop = lists.stops.iter().find(|s| s.chat == c.id && c.pc.is_none() && !s.is_project);
    if let Some(l) = max_line(&lists.caps, stop, |m| !m.is_project && m.is_for(c), theme, clock) { all.push(l.margin(22.0, 1.0, 0.0, 0.0)); }
    let mut e = lit_row(column(all), theme);
    if c.app_id.is_none() { if let Kind::Box(s, _) = &mut e.kind { s.over = None; } }
    let e = e.margin(9.0, 0.0, -7.0, 0.0);
    match &c.app_id { Some(id) => e.tip("Open this chat").on(ListAction::OpenChat(id.clone())), None => e }
}

/// A project's own figures, and under it, once clicked, its chats.
fn project_row(p: &Project, theme: &Theme, lists: &Lists, clock: &Clock) -> El<ListAction> {
    let is_out = lists.unfolded.contains(&p.key);
    let arrow = Shape::Path { data: if is_out { "M0,0 L4,4 L8,0" } else { "M0,0 L4,4 L0,8" }.into(), color: theme.dim, thick: 1.4, is_round: false };
    let mut row = vec![shape(arrow, 9.0, 9.0).margin(1.0, if is_out { 4.0 } else { 2.0 }, 4.0, 0.0)];
    columns(&mut row, figures(theme, p.total_tokens(), p.tokens(), p.window_tokens(), p.percent));
    let n = p.chats.len();
    let count = text(if n == 1 { "1 chat".into() } else { format!("{n} chats") }, theme.dim, 11.0).margin(7.0, 1.0, 0.0, 0.0);
    // The name gives way when both do not fit.
    row.push(ends(strong(p.name.as_str(), theme.text, 12.0), count).across(Align::Start));
    let mut all = vec![El::new(Kind::Dock(row))];
    let (waiting, busy) = (p.waiting(), p.busy());
    if !is_out && waiting + busy > 0 {
        let says = [(waiting, "waiting for you"), (busy, "working")].iter().filter(|s| s.0 > 0).map(|s| format!("{} {}", s.0, s.1)).collect::<Vec<_>>().join(", ");
        all.push(text(says, if waiting > 0 { AMBER } else { theme.dim }, 11.0).margin(14.0, 1.0, 0.0, 0.0));
    }
    let stop = lists.stops.iter().find(|s| s.is_project && p.chats.iter().any(|c| c.id == s.chat && c.pc.is_none()));
    if let Some(l) = max_line(&lists.caps, stop, |m| m.is_project && p.chats.iter().any(|c| m.is_for(c)), theme, clock) { all.push(l.margin(14.0, 1.0, 0.0, 0.0)); }
    let stopped = p.chats.iter().filter(|c| c.pc.is_none() && lists.stops.iter().any(|s| s.chat == c.id && !s.is_project)).count();
    if !is_out && stopped > 0 { all.push(text(format!("{stopped} stopped at its max"), RED, 11.0).margin(14.0, 1.0, 0.0, 0.0)); }
    let e = lit_row(column(all), theme).margin(-7.0, 0.0, -7.0, 0.0).tip(if is_out { "Hide its chats" } else { "Show its chats" }).on(ListAction::Fold(p.key.clone()));
    if !is_out { return e; }
    let mut both = vec![e];
    both.extend(p.chats.iter().map(|c| chat_row(c, theme, lists, clock)));
    column(both).margin(0.0, 0.0, 0.0, 4.0)
}

/// Why Antigravity has no limits to show, and what to do about it.
fn no_limits(need: LimitsNeed) -> &'static str {
    match need {
        LimitsNeed::Wait => "Asking Antigravity for your limits...",
        LimitsNeed::Program => "To see your limits here, install Google's Antigravity CLI and sign in there once. The overlay asks it with Google's own command, agy usage.",
        LimitsNeed::Answer => "Google's command for your limits gave no answer. Open a terminal and type agy to sign in, or agy update if it is an old version.",
        LimitsNeed::None => "Antigravity gave no limits for this account.",
    }
}

/// The menu under the usage button.
pub fn usage(shot: &Snapshot, lists: &Lists, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let is_claude = shot.app == App::Claude;
    let dim = |words: String| text(words, theme.dim, 11.0);
    let mut all = vec![];
    if !is_claude { all.push(strong("Antigravity", theme.text, 13.0).margin(0.0, 0.0, 0.0, 4.0)); }
    let trouble = (!lists.plugin_words.is_empty()).then(|| wrapped(lists.plugin_words.as_str(), AMBER).gap(8.0));
    if shot.needs_plugin && !shot.is_reading {
        all.push(wrapped("To show your chats here, the overlay adds a small plugin to Antigravity. It tells the overlay which chats you use and where they are saved on this PC. Your limits come from Google's own command for them. The overlay sends your chats nowhere. The overlay then also starts with Antigravity.", theme.dim));
        all.push(go("Connect Antigravity", ListAction::SetPlugin(true)));
        all.extend(trouble);
        return panel(all, "Usage", lists.is_usage_torn, theme);
    }
    if shot.limits.is_empty() { all.push(if is_claude { dim("Limits show once a Code chat has replied".into()) } else { wrapped(no_limits(shot.limits_need), theme.dim) }); }
    else {
        // Claude has two; another app may have one for each kind of model.
        for (n, two) in shot.limits.chunks(2).take(if is_claude { 1 } else { 4 }).enumerate() {
            let mut cells: Vec<_> = two.iter().enumerate().map(|(i, l)| (1.0, limit_cell(l, shot, theme, clock).margin(if i == 0 { 0.0 } else { 9.0 }, 0.0, if i == 0 { 9.0 } else { 0.0 }, 0.0))).collect();
            if n > 0 && cells.len() == 1 { cells.push((1.0, room(0.0))); }
            all.push(El::new(Kind::Shares(cells)).gap(if n == 0 { 0.0 } else { 8.0 }));
        }
        let age = clock.now - shot.limits_at;
        if age > 10 * MINUTE { all.push(dim(format!("Limits read {} ago", span(age)))); }
    }
    all.push(line(theme).margin(0.0, 10.0, 0.0, 8.0));
    let mut head = vec![];
    if !shot.chats.is_empty() { columns(&mut head, ["Total", "24h", "5h", "5h limit"].map(|w| dim(w.into()))); }
    head.push(dim(if shot.is_reading { "Reading your chats..." } else if !shot.chats.is_empty() { "Projects, tokens" } else if is_claude { "No Code chats in the last 24h" } else { "No chats yet. They show here from your next message" }.into()));
    all.push(El::new(Kind::Dock(head)).margin(0.0, 0.0, 0.0, 3.0));
    let mut pc: Option<String> = None;
    let mut list = vec![];
    for p in shot.projects() {
        if p.pc != pc {
            pc.clone_from(&p.pc);
            let name = pc.clone().unwrap_or_default();
            let ago = shot.pcs.get(&name).map_or(0, |at| clock.now - at);
            let seen = if ago < 2 * MINUTE { String::new() } else { format!(", seen {} ago", span(ago)) };
            let old = if shot.old_pcs.contains(&name) { ", old version, counts too low" } else { "" };
            list.push(dim(format!("{name}{seen}{old}")).margin(0.0, 7.0, 0.0, 2.0));
        }
        list.push(project_row(&p, theme, lists, clock));
    }
    // With very many chats the panel would go off the screen.
    all.push(scroll(USAGE_LIST, column(list), 460.0));
    if !shot.is_reading && !shot.limits.is_empty() { all.push(line(theme).margin(0.0, 9.0, 0.0, 5.0)); all.push(maxes(shot, lists, theme, clock)); }
    if !shot.chats.is_empty() && !shot.is_reading {
        // Claude's own usage page counts these too, so its total for a project is higher.
        all.push(wrapped(if is_claude { "Code chats from the last 24h. Cloud chats are not included." } else { "Chats from the last 24h on this PC, used since you connected Antigravity." }, theme.dim).gap(8.0));
    }
    if !is_claude && !shot.is_reading {
        if shot.chats.is_empty() { all.push(wrapped("Nothing after a message? Close Antigravity and open it again.", theme.dim).gap(4.0)); }
        all.push(row(vec![small("Disconnect Antigravity", BLUE, ListAction::SetPlugin(false))]).gap(6.0));
        all.extend(trouble);
    }
    panel(all, "Usage", lists.is_usage_torn, theme)
}

// ---- Logistics ----

/// The last part of a path, and the folder it is in. Files can come from either system.
fn parts(path: &str) -> (&str, &str) { let mut it = path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']); (it.next().unwrap_or(""), it.next().unwrap_or("")) }
fn chats_of<'a>(f: &FileUse, shot: &'a Snapshot) -> Vec<&'a Chat> { f.chats.iter().filter_map(|id| shot.chats.iter().chain(&shot.known).find(|c| c.id == *id)).collect() }
fn color_of(c: Option<&&Chat>) -> Color { c.map_or(Color::rgb(0x8A8A8A), |c| Color::hex(&c.color)) }

fn file_row(f: &FileUse, shot: &Snapshot, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let (name, folder) = parts(&f.path);
    let chats = chats_of(f, shot);
    let when = text(format!("{}{} ago", if f.is_made { "made " } else { "changed " }, span(clock.now - f.at)), theme.dim, 11.0).margin(10.0, 0.0, 0.0, 0.0).across(Align::End);
    let row = El::new(Kind::Dock(vec![when, shape(Shape::Disc { color: color_of(chats.first()) }, 7.0, 7.0), text(name, theme.text, 12.0).and(format!("  in {folder}"), theme.dim, 11.0).margin(9.0, 0.0, 0.0, 0.0)]));
    let titles = chats.iter().map(|c| c.title.as_str()).collect::<Vec<_>>().join(", ");
    clickable(row, theme, &format!("{}\n{titles}\nClick to show it in its folder", f.path), ListAction::Reveal(f.path.clone()))
}

fn shared_row(f: &FileUse, shot: &Snapshot, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let chats = chats_of(f, shot);
    let n = chats.len().clamp(1, 4);
    let names = column(chats.iter().take(4).map(|c| text(c.title.as_str(), Color::hex(&c.color), 12.0).high(18.0)).collect()).down(Align::Middle);
    let mut lines = format!("M10,9 V{} M10,{} H22", 9 + 18 * (n - 1), 9 * n);
    for i in 0..n { lines += &format!(" M4,{} H10", 9 + 18 * i); }
    let link = shape(Shape::Path { data: lines.into(), color: RED, thick: 1.6, is_round: false }, 26.0, 18.0 * n as f32);
    let name = boxed(strong(parts(&f.path).0, theme.text, 12.0), Skin { back: RED.with(0.22), round: [5.0; 4], pad: Edges::new(8.0, 3.0, 8.0, 4.0), ..Skin::default() }).across(Align::Start).down(Align::Middle);
    let row = El::new(Kind::Shares(vec![(1.0, names), (-26.0, link), (1.1, name)]));
    clickable(row, theme, &format!("{}\nLast changed {} ago. Click to show it in its folder", f.path, span(clock.now - f.at)), ListAction::Reveal(f.path.clone()))
}

/// Some rows, and a line under them that adds more in place, so the list does not jump.
fn growing(id: Id, rows: Vec<El<ListAction>>, first: usize, more: usize, heights: (f32, f32), theme: &Theme, action: ListAction) -> El<ListAction> {
    let all = rows.len();
    let n = (first + more).min(all);
    let list = scroll(id, column(rows.into_iter().take(n).collect()), if more > 0 { heights.1 } else { heights.0 });
    if all <= first { return list; }
    let words = if n == all { "Show less".into() } else { format!("Show more ({})", all - n) };
    column(vec![list, column(vec![clickable(text(words, BLUE, 12.0).across(Align::Middle), theme, "", action)]).gap(3.0)])
}

/// The menu under the Logistics button.
pub fn logistics(shot: &Snapshot, lists: &Lists, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let shared: Vec<_> = shot.files.iter().filter(|f| f.chats.len() > 1).collect();
    let mut all = vec![strong("Same file, two chats", theme.text, 12.0)];
    if shared.is_empty() { all.push(text("No file was changed by more than one chat in the last 24h", theme.dim, 11.0).gap(3.0)); }
    else { all.push(column(vec![growing("shared files".into(), shared.iter().map(|f| shared_row(f, shot, theme, clock)).collect(), SHARED.0, lists.more_shared, (260.0, 300.0), theme, ListAction::MoreShared)]).gap(4.0)); }
    all.push(line(theme).margin(0.0, 10.0, 0.0, 9.0));
    let n = shot.files.len();
    all.push(strong(if n == 0 { "All files made or changed, last 24h".into() } else { format!("All files made or changed, last 24h ({n})") }, theme.text, 12.0));
    if n == 0 { all.push(text("None yet", theme.dim, 11.0).gap(3.0)); }
    else { all.push(column(vec![growing("all files".into(), shot.files.iter().map(|f| file_row(f, shot, theme, clock)).collect(), FILES.0, lists.more_files, (250.0, 460.0), theme, ListAction::MoreFiles)]).gap(4.0)); }
    all.push(text("This PC only. Files made by a command can be missing.", theme.dim, 11.0).gap(8.0));
    panel(all, "Logistics", lists.is_logistics_torn, theme)
}
