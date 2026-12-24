//! The small menu of the right mouse button in a text field: Cut, Copy, Paste. It is drawn inside the view's own window, on top of all else.
use crate::{el::*, layout::Rect, paint::*, text::Text, view::under};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Word { Cut, Copy, Paste }

pub(crate) struct Popup { /** Where the pointer was. */ from: (f32, f32), pub tree: El<Word>, pub pressed: Option<Word> }

/// So far it stays from the edges of the window.
const EDGE: f32 = 4.0;

impl Popup {
    /// What can't be done now is dim, and takes no click.
    pub fn new(from: (f32, f32), has_mark: bool, can_paste: bool, theme: &Theme) -> Popup {
        let item = |words: &str, word, is_on: bool| {
            let e = boxed(text(words, if is_on { theme.text } else { theme.dim.with(0.6) }, 12.0), Skin { over: is_on.then_some(theme.raised), down: is_on.then_some(theme.line), round: [5.0; 4], pad: Edges::new(10.0, 5.0, 34.0, 6.0), ..Skin::default() });
            if is_on { e.on(word) } else { e }
        };
        let all = column(vec![item("Cut", Word::Cut, has_mark), item("Copy", Word::Copy, has_mark), item("Paste", Word::Paste, can_paste)]);
        Popup { from, tree: boxed(all, Skin { back: theme.back, line: theme.line, edge: Edges::all(1.0), round: [8.0; 4], pad: Edges::all(4.0), ..Skin::default() }), pressed: None }
    }
    /// At the pointer: to its right and under it, or on the other side where there is no room.
    pub fn place(&mut self, text: &Text, window: (f32, f32)) {
        self.tree.measure(text, f32::INFINITY);
        let (w, h) = self.tree.laid.want;
        let side = |at: f32, size: f32, all: f32| (if at + size + EDGE <= all { at } else { at - size }).min(all - size - EDGE).max(0.0);
        self.tree.arrange(text, Rect::new(side(self.from.0, w, window.0), side(self.from.1, h, window.1), w, h), &mut HashMap::new());
    }
    pub fn rect(&self) -> Rect { self.tree.laid.at }
    pub fn holds(&self, p: (f32, f32)) -> bool { self.rect().holds(p.0, p.1) }
    pub fn word_at(&self, p: (f32, f32)) -> Option<Word> { under(&self.tree, p.0, p.1, &|e| e.on.is_some()).and_then(|e| e.on) }
    pub fn word_rect(&self, words: &str) -> Option<Rect> { self.tree.all().into_iter().find(|e| e.words().as_deref() == Some(words)).map(|e| e.laid.at) }
}
