//! The part of the usage list where a chat or a project gets a max: a share of the limit, or a number of tokens.
use crate::{clock::Clock, el::*, lists::*, paint::*};
use overlay_model::{parse_tokens, short_tokens, tokens, App, Cap, Snapshot, Stop};

/// "max 25%", or that it is stopped. None without a max.
pub(crate) fn max_line(caps: &[Cap], stop: Option<&Stop>, is_one: impl Fn(&Cap) -> bool, theme: &Theme, clock: &Clock) -> Option<El<ListAction>> {
    if let Some(s) = stop { return Some(text(format!("stopped at its max of {}, until {}", s.short(), (clock.short)(s.until)), RED, 11.0)); }
    caps.iter().find(|c| is_one(c)).map(|c| text(if c.tokens > 0 { format!("max {}", c.short()) } else { format!("max {} of the limit", c.short()) }, theme.dim, 11.0))
}

const MAXES: &str = "\0maxes";

/// What can get a max now: the open chat and its project. The first is not a project, the second is.
pub(crate) fn targets(shot: &Snapshot) -> Vec<Cap> {
    let Some(c) = shot.open().filter(|c| c.pc.is_none()) else { return vec![] };
    let mut all = vec![Cap { is_project: false, id: c.id.clone(), name: c.title.clone(), max: 0, tokens: 0 }];
    if let (Some(id), Some(p)) = (&c.project_id, c.project.as_ref().filter(|p| !p.is_empty())) { all.push(Cap { is_project: true, id: id.clone(), name: p.clone(), max: 0, tokens: 0 }); }
    all
}

/// Under the list: how much of the limit the open chat and its project may use.
pub(crate) fn maxes(shot: &Snapshot, lists: &Lists, theme: &Theme, clock: &Clock) -> El<ListAction> {
    let dim = |words: String| text(words, theme.dim, 11.0);
    let limit = if shot.main_limit().is_some_and(|l| l.kind == "seven_day") { "weekly" } else { "5-hour" };
    let is_out = lists.unfolded.contains(MAXES);
    let arrow = Shape::Path { data: if is_out { "M0,0 L5,5 L10,0" } else { "M0,0 L5,5 L0,10" }.into(), color: theme.text, thick: 1.8, is_round: false };
    let count = match lists.caps.len() { 0 => "none set".into(), n => format!("{n} set") };
    // Large and in a box of its own, so nobody misses it.
    let head = ends(row(vec![shape(arrow, 11.0, 11.0).margin(0.0, 1.0, 10.0, 0.0), strong("Set a max", theme.text, 16.0)]), text(count, if lists.caps.is_empty() { theme.dim } else { BLUE }, 12.0));
    let head = boxed(head, Skin { back: theme.raised, over: Some(theme.line), down: Some(theme.line), round: [8.0; 4], pad: Edges::new(12.0, 7.0, 12.0, 8.0), ..Skin::default() })
        .margin(-7.0, 0.0, -7.0, 0.0).tip(if is_out { "Hide" } else { "Choose how much of your limit a chat or project may use" }).on(ListAction::Fold(MAXES.into()));
    let mut all = vec![head];
    if !is_out { return column(all); }
    let here = targets(shot);
    if here.is_empty() { all.push(dim("Open a chat to set a max for it".into()).gap(8.0)); }
    for cap in &here {
        let set = lists.caps.iter().find(|c| c.is_same(cap));
        let is_mine = |c: &&overlay_model::Chat| cap.is_for(c);
        let (used, spent) = (shot.share(shot.chats.iter().filter(is_mine), clock.now), shot.spent(shot.chats.iter().filter(is_mine), clock.now));
        let part = set.map_or(0.0, |s| s.part(used.unwrap_or(0.0), spent));
        let color = if part >= 1.0 { RED } else if part >= 0.8 { AMBER } else { theme.dim };
        let stop = lists.stops.iter().find(|s| s.is_project == cap.is_project && shot.open().is_some_and(|c| c.id == s.chat));
        let now = match (stop, used) { (Some(s), _) => format!("stopped until {}", (clock.short)(s.until)), (_, Some(u)) => format!("used ~{u:.0}%, {}", tokens(spent)), _ => String::new() };
        let what = if cap.is_project { "Its project: " } else { "This chat: " };
        all.push(ends(dim(what.into()).and(cap.name.as_str(), theme.text, 12.0), text(now, color, 11.0).margin(8.0, 0.0, 0.0, 0.0)).gap(12.0));

        let n = cap.is_project as u32;
        let slid = lists.sliding.filter(|s| s.0 == cap.is_project).map(|s| s.1);
        let value = slid.unwrap_or(set.map_or(0, |s| s.max));
        // While it is dragged it already tells what letting go would do.
        let stops_now = slid.is_some_and(|v| v > 0 && used.is_some_and(|u| u >= v as f64));
        let words = if value > 0 { format!("{value}%") } else if slid.is_none() && set.is_some() { "in tokens".into() } else { "No max".into() };
        let words = strong(words, if stops_now { RED } else if value > 0 { theme.text } else { theme.dim }, 13.0).right().wide(62.0);
        let bar = slider(("max slider", n as usize), value, used.map(|u| u as f32), theme, |id, v| ListAction::Slide(id.1 == 1, v), |id, v| ListAction::SlideTo(id.1 == 1, v)).quick_tip(format!("Drag it: percent of your whole {limit} limit. The small line is what is used now"));
        all.push(ends(bar, words).gap(5.0));
        if stops_now { all.push(text("It has used that much already: it stops as soon as you let go", RED, 11.0).gap(2.0)); }

        let draft: Option<&String> = lists.typed.get(&(cap.is_project, cap.id.clone()));
        let kept = set.filter(|s| s.tokens > 0).map(|s| short_tokens(s.tokens));
        let shown = draft.cloned().or(kept.clone()).unwrap_or_default();
        let mut field = field(("max tokens", n as usize), &shown, theme, Told::new(|id, words| ListAction::TypeTokens(id.1 == 1, words))).wide(96.0);
        if let Kind::Field(f) = &mut field.kind { f.hint = "such as 500k"; f.most = 14; f.enter = Some(ListAction::SetTokens(cap.is_project)); }
        let mut line = vec![text("or tokens", theme.dim, 12.0).margin(0.0, 0.0, 8.0, 0.0), field];
        if draft.is_some_and(|d| Some(d) != kept.as_ref() && !d.trim().is_empty()) {
            line.push(chip("Set", true, theme, ListAction::SetTokens(cap.is_project)).margin(8.0, 0.0, 0.0, 0.0).down(Align::Middle));
        } else if kept.is_some() { line.push(small("remove", BLUE, ListAction::SetMax(cap.clone())).margin(4.0, 0.0, 0.0, 0.0)); }
        all.push(row(line).gap(5.0));
        if let Some(d) = draft.filter(|d| !d.trim().is_empty()) {
            match parse_tokens(d) {
                None => all.push(text("Write it like 500k, 1.5M or 250000", AMBER, 11.0).gap(3.0)),
                Some(t) if t <= spent && kept.as_ref() != Some(d) => all.push(text("It has used that much already: it stops as soon as you set it", RED, 11.0).gap(3.0)),
                _ => {}
            }
        }
    }
    let others: Vec<_> = lists.caps.iter().filter(|c| !here.iter().any(|h| h.is_same(c))).collect();
    if !others.is_empty() { all.push(dim("Others".into()).gap(12.0)); }
    for c in others {
        let off = small("remove", BLUE, ListAction::SetMax(Cap { max: 0, tokens: 0, ..c.clone() }));
        all.push(ends(text(c.name.as_str(), theme.text, 12.0).and(format!("  {}, max {}", if c.is_project { "project" } else { "chat" }, c.short()), theme.dim, 11.0), off));
    }
    if shot.open().is_some_and(|c| c.pc.is_none() && !c.can_stop) && !lists.caps.is_empty() {
        all.push(wrapped(if shot.app == App::Claude { "This chat can't be stopped yet: it needs the newer mod, and to be opened again after that." } else { "Antigravity's chats can't be stopped yet: the overlay's plugin is not installed there." }, AMBER).gap(10.0));
    }
    let then = if shot.app == App::Claude { "goes on by itself after the reset" } else { "can go on after the reset" };
    all.push(wrapped(format!("Percent of your whole {limit} limit, or tokens since it last reset. At its max a chat is stopped, and {then}. The percent of each chat is an estimate, so it can stop a little early or late."), theme.dim).gap(10.0));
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
