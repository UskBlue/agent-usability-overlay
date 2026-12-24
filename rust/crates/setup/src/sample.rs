//! Made-up chats in every state, for a look at all of them at once.
use overlay_model::{time::{self, DAY, MINUTE}, App, Chat, FileUse, FullAt, Limit, Snapshot};

pub fn sample() -> Snapshot { sample_at(time::now()) }
pub fn sample_at(now: i64) -> Snapshot {
    let limit = |kind: &str, percent, at| Limit { kind: kind.into(), percent, resets_at: Some(at) };
    let mut shot = Snapshot::default();
    shot.limits_at = now;
    shot.full_at = FullAt::At(now + 95 * MINUTE);
    shot.limits = vec![limit("five_hour", 62.0, now + 150 * MINUTE), limit("seven_day", 58.0, now + 39 * DAY / 10)];
    shot.pcs.insert("OtherPC".into(), now - 4 * MINUTE);
    let chat = |id: &str, project: &str, title: &str, color: &str, percent, [window_tokens, tokens, total_tokens]: [i64; 3], doing: &str| Chat { app: App::Claude, id: id.into(), app_id: Some("x".into()),
        project: Some(project.into()), title: title.into(), color: color.into(), percent: Some(percent), window_tokens, tokens, total_tokens, last_at: now, doing: vec![doing.into()], ..Default::default() };
    shot.chats = vec![
        Chat { is_waiting: true, ..chat("a", "School", "Essay help", "#D1A12A", 9, [7_000_000, 7_000_000, 21_000_000], "Waiting for you: input") },
        Chat { is_open: true, is_busy: true, ..chat("b", "Holiday", "Holiday plan", "#4C8DF6", 22, [18_000_000, 24_000_000, 64_000_000], "Editing plan.md") },
        chat("c", "My game", "Game save bug", "#3FAF6C", 19, [15_000_000, 25_000_000, 110_000_000], "Last request: 4.8M, about 6%"),
        Chat { pc: Some("OtherPC".into()), app_id: None, is_busy: true, ..chat("d", "Photos", "Photo sorter", "#E0609B", 12, [9_500_000; 3], "Working") },
    ];
    for (older, (color, title)) in [("#A074E8", "Packing list"), ("#E8833A", "Find a hotel"), ("#2BA8A8", "Train times")].into_iter().enumerate() {
        let older = older as i64 + 1;
        shot.chats.push(Chat { app_id: None, last_at: now - 6 * time::HOUR, doing: vec![], ..chat(color, "Holiday", title, color, 0, [0, 2_400_000 / older, 5_200_000 / older], "") });
    }
    for c in &mut shot.chats { c.window_cost = c.percent.unwrap_or(0) as f64; } // So each project's % is the sum of its chats'.
    let file = |name: &str, ago: i64, is_made, chats: &[&str]| FileUse { path: format!("C:\\Shop\\{name}"), at: now - ago * MINUTE, is_made, chats: chats.iter().map(|c| c.to_string()).collect() };
    shot.files = vec![file("index.html", 4, false, &["b", "c"]), file("plan.docx", 15, true, &["b"]), file("map.png", 30, true, &["c"]), file("save.js", 45, false, &["a"]),
        file("a file with quite a long name that has to be cut somewhere.txt", 60, true, &["b"])];
    shot
}
/// The same with nothing that waits for the person.
pub fn sample_busy() -> Snapshot { let mut s = sample(); for c in &mut s.chats { c.is_waiting = false; } s }
/// The 5-hour limit has just started over.
pub fn sample_reset() -> Snapshot { let mut s = Snapshot::default(); s.limits.push(Limit { kind: "five_hour".into(), percent: 80.0, resets_at: Some(time::now() - 5000) }); s }
