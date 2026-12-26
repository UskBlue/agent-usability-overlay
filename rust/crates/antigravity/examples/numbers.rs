//! Reads the real chats without the server and prints only ids and numbers. It works on a view of the folder that leaves out the server's note.
use overlay_model::Provider;
fn main() {
    let home = std::env::args().nth(1).expect("a folder with antigravity/brain in it, but no daemon folder");
    assert!(!std::path::Path::new(&home).join("antigravity/daemon").exists(), "this must not reach the real server");
    let mut reader = overlay_antigravity::AntigravityReader::new(home, "").with_key();
    for _ in 0..3 {
        let start = std::time::Instant::now();
        let shot = reader.read(&[]);
        println!("{} chats, {} files, {} limits, {:?}", shot.chats.len(), shot.files.len(), shot.limits.len(), start.elapsed());
        for c in &shot.chats { println!("{} day {} window {} total {} cost {} title length {}", c.id, c.tokens, c.window_tokens, c.total_tokens, c.window_cost, c.title.len()); }
    }
}
