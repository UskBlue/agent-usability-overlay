//! The short lines in which Claude tells how a chat's to-do list goes. The overlay keeps the list, so Claude writes each task only once.

/// What marks such a line. Any other line is passed over.
pub const MARK: &str = "To-do";

/// What one reply says of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// The whole list: number, name, and whether it is done.
    List(Vec<(u32, String, bool)>),
    Done(Vec<u32>),
    New(Vec<(u32, String)>),
    /// Nothing changed.
    Same,
}

/// The number a line begins with, and the rest: "3. Paint the door".
fn numbered(line: &str) -> Option<(u32, &str)> {
    let long = line.bytes().take_while(u8::is_ascii_digit).count();
    let n = line[..long].parse().ok().filter(|n| (1..10_000).contains(n))?;
    Some((n, line[long..].strip_prefix(['.', ')', ':'])?.trim()))
}
/// Without what only makes it look nice.
fn bare(line: &str) -> &str { line.trim().trim_start_matches(['*', '-', '>', '`', '#', ' ']).trim_end_matches(['*', '`', ' ']) }
/// "[x] Paint the door"
fn task(line: &str) -> Option<(u32, String, bool)> {
    let (n, rest) = numbered(bare(line))?;
    let (is_done, name) = match rest.get(..3) { Some("[x]" | "[X]") => (true, &rest[3..]), Some("[ ]") => (false, &rest[3..]), _ => return None };
    name_of(name).map(|name| (n, name, is_done))
}
fn name_of(s: &str) -> Option<String> {
    let s = crate::one_line(s);
    let s: String = s.trim_matches(['*', '`', ' ']).chars().take(120).collect();
    (!s.is_empty()).then_some(s)
}

/// All a reply says of the list, in its order.
pub fn said(text: &str) -> Vec<Said> {
    let mut all = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let line = bare(line);
        let Some(rest) = line.get(..MARK.len()).filter(|m| m.eq_ignore_ascii_case(MARK)).map(|_| &line[MARK.len()..]) else { continue };
        let Some((what, rest)) = rest.split_once(':') else { continue };
        let rest = rest.trim_matches(['*', '`', ' ']);
        match what.trim_matches(['*', ' ']).to_ascii_lowercase().as_str() {
            "" if rest.trim_end_matches('.').eq_ignore_ascii_case("same") => all.push(Said::Same),
            "" if rest.is_empty() => {
                let mut list = Vec::new();
                while let Some(next) = lines.peek() {
                    if let Some(t) = task(next) { list.push(t); } else if !next.trim().is_empty() { break; }
                    lines.next();
                }
                if !list.is_empty() { all.push(Said::List(list)); }
            }
            "done" => {
                // Numbers only: in "2 of the 5 doors" none is a task.
                let numbers: Option<Vec<u32>> = rest.trim_end_matches('.').split([',', ' ', '&']).map(|p| p.trim_start_matches('#')).filter(|p| !p.is_empty() && *p != "and").map(|p| p.parse().ok()).collect();
                if let Some(numbers) = numbers.filter(|n| !n.is_empty()) { all.push(Said::Done(numbers)); }
            }
            "new" => if let Some((n, name)) = numbered(rest).and_then(|(n, name)| Some((n, name_of(name.trim_start_matches("[ ]"))?))) { all.push(Said::New(vec![(n, name)])); },
            _ => {}
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_claude_says() {
        let list = said("Here you go.\n\n**To-do:**\n\n1. [ ] **Paint the door**\n2. [x] Buy paint\n- 3) [ ] `Clean up`\n\nThat's all.\n4. [ ] not of it");
        assert_eq!(list, [Said::List(vec![(1, "Paint the door".into(), false), (2, "Buy paint".into(), true), (3, "Clean up".into(), false)])]);
        for line in ["To-do done: 1, 3", "`To-do done: 1, 3`", "**To-do done:** 1, 3.", "- to-do done: #1 and #3"] { assert_eq!(said(&format!("Painted.\n{line}\n")), [Said::Done(vec![1, 3])], "{line}"); }
        assert_eq!(said("To-do done: 2\nTo-do new: 4. Lock it\nTo-do: same"), [Said::Done(vec![2]), Said::New(vec![(4, "Lock it".into())]), Said::Same]);
        for other in ["", "The to-do done: 1", "To-do done: 2 of the 5 doors", "To-do done: none", "To-do done:", "To-do new: Lock it", "To-do new: 4.", "To-do", "To-do list: 1", "To-do:\nnothing", "To-\u{e9}o: same", "To-do:\n1. no box", "To-do new: 99999999999. x"] { assert_eq!(said(other), [], "{other}"); }
        assert_eq!(said(&format!("To-do new: 5. {}", "\u{e9}".repeat(500))), [Said::New(vec![(5, "\u{e9}".repeat(120))])]);
    }
}
