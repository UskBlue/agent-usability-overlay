//! Whether the overlay's Update.cs on GitHub has a higher version. Reading it is the `net` crate's work.
use overlay_model::Trouble;
const MOST_TEXT: usize = 200 * 1024;

/// The version in the text; 0 when there is none.
pub fn number(source: &str) -> u32 {
    source.match_indices("const int Version = ").find_map(|(at, start)| {
        let rest = &source[at + start.len()..];
        let end = rest.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=6).contains(&end) && rest[end..].starts_with(';') { rest[..end].parse().ok() } else { None }
    }).unwrap_or(0)
}

/// True when the text read has a higher version than this one. No answer means nothing newer.
pub fn is_newer(version: u32, read: Result<String, Trouble>) -> bool { read.is_ok_and(|s| s.len() <= MOST_TEXT && number(&s) > version) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        let text = |v: i64| Ok(format!("static class Update\n{{\n    public const int Version = {v};\n}}\n"));
        assert!(is_newer(24, text(25)));
        for t in [text(24), text(23), text(-5), text(99_999_999_999_999), Ok(String::new()), Ok("static class Update { }".into()), Err(Trouble::new("offline")), Ok(text(25).unwrap() + &"x".repeat(5_000_000))] { assert!(!is_newer(24, t)); }
    }
}
