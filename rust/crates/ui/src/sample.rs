//! Made-up chats in every state, for a look at all of them at once: the same as `ClaudeUsage.exe --sample`.
use crate::*;
use overlay_model::{time::{Ms, DAY, HOUR, MINUTE}, *};

pub fn shot(now: Ms) -> Snapshot {
    let chat = |id: &str, project: &str, title: &str, color: &str, percent: i32, window: i64, day: i64, total: i64, doing: &str| Chat {
        id: id.into(), app_id: Some("x".into()), project: Some(project.into()), title: title.into(), color: color.into(), percent: Some(percent), window_tokens: window, tokens: day, total_tokens: total, last_at: now, window_cost: percent as f64, doing: if doing.is_empty() { vec![] } else { vec![doing.into()] }, ..Default::default()
    };
    let mut s = Snapshot::default();
    s.limits_at = now;
    s.full_at = FullAt::At(now + 95 * MINUTE);
    s.limits.push(Limit { kind: "five_hour".into(), percent: 62.0, resets_at: Some(now + 150 * MINUTE - 1) });
    s.limits.push(Limit { kind: "seven_day".into(), percent: 58.0, resets_at: Some(now + DAY * 39 / 10 - 1) });
    s.pcs.insert("OtherPC".into(), now - 4 * MINUTE);
    s.chats.push(Chat { is_waiting: true, ..chat("a", "School", "Essay help", "#D1A12A", 9, 7_000_000, 7_000_000, 21_000_000, "Waiting for you: input") });
    s.chats.push(Chat { is_open: true, is_busy: true, ..chat("b", "Holiday", "Holiday plan", "#4C8DF6", 22, 18_000_000, 24_000_000, 64_000_000, "Editing plan.md") });
    s.chats.push(chat("c", "My game", "Game save bug", "#3FAF6C", 19, 15_000_000, 25_000_000, 110_000_000, "Last request: 4.8M, about 6%"));
    s.chats.push(Chat { pc: Some("OtherPC".into()), is_busy: true, ..chat("d", "Photos", "Photo sorter", "#E0609B", 12, 9_500_000, 9_500_000, 9_500_000, "Working") });
    for (i, (color, title)) in [("#A074E8", "Packing list"), ("#E8833A", "Find a hotel"), ("#2BA8A8", "Train times")].into_iter().enumerate() {
        s.chats.push(Chat { app_id: None, last_at: now - 6 * HOUR, ..chat(color, "Holiday", title, color, 0, 0, 2_400_000 / (i as i64 + 1), 5_200_000 / (i as i64 + 1), "") });
    }
    s.files.push(FileUse { path: "C:\\Shop\\index.html".into(), at: now - 4 * MINUTE, is_made: false, chats: vec!["b".into(), "c".into()] });
    for (i, name) in ["plan.docx", "map.png", "save.js", "a file with quite a long name that has to be cut somewhere.txt"].into_iter().enumerate() {
        s.files.push(FileUse { path: format!("C:\\Shop\\{name}"), at: now - 15 * (i as i64 + 1) * MINUTE, is_made: i != 2, chats: vec![["b", "c", "a"][i % 3].into()] });
    }
    s
}
pub fn lists() -> Lists { let mut l = Lists::default(); l.unfolded.insert("|Holiday".into()); l }

/// Everything of this crate on one page, in the places the C# picture has it. `more`: the other menus, one after the other.
pub fn page(theme: &Theme, clock: &Clock, more: Vec<El<()>>) -> El<()> {
    let s = shot(clock.now);
    let apart = |mut e: El<()>| { if matches!(&e.kind, Kind::Box(s, _) if s.round[0] > 0.0) { e = e.margin(8.0, 0.0, 0.0, 0.0); } e };
    let mut fresh = Snapshot::default();
    fresh.limits.push(Limit { kind: "five_hour".into(), percent: 80.0, resets_at: Some(overlay_model::time::now() - 5000) });
    let mut busy = shot(clock.now);
    for c in &mut busy.chats { c.is_waiting = false; }
    let mut lit = pill(&s, theme, true, false);
    if let Kind::Box(k, _) = &mut lit.kind { k.back = AMBER.with(0.42); }
    let pills = row([pill(&fresh, theme, false, false), pill(&busy, theme, false, false), lit].into_iter().map(apart).collect()).across(Align::End).margin(0.0, 0.0, 0.0, 4.0);
    let both = column(vec![pills, usage(&s, &lists(), theme, clock).drop_actions()]);
    let t = theme.text;
    let bar = row(vec![main_part(icon(Icon::Frames, t), "GalleryWalk", theme), arrow_part(theme, true), main_part(icon(Icon::Baton, t), "Continue with New", theme), arrow_part(theme, false), logistics_pill(1, theme, true, false), main_part(icon(Icon::Folder, t), "New project", theme), arrow_part(theme, false), main_part(dot(icon(Icon::Report, t), Some(BLUE)), "Progress", theme), arrow_part(theme, false), main_part(icon(Icon::Disk, t), "Save point", theme), arrow_part(theme, false),
        whole(sign("\u{E82F}", t, 14.0), "Explain", theme, false), whole(icon(Icon::Plus, t), "", theme, false), main_part(dotted(icon(Icon::Arrows, t), true), "", theme), arrow_part(theme, false), whole(three_dots(t), "", theme, false)].into_iter().map(apart).collect()).across(Align::Middle).margin(0.0, 0.0, 0.0, 4.0);
    let mut panels = vec![both, logistics(&s, &Lists::default(), theme, clock).drop_actions()];
    panels.extend(more);
    let panels = wrap(panels.into_iter().map(|p| column(vec![p]).margin(0.0, 0.0, 14.0, 14.0).down(Align::Start)).collect()).wide(1600.0);
    boxed(column(vec![bar, panels]), Skin { back: Color::rgb(0x1B1B1B), pad: Edges::all(12.0), ..Skin::default() })
}

/// Every part that the other menus use, and names in other alphabets.
pub fn more(theme: &Theme) -> Vec<El<()>> {
    let told = Told::new(|_, _| ());
    let t = theme.text;
    let parts = column(vec![
        ends(strong("Switches", t, 12.0), switch(true, theme, ()).gap(0.0)), ends(text("Off", t, 12.0), switch(false, theme, ())),
        check("a", true, "Remember this", theme, ()).gap(8.0), check("b", false, "Not this", theme, ()).gap(4.0),
        line_box("c", "Name", "", 40, theme, told).gap(8.0), line_box("d", "Name", "Typed, and a good deal longer than the field is wide, so it is cut", 200, theme, told).gap(8.0),
        text_box("e", "What to send", "Two lines\nof words, and one that is long enough to go on to the next", 58.0, theme, told).gap(8.0),
        row(vec![number_chip("f", "", "Custom", 3, theme, told), number_chip("g", "33", "Custom", 3, theme, told), key_box("h", "Ctrl+Alt+G", theme, Keyed { turned: |_, _| (), pressed: |_, _| () })]).gap(8.0),
        row(vec![tab("New walk", true, theme, ()), tab("Past ideas", false, theme, ())]).gap(8.0),
        wrap(["Visual", "Function", "Optimization", "Layout", "Motion"].iter().enumerate().map(|(i, w)| chip(w, i < 2, theme, ())).collect()).gap(8.0),
        row(vec![go("Start", ()), small("Cancel", BLUE, ()).margin(8.0, 0.0, 0.0, 0.0)]).gap(8.0),
    ]);
    let names = ["日本語の計画", "Поездка в отпуск", "שלום עולם 12", "مرحبا بالعالم", "हिन्दी में बातचीत", "Emoji 🎉👩‍👩‍👧👍🏽 in a name", "한국어 계획", "ไทย แผนงาน", "e\u{301}te\u{301}, Åland, ﬁn"].map(|n| clickable(text(n, t, 12.0), theme, "", ())).into();
    vec![menu(parts, 320.0, theme), menu(column(names), 260.0, theme), tip_box("A tip: Continue \"Holiday plan\" in a new chat", 420.0, theme), context_menu(theme, true).drop_actions()]
}
