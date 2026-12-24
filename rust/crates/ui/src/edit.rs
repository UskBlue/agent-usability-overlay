//! What a person does in a text field: typing, the caret, marking, undo.
use crate::text::Block;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Default)]
pub struct Edit { pub text: String, /** What the caller was last told, or gave. */ pub told: String, /** Bytes. */ pub caret: usize, pub from: usize, /** Of a long line, or of many. */ pub by: f32, pub(crate) block: Option<(f32, Block)>, back: Vec<(String, usize)>, forth: Vec<(String, usize)>, was_typing: bool }

/// What a field lets in.
#[derive(Debug, Clone, Copy)]
pub struct Rule { pub most: usize, pub has_lines: bool, pub digits_only: bool }

impl Edit {
    pub fn new(text: &str) -> Edit { Edit { text: text.into(), told: text.into(), caret: text.len(), from: text.len(), ..Default::default() } }
    /// The caller gave another text. The caret stays as many letters from the start.
    pub fn replace(&mut self, text: &str) { let n = self.text[..self.caret].graphemes(true).count(); *self = Edit::new(text); self.caret = text.graphemes(true).take(n).map(str::len).sum(); self.from = self.caret; }
    pub fn marked(&self) -> (usize, usize) { (self.caret.min(self.from), self.caret.max(self.from)) }
    pub fn marked_text(&self) -> &str { let (a, b) = self.marked(); &self.text[a..b] }

    fn keep(&mut self, is_typing: bool) {
        if !(is_typing && self.was_typing) { self.back.push((self.text.clone(), self.caret)); if self.back.len() > 100 { self.back.remove(0); } }
        self.was_typing = is_typing;
        self.forth.clear();
    }
    fn swap(&mut self, a: usize, b: usize, with: &str) { self.text.replace_range(a..b, with); self.caret = a + with.len(); self.from = self.caret; self.block = None; }

    /// Puts words in place of what is marked. True if something changed.
    pub fn insert(&mut self, words: &str, rule: Rule, is_typing: bool) -> bool {
        let words = words.replace("\r\n", "\n").replace('\r', "\n");
        let mut words: String = words.chars().filter(|c| *c == '\n' && rule.has_lines || !c.is_control()).collect();
        // Pasted words in a field for a number are left out whole; "1a2" is not 12.
        if rule.digits_only && !words.trim().bytes().all(|b| b.is_ascii_digit()) { return false; }
        if rule.digits_only { words = words.trim().into(); }
        let (a, b) = self.marked();
        // The longest is counted as Windows does, in UTF-16.
        let len = |s: &str| s.encode_utf16().count();
        let mut left = rule.most.saturating_sub(len(&self.text) - len(&self.text[a..b]));
        let fits: String = words.graphemes(true).take_while(|g| { let n = len(g); let ok = n <= left; if ok { left -= n; } ok }).collect();
        if fits.is_empty() && a == b { return false; }
        self.keep(is_typing && a == b && !fits.contains([' ', '\n']));
        self.swap(a, b, &fits);
        true
    }
    /// Takes away what is marked, or else a letter or a word beside the caret.
    pub fn delete(&mut self, is_back: bool, is_word: bool) -> bool {
        let (mut a, mut b) = self.marked();
        if a == b { let to = if is_word { self.word(self.caret, !is_back) } else { self.step(self.caret, !is_back) }; a = self.caret.min(to); b = self.caret.max(to); }
        if a == b { return false; }
        self.keep(false);
        self.swap(a, b, "");
        true
    }
    pub fn undo(&mut self, is_redo: bool) -> bool {
        let Some((text, caret)) = (if is_redo { self.forth.pop() } else { self.back.pop() }) else { return false };
        let now = (std::mem::replace(&mut self.text, text), self.caret);
        if is_redo { self.back.push(now); } else { self.forth.push(now); }
        self.caret = caret; self.from = caret; self.block = None; self.was_typing = false;
        true
    }

    pub fn go(&mut self, to: usize, marks: bool) { self.caret = to; if !marks { self.from = to; } self.was_typing = false; }
    pub fn step(&self, at: usize, is_on: bool) -> usize {
        if is_on { at + self.text[at..].graphemes(true).next().map_or(0, str::len) } else { at - self.text[..at].graphemes(true).next_back().map_or(0, str::len) }
    }
    pub fn word(&self, at: usize, is_on: bool) -> usize {
        let is_word = |s: &str| s.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
        if is_on {
            let mut to = at;
            let mut it = self.text[at..].split_word_bounds();
            if let Some(w) = it.next() { to += w.len(); }
            for w in it { if !w.chars().all(|c| c == ' ') { break; } to += w.len(); }
            to
        } else {
            let mut to = at;
            for w in self.text[..at].split_word_bounds().rev() { to -= w.len(); if is_word(w) || !w.chars().all(char::is_whitespace) { break; } }
            to
        }
    }
    pub fn mark_word(&mut self, at: usize) {
        let mut from = 0;
        for w in self.text.split_word_bounds() { let to = from + w.len(); if at < to || to == self.text.len() { self.from = from; self.caret = to; return; } from = to; }
    }
    pub fn mark_all(&mut self) { self.from = 0; self.caret = self.text.len(); }

    /// The line the caret is in. At the end of a line that was broken off, that is the next one.
    pub(crate) fn line(&self) -> usize { self.block.as_ref().map_or(0, |(_, b)| line_at(b, self.caret)) }
}
pub(crate) fn line_at(b: &Block, at: usize) -> usize { b.lines.iter().rposition(|l| l.start <= at).unwrap_or(0) }

#[cfg(test)]
mod tests {
    use super::*;
    const LINES: Rule = Rule { most: 20, has_lines: true, digits_only: false };
    #[test]
    fn typing() {
        let mut e = Edit::new("");
        for c in ["å", "b", " ", "c"] { assert!(e.insert(c, LINES, true)); }
        assert!(e.delete(true, false) && e.text == "åb ");
        let mut back = vec![];
        while e.undo(false) { back.push(e.text.clone()); }
        assert_eq!(back, ["åb c", "åb ", "åb", ""], "letters of a word go together");
        assert!(e.undo(true) && !e.text.is_empty());
        let mut e = Edit::new("one two");
        e.go(e.word(7, false), true);
        assert_eq!(e.marked_text(), "two");
        assert!(e.insert("a\r\nb\u{7}", LINES, false) && e.text == "one a\nb");
        assert!(e.insert(&"x".repeat(50), LINES, false) && e.text.len() == 20, "no longer than it may be");
        assert!(!e.insert("y", LINES, true));
        let n = Rule { most: 3, has_lines: false, digits_only: true };
        let mut e = Edit::new("");
        assert!(!e.insert("a", n, true) && !e.insert("1a", n, false) && e.insert("1234", n, false) && e.text == "123");
        let mut e = Edit::new("a👩‍👩‍👧b");
        e.go(e.text.len() - 1, false);
        assert!(e.delete(true, false) && e.text == "ab", "a family is one letter");
        e.mark_word(0);
        assert_eq!(e.marked_text(), "ab");
        e.replace("å");
        assert_eq!(e.caret, 2);
    }
}
