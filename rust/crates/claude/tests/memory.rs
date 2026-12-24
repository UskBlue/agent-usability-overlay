//! A long chat is never in memory as a whole. A test program of its own, as it counts what is asked for.
use overlay_claude::ClaudeReader;
use overlay_model::Provider;
use std::{alloc::{GlobalAlloc, Layout, System}, fs, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

struct Counting;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
// SAFETY: only counts, and leaves the rest to the system's own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { MOST.fetch_max(NOW.fetch_add(l.size(), Relaxed) + l.size(), Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { NOW.fetch_sub(l.size(), Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn a_long_chat_takes_little_memory() {
    let root = std::env::temp_dir().join(format!("overlay-claude-memory-{}", std::process::id()));
    let folder = root.join(".claude/projects/p");
    fs::create_dir_all(&folder).unwrap();
    let big = "x".repeat(700_000);
    let at = overlay_model::time::text(overlay_model::time::now() - 60_000);
    let mut text = String::new();
    for i in 0..60 {
        text += &format!("{{\"type\":\"assistant\",\"message\":{{\"id\":\"m{i}\",\"content\":\"{}\",\"usage\":{{\"input_tokens\":5}}}},\"timestamp\":\"{at}\"}}\n", if i % 2 == 0 { &big } else { "y" });
        text += &format!("{{\"type\":\"user\",\"message\":{{\"content\":[{{\"type\":\"tool_result\",\"content\":\"{big}\"}}]}},\"timestamp\":\"{at}\"}}\n");
    }
    fs::write(folder.join("a.jsonl"), &text).unwrap();
    let mb = text.len() >> 20;
    drop((text, big));
    let mut reader = ClaudeReader::new(&root, root.join("l"), root.join("r"), &root);
    let was = NOW.load(Relaxed);
    MOST.store(was, Relaxed);
    let shot = reader.read(&[]);
    let (most, left) = ((MOST.load(Relaxed) - was) >> 10, NOW.load(Relaxed).saturating_sub(was) >> 10);
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(shot.chats[0].total_tokens, 300);
    println!("{mb} MB read with {most} KB at most, {left} KB kept");
    assert!(mb > 50 && most < 4096 && left < 1200, "{mb} MB took {most} KB, and kept {left} KB");
}
