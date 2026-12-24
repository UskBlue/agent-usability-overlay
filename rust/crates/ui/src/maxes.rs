//! The part of the usage list where a chat or a project gets a max.
use crate::{clock::Clock, el::*, lists::*, paint::*};
use overlay_model::{App, Cap, Snapshot, Stop};

/// "max 25%", or that it is stopped. None without a max.
pub(crate) fn max_line(caps: &[Cap], stop: Option<&Stop>, is_one: impl Fn(&Cap) -> bool, theme: &Theme, clock: &Clock) -> Option<El<ListAction>> {
    if let Some(s) = stop { return Some(text(format!("stopped at its max of {}%, until {}", s.max, (clock.short)(s.until)), RED, 11.0)); }
    caps.iter().find(|c| is_one(c)).map(|c| text(format!("max {}% of the limit", c.max), theme.dim, 11.0))
}

const MAXES: &str = "\0maxes";
/// The chips, and two small ones that go up and down by 5. There is no field to type in: a number half typed would stop a chat at once.
fn chips(cap: Cap, theme: &Theme) -> El<ListAction> {
    let (now, to) = (cap.max, |max: u8| ListAction::SetMax(Cap { max, ..cap.clone() }));
    let mut all: Vec<_> = [0u8, 10, 25, 50, 75].map(|n| chip(&if n == 0 { "No max".into() } else { format!("{n}%") }, now == n, theme, to(n))).into();
    if now > 0 {
        if ![10, 25, 50, 75].contains(&now) { all.push(chip(&format!("{now}%"), true, theme, to(now))); }
        if now > 5 { all.push(chip("-5", false, theme, to(((now - 1) / 5 * 5).max(5))).quick_tip("5 less")); }
        if now < 100 { all.push(chip("+5", false, theme, to((now / 5 * 5 + 5).min(100))).quick_tip("5 more")); }
    }
    wrap(all).margin(0.0, 4.0, 0.0, -6.0)
}

/// Under the list: how much of the limit the open chat and its project may use.
pub(crate) fn maxes(shot: &Snapshot, lists: &Lists, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let dim = |words: String| text(words, theme.dim, 11.0);
    let limit = if shot.main_limit().is_some_and(|l| l.kind == "seven_day") { "weekly" } else { "5-hour" };
    let is_out = lists.unfolded.contains(MAXES);
    let arrow = Shape::Path { data: if is_out { "M0,0 L4,4 L8,0" } else { "M0,0 L4,4 L0,8" }.into(), color: theme.dim, thick: 1.4, is_round: false };
    let count = match lists.caps.len() { 0 => "none set".into(), n => format!("{n} set") };
    let head = row(vec![shape(arrow, 9.0, 9.0).margin(1.0, 2.0, 7.0, 0.0), strong("Set a max", theme.text, 12.0).and(format!("  {count}"), theme.dim, 11.0)]);
    let mut all = vec![clickable(head, theme, if is_out { "Hide" } else { "Choose how much of your limit a chat or project may use" }, ListAction::Fold(MAXES.into()))];
    if !is_out { return column(all); }
    let mut here = vec![];
    let open = shot.open().filter(|c| c.pc.is_none());
    if let Some(c) = open {
        here.push((Cap { is_project: false, id: c.id.clone(), name: c.title.clone(), max: 0 }, "This chat"));
        if let (Some(id), Some(p)) = (&c.project_id, c.project.as_ref().filter(|p| !p.is_empty())) { here.push((Cap { is_project: true, id: id.clone(), name: p.clone(), max: 0 }, "Its project")); }
    } else { all.push(dim("Open a chat to set a max for it".into()).gap(4.0)); }
    let set = |cap: &Cap| lists.caps.iter().find(|c| c.is_project == cap.is_project && c.id == cap.id).map_or(0, |c| c.max);
    for (cap, what) in &here {
        let (used, max) = (shot.share(shot.chats.iter().filter(|c| cap.is_for(c)), clock.now), set(cap));
        let color = match used { Some(u) if max > 0 && u >= max as f64 => RED, Some(u) if max > 0 && u >= max as f64 * 0.8 => AMBER, _ => theme.dim };
        let stop = lists.stops.iter().find(|s| s.is_project == cap.is_project && open.is_some_and(|c| c.id == s.chat));
        let used = match (stop, used) { (Some(s), _) => format!("stopped until {}", (clock.short)(s.until)), (_, Some(u)) => format!("used ~{u:.0}%"), _ => String::new() };
        all.push(ends(dim(format!("{what}: ")).and(cap.name.as_str(), theme.text, 12.0), text(used, color, 11.0).margin(8.0, 0.0, 0.0, 0.0)).gap(9.0));
        all.push(chips(Cap { max, ..cap.clone() }, theme));
    }
    let others: Vec<_> = lists.caps.iter().filter(|c| !here.iter().any(|h| h.0.is_project == c.is_project && h.0.id == c.id)).collect();
    if !others.is_empty() { all.push(dim("Others".into()).gap(9.0)); }
    for c in others {
        let off = small("remove", BLUE, ListAction::SetMax(Cap { max: 0, ..c.clone() }));
        all.push(ends(text(c.name.as_str(), theme.text, 12.0).and(format!("  {}, max {}%", if c.is_project { "project" } else { "chat" }, c.max), theme.dim, 11.0), off));
    }
    if open.is_some_and(|c| !c.can_stop) && !lists.caps.is_empty() {
        all.push(wrapped(if shot.app == App::Claude { "This chat can't be stopped yet: it needs the newer mod, and to be opened again after that." } else { "Antigravity's chats can't be stopped yet: the overlay's plugin is not installed there." }, AMBER).gap(8.0));
    }
    let then = if shot.app == App::Claude { "goes on by itself after the reset" } else { "can go on after the reset" };
    all.push(wrapped(format!("Percent of your whole {limit} limit. At its max a chat is stopped, and {then}. The use of each chat is an estimate, so it can stop a little early or late."), theme.dim).gap(8.0));
    column(all)
}

/// A list that hangs under its button has a small handle: dragged by that, or by any place that does nothing, it stays open. Then it has a name and a cross.
pub(crate) fn panel(mut all: Vec<El<ListAction>>, name: &str, is_torn: bool, theme: &Theme) -> El<ListAction> {
    if is_torn {
        let cross = shape(Shape::Path { data: "M0,0 L8,8 M8,0 L0,8".into(), color: theme.dim, thick: 1.4, is_round: false }, 8.0, 8.0);
        let cross = boxed(cross, Skin { over: Some(theme.raised), down: Some(theme.line), round: [6.0; 4], pad: Edges::all(6.0), ..Skin::default() }).margin(0.0, -4.0, -5.0, -2.0).tip("Close").on(ListAction::PutAway);
        all.insert(0, ends(strong(name, theme.dim, 11.0), cross).margin(0.0, 0.0, 0.0, 7.0));
    } else { all.insert(0, boxed(room(0.0), Skin { back: theme.line, round: [1.5; 4], ..Skin::default() }).wide(34.0).high(3.0).across(Align::Middle).margin(0.0, -7.0, 0.0, 4.0)); }
    menu(column(all), 420.0, theme)
}
