//! One tree in one window: lays it out, draws what changed, and turns mouse and keyboard into the caller's actions.
use crate::{draw::Brush, edit::{line_at, Edit, Rule}, el::*, layout::*, paint::*, popup::{Popup, Word}, text::Text};
use overlay_model::time::Ms;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods { pub ctrl: bool, pub alt: bool, pub shift: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key { Left, Right, Up, Down, Home, End, PageUp, PageDown, Back, Delete, Enter, Tab, Esc, Space, /** A letter in upper case, or a digit. */ Char(char), F(u8), /** Ctrl, Alt or Shift by itself. */ Held, Other }
/// x and y are pixels in the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Move { x: i32, y: i32 }, /** The pointer left the window. */ Leave,
    /** The left button. `clicks`: 2 for a double click. */ Down { x: i32, y: i32, clicks: u8, shift: bool }, Up { x: i32, y: i32 },
    /** The right button was let go: in a text field that opens Cut, Copy and Paste. */ Menu { x: i32, y: i32 },
    /** 1 for one notch up, -1 for one down; parts of that from a touchpad. */ Wheel { x: i32, y: i32, by: f32 },
    Key(Key, Mods), /** Letters as typed (WM_CHAR, or from an input method). */ Text(String), /** The window lost the keyboard. */ Unfocus,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Reply<A> { pub actions: Vec<A>, /** Esc was pressed: close the menu. */ pub close: bool }

/// What the view needs from outside while a person types.
pub trait Host {
    fn copy(&mut self, words: &str) -> bool;
    fn paste(&mut self) -> Option<String>;
    /// The name of a key combination the overlay can take, such as "Ctrl+Alt+K", or None when it is no good one. The same rule as `Keys.Name` in C#.
    fn combo(&mut self, held: Mods, key: Key) -> Option<String> { combo(held, key) }
}
/// For views without text fields.
pub struct NoHost;
impl Host for NoHost { fn copy(&mut self, _: &str) -> bool { false } fn paste(&mut self) -> Option<String> { None } }

/// Two of Ctrl, Alt and Shift with a letter, digit or F key. Ctrl+Alt with a digit, E, M or Q types signs like @ on many keyboards, so those are not taken.
pub fn combo(held: Mods, key: Key) -> Option<String> {
    let name = match key { Key::Char(c) if c.is_ascii_uppercase() => c.to_string(), Key::Char(c) if c.is_ascii_digit() => format!("D{c}"), Key::F(n @ 1..=12) => format!("F{n}"), _ => return None };
    let is_pair = held.ctrl && held.alt && !held.shift;
    if !(held.ctrl || held.alt) || !(is_pair || held.shift) || is_pair && (name.starts_with('D') && name.len() == 2 || matches!(name.as_str(), "E" | "M" | "Q")) { return None; }
    Some(format!("{}{}{}{name}", if held.ctrl { "Ctrl+" } else { "" }, if held.alt { "Alt+" } else { "" }, if held.shift { "Shift+" } else { "" }))
}

/// A tip to show in a small window of its own: `tip_box` draws it. x and y: pixels in the view's window, right under the pointer.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownTip { pub text: String, pub most: f32, pub x: i32, pub y: i32 }

const PANEL: Id = Id("overlay-ui panel", 0);
const BLINK: Ms = 530;
/// One notch of the wheel.
const NOTCH: f32 = 48.0;

enum Drag { Thumb { id: Id, grab: f32 }, FieldThumb { id: Id, grab: f32 }, Marking, Slide { id: Id, grab: f32, value: u8 } }

pub struct View<A> {
    /// False when Windows has animations turned off.
    pub motion: bool,
    root: Option<El<A>>, scale: f32, most: f32, scrolled: Scrolled, fields: HashMap<Id, Edit>, focus: Option<Id>, says: Option<&'static str>, popup: Option<Popup>, owed: Vec<A>, drag: Option<Drag>, pressed: Option<A>,
    mouse: Option<(f32, f32)>, /** The tip of what was clicked: not shown again until the pointer was elsewhere. */ quiet: Option<Tip>, tip_since: Option<(Tip, Ms)>, dirty: Option<Px>, opened: Option<Ms>, slides: bool, was_moving: bool, turning: Option<Ms>, blink: Ms, was_lit: bool,
}

impl<A: Clone + PartialEq> View<A> {
    /// `scale`: 1 at 96 dots per inch, 1.5 at 144.
    pub fn new(scale: f32) -> View<A> {
        View { motion: true, root: None, scale, most: f32::INFINITY, scrolled: HashMap::new(), fields: HashMap::new(), focus: None, says: None, popup: None, owed: vec![], drag: None, pressed: None, mouse: None, tip_since: None, quiet: None, dirty: None, opened: None, slides: false, was_moving: false, turning: None, blink: 0, was_lit: false }
    }
    pub fn scale(&self) -> f32 { self.scale }
    pub fn set_scale(&mut self, text: &Text, scale: f32) { if scale != self.scale { self.scale = scale; self.place(text, true); self.spoil(); } }
    /// In pixels. What is higher scrolls, and gets a scroll bar at its side.
    pub fn max_height(&mut self, text: &Text, px: i32) {
        let most = px as f32 / self.scale;
        if (most - self.most).abs() < 0.01 { return; }
        self.most = most;
        let before = self.size();
        if let Some(El { kind: Kind::Scroll { most: m, .. }, .. }) = &mut self.root { *m = most; }
        self.place(text, true);
        if self.size() != before { self.spoil(); }
    }

    /// Shows a tree as a menu that opens: from the top, and if `slides`, down out of its button. Give `keep` the lists that stay as far scrolled as they were when it was open last.
    pub fn open(&mut self, text: &Text, tree: El<A>, now: Ms, slides: bool) { self.open_keeping(text, tree, now, slides, &[]) }
    pub fn open_keeping(&mut self, text: &Text, tree: El<A>, now: Ms, slides: bool, keep: &[Id]) {
        self.scrolled.retain(|id, _| keep.contains(id));
        self.fields.clear();
        self.popup = None; self.focus = None; self.mouse = None; self.tip_since = None; self.pressed = None; self.drag = None; self.root = None;
        self.opened = self.motion.then_some(now);
        self.slides = slides;
        self.set(text, tree, now);
    }
    /// The menu closed: lets go of the tree, and returns what is still to be done, such as saving what was typed.
    pub fn close(&mut self) -> Vec<A> {
        let mut out = std::mem::take(&mut self.owed);
        self.blur(&mut out);
        self.root = None; self.fields = HashMap::new(); self.mouse = None; self.tip_since = None; self.pressed = None; self.drag = None; self.turning = None; self.opened = None;
        out
    }
    /// What was pressed is being dragged: letting go of it is no click, and nothing lights up meanwhile.
    pub fn forget_press(&mut self, now: Ms) { self.pressed = None; self.press(None); self.mouse = None; self.hover(now); }
    pub fn is_open(&self) -> bool { self.root.is_some() }

    /// Another tree, after something changed. The same one again costs nothing and draws nothing.
    pub fn set(&mut self, text: &Text, tree: El<A>, now: Ms) {
        let tree = El::new(Kind::Scroll { id: PANEL, most: self.most, pad: Edges::default(), child: vec![tree] });
        let mut has_changed = false;
        let mut seen = vec![];
        let mut turns = false;
        for e in tree.all() {
            if let Kind::Field(f) = &e.kind {
                seen.push(f.id);
                match self.fields.get_mut(&f.id) { None => { self.fields.insert(f.id, Edit::new(&f.text)); } Some(x) if x.told != f.text => { x.replace(&f.text); has_changed = true; } _ => {} }
            }
            turns |= matches!(e.kind, Kind::Shape(Shape::Unwinding { .. }));
        }
        self.turning = if turns { self.turning.or(Some(if self.motion { now } else { Ms::MIN / 2 })) } else { None };
        if !has_changed && self.root.as_ref() == Some(&tree) { return; }
        if let Some(id) = self.focus.filter(|id| !seen.contains(id) && !tree.all().iter().any(|e| e.has_keys && e.id == Some(*id))) {
            // Its keys must not stay paused.
            let stop = self.field(id).and_then(|f| match &f.takes { Takes::Keys(k) => Some((k.turned)(id, KeyTold::Stop)), _ => None });
            self.owed.extend(stop);
            self.focus = None; self.says = None; self.popup = None;
        }
        self.fields.retain(|id, _| seen.contains(id));
        self.root = Some(tree);
        self.place(text, true);
        self.spoil();
        self.hover(now);
        // The button may still be held down.
        if self.pressed.is_some() { let on = self.pressed.clone(); self.press(on); }
    }

    fn place(&mut self, text: &Text, measures: bool) {
        let Some(root) = &mut self.root else { return };
        if measures { root.measure(text, f32::INFINITY); }
        let (w, h) = root.laid.want;
        root.arrange(text, Rect::new(0.0, 0.0, w, h), &mut self.scrolled);
        for e in root.all() { if let Kind::Field(f) = &e.kind { if let Some(x) = self.fields.get_mut(&f.id) { lay_field(text, f, x, e.laid.at, self.focus == Some(f.id)); } } }
        if let Some(m) = &mut self.popup { m.place(text, (w, h)); }
    }
    fn spoil(&mut self) { let (w, h) = self.size(); self.dirty = Some(Px::new(0, 0, w, h)); }
    fn mark(&mut self, r: Rect) { let p = self.px(r).grow(1); self.dirty = Some(self.dirty.map_or(p, |d| d.or(p))); }
    fn px(&self, r: Rect) -> Px { let s = self.scale; Px::new((r.x * s).floor() as i32, (r.y * s).floor() as i32, ((r.x + r.w) * s).ceil() as i32, ((r.y + r.h) * s).ceil() as i32) }

    /// In pixels.
    pub fn size(&self) -> (i32, i32) { self.root.as_ref().map_or((0, 0), |r| { let up = |v: f32| ((v * self.scale * 100.0).round() / 100.0).ceil() as i32; (up(r.laid.want.0), up(r.laid.want.1)) }) }
    pub fn tree(&self) -> Option<&El<A>> { match &self.root.as_ref()?.kind { Kind::Scroll { child, .. } => child.first(), _ => None } }
    /// Where an element with that id is, in pixels of the window.
    pub fn rect_of(&self, id: impl Into<Id>) -> Option<Px> {
        let id = id.into();
        self.root.as_ref()?.all().into_iter().find(|e| e.id == Some(id) || matches!(&e.kind, Kind::Field(f) if f.id == id)).map(|e| { let (r, s) = (e.laid.at, self.scale); Px::new((r.x * s).round() as i32, (r.y * s).round() as i32, ((r.x + r.w) * s).round() as i32, ((r.y + r.h) * s).round() as i32) })
    }
    /// Where the element that does this is. For tests.
    #[doc(hidden)]
    pub fn rect_doing(&self, action: &A) -> Option<Px> { self.root.as_ref()?.all().into_iter().find(|e| e.on.as_ref() == Some(action)).map(|e| self.px(e.laid.at)) }
    /// Whether the pointer is on that element.
    pub fn is_over(&self, id: impl Into<Id>) -> bool { let id = id.into(); self.root.as_ref().is_some_and(|r| r.all().iter().any(|e| e.id == Some(id) && e.laid.is_over)) }
    pub fn focused(&self) -> Option<Id> { self.focus }
    /// Whether Enter makes a new line in the field that has the keyboard.
    pub fn has_lines(&self) -> bool { self.focus.and_then(|id| self.field(id)).is_some_and(|f| f.has_lines) }
    /// Whether nothing under the pointer does anything: a menu can be taken there and dragged.
    pub fn is_free(&self) -> bool {
        let Some((x, y)) = self.mouse else { return false };
        self.popup.is_none() && self.drag.is_none() && self.bar_at(x, y).is_none() && self.root.as_ref().is_some_and(|r| under(r, x, y, &|e| e.on.is_some() || e.cursor != Cursor::Arrow).is_none())
    }
    pub fn cursor(&self) -> Cursor {
        if let Some(d) = &self.drag { return match d { Drag::Marking => Cursor::Beam, Drag::Slide { .. } => Cursor::Hand, _ => Cursor::Arrow }; }
        let Some((x, y)) = self.mouse else { return Cursor::Arrow };
        if let Some(m) = &self.popup { return if m.word_at((x, y)).is_some() { Cursor::Hand } else { Cursor::Arrow }; }
        if self.bar_at(x, y).is_some() { return Cursor::Arrow; }
        self.root.as_ref().and_then(|r| under(r, x, y, &|e| e.cursor != Cursor::Arrow)).map_or(Cursor::Arrow, |e| e.cursor)
    }

    fn field(&self, id: Id) -> Option<&Field<A>> { self.root.as_ref()?.all().into_iter().find_map(|e| match &e.kind { Kind::Field(f) if f.id == id => Some(f), _ => None }) }
    fn field_at(&self, id: Id) -> Option<Rect> { self.root.as_ref()?.all().into_iter().find_map(|e| match &e.kind { Kind::Field(f) if f.id == id => Some(e.laid.at), _ => None }) }

    // ---- Input ----

    pub fn input(&mut self, text: &Text, host: &mut dyn Host, input: Input, now: Ms) -> Reply<A> {
        let mut out = Reply { actions: std::mem::take(&mut self.owed), close: false };
        let s = self.scale;
        let at = |x: i32, y: i32| ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
        if self.in_popup(text, host, &input, now, &mut out) { return out; }
        match input {
            Input::Menu { x, y } => self.open_popup(text, host, at(x, y), now, &mut out.actions),
            Input::Move { x, y } => { let p = at(x, y); self.mouse = Some(p); self.dragged(text, p, &mut out.actions); if self.drag.is_none() { self.hover(now); } }
            Input::Leave => { self.mouse = None; self.hover(now); }
            Input::Down { x, y, clicks, shift } => { let p = at(x, y); self.mouse = Some(p); self.hover(now); self.quiet = self.tip_at(p); self.tip_since = None; self.down(text, p, clicks, shift, now, &mut out.actions); }
            Input::Up { x, y } => {
                let p = at(x, y);
                self.mouse = Some(p);
                if let Some(Drag::Slide { .. }) = self.drag { self.dragged(text, p, &mut out.actions); }
                if let Some(Drag::Slide { id, value, .. }) = self.drag.take() { if let Some((s, _)) = self.slider(id) { out.actions.push((s.set)(id, value)); } self.hover(now); return out; }
                let pressed = self.pressed.take();
                self.press(None);
                self.hover(now);
                // The tree may have been drawn anew in between: the same action still counts.
                let on = self.root.as_ref().and_then(|r| under(r, p.0, p.1, &|e| e.on.is_some() || matches!(e.kind, Kind::Field(_)))).and_then(|e| e.on.clone());
                if pressed.is_some() && on == pressed { out.actions.extend(on); }
            }
            Input::Wheel { x, y, by } => { let p = at(x, y); self.mouse = Some(p); self.wheel(text, p, by, now); }
            Input::Key(k, m) => self.key(text, host, k, m, now, &mut out),
            Input::Text(t) => if let Some(id) = self.focus { if let Some(rule) = self.rule(id) { if t.chars().any(|c| !c.is_control()) && self.fields.get_mut(&id).is_some_and(|e| e.insert(&t, rule, true)) { self.changed(text, id, now, &mut out.actions); } }
                // A letter alone comes as text: a box for keys then says what it needs.
                else if self.field(id).is_some_and(|f| matches!(f.takes, Takes::Keys(_))) { if let Some(c) = t.chars().next().filter(char::is_ascii_alphanumeric) { self.key(text, host, Key::Char(c.to_ascii_uppercase()), Mods::default(), now, &mut out); } }
            },
            Input::Unfocus => { self.blur(&mut out.actions); self.place(text, false); }
        }
        out
    }

    // ---- Cut, Copy and Paste ----

    /// The right button in a text field: the field takes the keyboard, and the small menu opens at the pointer.
    fn open_popup(&mut self, text: &Text, host: &mut dyn Host, p: (f32, f32), now: Ms, out: &mut Vec<A>) {
        if self.drag.is_some() || self.pressed.is_some() { return; }
        self.mouse = Some(p);
        let hit = self.root.as_ref().and_then(|r| under(r, p.0, p.1, &|e| e.on.is_some() || matches!(e.kind, Kind::Field(_) | Kind::Slider(_))));
        let Some((id, theme)) = hit.and_then(|e| match &e.kind { Kind::Field(f) if matches!(f.takes, Takes::Text(_)) => Some((f.id, f.theme)), _ => None }) else { return };
        self.take_focus(text, id, now, out);
        let to = self.byte_at(id, p);
        let Some(e) = self.fields.get_mut(&id) else { return };
        // What is marked stays so when it is clicked; elsewhere the caret goes to the pointer.
        let (a, b) = e.marked();
        if let Some(to) = to.filter(|to| a == b || *to < a || *to > b) { e.go(to, false); }
        let has_mark = !e.marked_text().is_empty();
        self.popup = Some(Popup::new(p, has_mark, host.paste().is_some_and(|t| !t.is_empty()), &theme));
        self.touched(text, id, now);
        self.mark_popup();
        self.hover(now);
    }
    fn mark_popup(&mut self) { if let Some(r) = self.popup.as_ref().map(Popup::rect) { self.mark(r); } }
    fn close_popup(&mut self) { self.mark_popup(); self.popup = None; }
    pub fn has_popup(&self) -> bool { self.popup.is_some() }
    /// Where a word of the small menu is, in pixels. For tests.
    #[doc(hidden)]
    pub fn popup_word(&self, words: &str) -> Option<Px> { self.popup.as_ref()?.word_rect(words).map(|r| self.px(r)) }

    /// True when the small menu took it. Anything done beside it closes it, and then does its own work.
    fn in_popup(&mut self, text: &Text, host: &mut dyn Host, input: &Input, now: Ms, out: &mut Reply<A>) -> bool {
        let s = self.scale;
        let Some(m) = &mut self.popup else { return false };
        let at = |x: i32, y: i32| ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
        let mut spoiled = vec![];
        match *input {
            Input::Move { x, y } => { let p = at(x, y); self.mouse = Some(p); light(&mut m.tree, Some(p), &mut spoiled); }
            Input::Leave => { self.mouse = None; light(&mut m.tree, None, &mut spoiled); }
            Input::Down { x, y, .. } if m.holds(at(x, y)) => { let p = at(x, y); self.mouse = Some(p); light(&mut m.tree, Some(p), &mut spoiled); m.pressed = m.word_at(p); }
            Input::Up { x, y } => {
                let p = at(x, y);
                self.mouse = Some(p);
                let Some(word) = m.pressed.take().filter(|w| m.word_at(p) == Some(*w)) else { return true };
                self.close_popup();
                // The same as with the keys, so undo and what a field lets in are the same too.
                let key = Key::Char(match word { Word::Cut => 'X', Word::Copy => 'C', Word::Paste => 'V' });
                self.key(text, host, key, Mods { ctrl: true, ..Mods::default() }, now, out);
                self.hover(now);
            }
            Input::Menu { x, y } if m.holds(at(x, y)) => {}
            // Esc closes only the small menu.
            Input::Key(Key::Esc | Key::Enter, _) => { self.close_popup(); self.hover(now); }
            _ => { self.close_popup(); return false; }
        }
        for r in spoiled { self.mark(r); }
        true
    }

    fn rule(&self, id: Id) -> Option<Rule> { self.field(id).filter(|f| matches!(f.takes, Takes::Text(_))).map(|f| Rule { most: f.most, has_lines: f.has_lines, digits_only: f.digits_only }) }
    fn changed(&mut self, text: &Text, id: Id, now: Ms, out: &mut Vec<A>) {
        let Some(words) = self.fields.get_mut(&id).map(|e| { e.told = e.text.clone(); e.text.clone() }) else { return };
        if let Some(Takes::Text(t)) = self.field(id).map(|f| f.takes.clone()) { out.push((t.typed)(id, words)); }
        self.touched(text, id, now);
    }
    /// The caret moved, or the words changed.
    fn touched(&mut self, text: &Text, id: Id, now: Ms) { self.blink = now; self.place(text, false); if let Some(r) = self.field_at(id) { self.mark(r); } }

    fn blur(&mut self, out: &mut Vec<A>) {
        let Some(id) = self.focus.take() else { return };
        self.close_popup();
        self.says = None;
        match self.field(id).map(|f| f.takes.clone()) { Some(Takes::Text(t)) => out.extend(t.left.map(|l| l(id))), Some(Takes::Keys(k)) => out.push((k.turned)(id, KeyTold::Stop)), None => {} }
        if let Some(e) = self.fields.get_mut(&id) { e.from = e.caret; e.by = 0.0; }
        if let Some(r) = self.rect(id) { self.mark(r); }
    }
    fn rect(&self, id: Id) -> Option<Rect> { self.field_at(id).or_else(|| self.root.as_ref()?.all().into_iter().find(|e| e.id == Some(id)).map(|e| e.laid.at)) }
    /// Takes the keyboard away from a field, as when the caller is done with it.
    pub fn leave_field(&mut self, text: &Text) -> Vec<A> { let mut out = vec![]; self.blur(&mut out); self.place(text, false); out }
    pub fn focus_field(&mut self, text: &Text, id: impl Into<Id>, now: Ms) -> Vec<A> { let mut out = vec![]; self.take_focus(text, id.into(), now, &mut out); out }
    fn take_focus(&mut self, text: &Text, id: Id, now: Ms, out: &mut Vec<A>) {
        if self.focus == Some(id) { return; }
        self.blur(out);
        let Some(r) = self.rect(id) else { return };
        self.focus = Some(id);
        self.blink = now;
        match self.field(id).map(|f| f.takes.clone()) { Some(Takes::Text(t)) => out.extend(t.got.map(|g| g(id))), Some(Takes::Keys(k)) => { self.says = Some("press keys"); out.push((k.turned)(id, KeyTold::Start)); } None => {} }
        self.mark(r);
        self.place(text, false);
    }

    fn down(&mut self, text: &Text, p: (f32, f32), clicks: u8, shift: bool, now: Ms, out: &mut Vec<A>) {
        if let Some((id, is_field, thumb)) = self.bar_at(p.0, p.1) {
            if thumb.holds(thumb.x, p.1) { let grab = p.1 - thumb.y; self.drag = Some(if is_field { Drag::FieldThumb { id, grab } } else { Drag::Thumb { id, grab } }); }
            return;
        }
        let Some(root) = &self.root else { return };
        let hit = under(root, p.0, p.1, &|e| e.on.is_some() || matches!(e.kind, Kind::Field(_) | Kind::Slider(_)));
        if let Some(El { kind: Kind::Slider(s), laid, .. }) = hit {
            let (id, moved, x) = (s.id, s.moved, knob_at(laid.at, s.value as f32));
            // Taken by the knob it stays under the pointer as it is; a click beside it brings it there.
            let grab = if (p.0 - x).abs() <= KNOB { p.0 - x } else { 0.0 };
            let value = if grab != 0.0 { s.value } else { value_at(laid.at, p.0) };
            self.blur(out);
            out.push(moved(id, value));
            self.drag = Some(Drag::Slide { id, grab, value });
            return;
        }
        let field = hit.and_then(|e| match &e.kind { Kind::Field(f) => Some((f.id, matches!(f.takes, Takes::Text(_)))), _ => None });
        let on = hit.and_then(|e| e.on.clone());
        if let Some((id, is_text)) = field {
            let had = self.focus == Some(id);
            self.take_focus(text, id, now, out);
            if !is_text { if had { self.says = Some("press keys"); self.touched(text, id, now); } return; }
            if let (Some(to), Some(e)) = (self.byte_at(id, p), self.fields.get_mut(&id)) {
                match clicks { 0 | 1 => { e.go(to, shift && had); self.drag = Some(Drag::Marking); } 2 => e.mark_word(to), _ => { let l = e.block.as_ref().map(|(_, b)| { let l = &b.lines[line_at(b, to)]; (l.start, l.end) }); if let Some((a, b)) = l { e.from = a; e.caret = b; } } }
            }
            self.touched(text, id, now);
            return;
        }
        // Clicked beside the field: that is when what was typed is kept, before the click does its own work.
        self.blur(out);
        self.pressed = on.clone();
        self.press(on);
    }
    fn press(&mut self, on: Option<A>) {
        let Some(mut root) = self.root.take() else { return };
        let mut spoiled = vec![];
        each(&mut root, &mut |e| { let is_down = on.is_some() && e.on == on && e.laid.is_over; if e.laid.is_down != is_down { e.laid.is_down = is_down; if matches!(&e.kind, Kind::Box(s, _) if s.down.is_some()) { spoiled.push(e.laid.at); } } });
        self.root = Some(root);
        for r in spoiled { self.mark(r); }
    }

    fn hover(&mut self, now: Ms) {
        let Some(mut root) = self.root.take() else { return };
        let mut spoiled = vec![];
        // Under the small menu nothing lights up.
        let mouse = self.mouse.filter(|_| self.popup.is_none());
        light(&mut root, mouse, &mut spoiled);
        self.root = Some(root);
        let mut tip = mouse.and_then(|p| self.tip_at(p));
        if tip.is_some() && tip == self.quiet { tip = None; } else { self.quiet = None; }
        for r in spoiled { self.mark(r); }
        if self.tip_since.as_ref().map(|t| &t.0) != tip.as_ref() { self.tip_since = if self.pressed.is_some() { None } else { tip.map(|t| (t, now)) }; }
    }

    fn tip_at(&self, p: (f32, f32)) -> Option<Tip> { under(self.root.as_ref()?, p.0, p.1, &|e| e.tip.is_some()).and_then(|e| e.tip.clone()) }

    fn slider(&self, id: Id) -> Option<(&Slider<A>, Rect)> { self.root.as_ref()?.all().into_iter().find_map(|e| match &e.kind { Kind::Slider(s) if s.id == id => Some((s, e.laid.at)), _ => None }) }
    fn dragged(&mut self, text: &Text, p: (f32, f32), out: &mut Vec<A>) {
        match self.drag {
            Some(Drag::Thumb { id, grab }) => {
                let Some(e) = self.scroller(id) else { return };
                let (r, tall) = (e.laid.at, e.laid.tall);
                let Some((_, thumb)) = bar(r, tall, 0.0) else { return };
                self.scroll_to(text, id, (p.1 - grab - r.y) * (tall - r.h) / (r.h - thumb.h).max(1.0));
            }
            Some(Drag::FieldThumb { id, grab }) => {
                let Some((r, tall)) = self.field_view(id) else { return };
                let Some((_, thumb)) = bar(r, tall, 0.0) else { return };
                if let Some(e) = self.fields.get_mut(&id) { e.by = ((p.1 - grab - r.y) * (tall - r.h) / (r.h - thumb.h).max(1.0)).clamp(0.0, tall - r.h); }
                if let Some(r) = self.field_at(id) { self.mark(r); }
            }
            Some(Drag::Marking) => {
                let Some(id) = self.focus else { return };
                if let (Some(to), Some(e)) = (self.byte_at(id, p), self.fields.get_mut(&id)) { if to != e.caret { e.go(to, true); let now = self.blink; self.touched(text, id, now); } }
            }
            Some(Drag::Slide { id, grab, value }) => {
                let Some((s, r)) = self.slider(id) else { return };
                let to = value_at(r, p.0 - grab);
                if to != value { out.push((s.moved)(id, to)); self.drag = Some(Drag::Slide { id, grab, value: to }); }
            }
            None => {}
        }
    }

    fn scroller(&self, id: Id) -> Option<&El<A>> { self.root.as_ref()?.all().into_iter().find(|e| matches!(&e.kind, Kind::Scroll { id: i, .. } if *i == id)) }
    fn scroll_to(&mut self, text: &Text, id: Id, to: f32) {
        let was = self.scrolled.get(&id).copied().unwrap_or(0.0);
        self.scrolled.insert(id, to);
        self.place(text, false);
        if (self.scrolled.get(&id).copied().unwrap_or(0.0) - was).abs() > 0.001 { if let Some(r) = self.scroller(id).map(|e| e.laid.at) { self.mark(r); } }
    }
    /// How far a list is scrolled, in units of 1/96 inch.
    pub fn scrolled(&self, id: impl Into<Id>) -> f32 { self.scrolled.get(&id.into()).copied().unwrap_or(0.0) }
    /// Forgets how far a list was scrolled, as when it shows something else.
    pub fn to_top(&mut self, text: &Text, id: impl Into<Id>) { self.scroll_to(text, id.into(), 0.0); }

    fn wheel(&mut self, text: &Text, p: (f32, f32), by: f32, now: Ms) {
        // The innermost list that can still go that way. One at its end hands the wheel on.
        let mut ids = vec![];
        if let Some(root) = &self.root { scrollers(root, p, &mut ids); }
        for (id, is_field) in ids.into_iter().rev() {
            let (tall, high, was) = if is_field { match self.field_view(id) { Some((r, tall)) => (tall, r.h, self.fields[&id].by), None => continue } } else { match self.scroller(id) { Some(e) => (e.laid.tall, e.laid.at.h, self.scrolled(id)), None => continue } };
            let to = (was - by * NOTCH).clamp(0.0, (tall - high).max(0.0));
            if (to - was).abs() < 0.01 { continue; }
            if is_field { if let Some(e) = self.fields.get_mut(&id) { e.by = to; } if let Some(r) = self.field_at(id) { self.mark(r); } } else { self.scroll_to(text, id, to); }
            break;
        }
        self.hover(now);
    }
    /// The scroll bar under a point: whose it is, whether that is a field, and the thumb.
    fn bar_at(&self, x: f32, y: f32) -> Option<(Id, bool, Rect)> {
        let mut ids = vec![];
        scrollers(self.root.as_ref()?, (x, y), &mut ids);
        ids.into_iter().rev().find_map(|(id, is_field)| {
            let (r, tall, by) = if is_field { let (r, tall) = self.field_view(id)?; (r, tall, self.fields[&id].by) } else { let e = self.scroller(id)?; (e.laid.at, e.laid.tall, self.scrolled(id)) };
            bar(r, tall, by).filter(|b| b.0.holds(x, y)).map(|b| (id, is_field, b.1))
        })
    }
    /// The part of a field of many lines that scrolls, and how high its words are.
    fn field_view(&self, id: Id) -> Option<(Rect, f32)> { let f = self.field(id).filter(|f| f.has_lines)?; let r = scroll_rect(f, self.field_at(id)?); Some((r, self.fields.get(&id)?.block.as_ref()?.1.height)) }

    fn byte_at(&self, id: Id, p: (f32, f32)) -> Option<usize> {
        let (f, r, e) = (self.field(id)?, self.field_at(id)?, self.fields.get(&id)?);
        let (_, b) = e.block.as_ref()?;
        let (x, y) = words_at(f, r, e);
        let l = b.lines.iter().rposition(|l| p.1 >= y + l.top).unwrap_or(0);
        let line = &b.lines[l];
        let to = line.at_x(p.0 - x);
        // Right of a line that was broken off, the caret would show at the start of the next.
        Some(if l + 1 < b.lines.len() && to == b.lines[l + 1].start && to > line.start { e.step(to, false) } else { to })
    }

    fn key(&mut self, text: &Text, host: &mut dyn Host, k: Key, m: Mods, now: Ms, out: &mut Reply<A>) {
        let takes = self.focus.and_then(|id| self.field(id)).map(|f| (f.id, f.takes.clone(), f.has_lines));
        if let Some((id, Takes::Keys(told), _)) = &takes {
            let combo = match k { Key::Esc => { self.blur(&mut out.actions); return; } Key::Held => return, Key::Back | Key::Delete => Some(String::new()), _ => host.combo(m, k) };
            match combo { Some(c) => { out.actions.push((told.pressed)(*id, c)); self.blur(&mut out.actions); } None => { self.says = Some("use two + a key"); self.touched(text, *id, now); } }
            return;
        }
        if k == Key::Esc { out.close = true; return; }
        if k == Key::Tab && !m.ctrl && !m.alt { self.next_field(text, m.shift, now, &mut out.actions); return; }
        let Some((id, _, has_lines)) = takes else {
            if let (Some(id), Key::Space | Key::Enter) = (self.focus, k) { if let Some(a) = self.root.as_ref().and_then(|r| r.all().into_iter().find(|e| e.id == Some(id)).and_then(|e| e.on.clone())) { if k == Key::Space { out.actions.push(a); } } return; }
            match k { Key::PageDown | Key::PageUp | Key::Down | Key::Up if self.focus.is_none() => { let high = self.scroller(PANEL).map_or(0.0, |e| e.laid.at.h); let by = match k { Key::PageDown => high, Key::PageUp => -high, Key::Down => 16.0, _ => -16.0 }; self.scroll_to(text, PANEL, self.scrolled(PANEL) + by); self.hover(now); } _ => {} }
            return;
        };
        let Some(rule) = self.rule(id) else { return };
        let high = self.field_view(id).map_or(0.0, |v| v.0.h);
        let Some(e) = self.fields.get_mut(&id) else { return };
        let (a, b) = e.marked();
        let has_mark = a != b;
        let mut is_changed = false;
        match k {
            Key::Char('A') if m.ctrl && !m.alt => e.mark_all(),
            Key::Char('C') if m.ctrl && !m.alt => { if has_mark { host.copy(&e.text[a..b]); } return; }
            Key::Char('X') if m.ctrl && !m.alt => if has_mark && host.copy(&e.text[a..b]) { is_changed = e.delete(true, false); },
            Key::Char('V') if m.ctrl && !m.alt => if let Some(t) = host.paste() { is_changed = e.insert(&t, rule, false); },
            Key::Char('Z') if m.ctrl && !m.alt => is_changed = e.undo(m.shift),
            Key::Char('Y') if m.ctrl && !m.alt => is_changed = e.undo(true),
            Key::Back => is_changed = e.delete(true, m.ctrl), Key::Delete => is_changed = e.delete(false, m.ctrl),
            Key::Enter if !has_lines => { out.actions.extend(self.field(id).and_then(|f| f.enter.clone())); return; }
            Key::Enter => if has_lines { is_changed = e.insert("\n", rule, false); },
            Key::Left | Key::Right => { let is_on = k == Key::Right; let to = if has_mark && !m.shift { if is_on { b } else { a } } else if m.ctrl { e.word(e.caret, is_on) } else { e.step(e.caret, is_on) }; e.go(to, m.shift); }
            Key::Home | Key::End | Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                let n = e.line();
                let Some((_, b)) = &e.block else { return };
                let to = match k {
                    Key::Home if m.ctrl => 0, Key::End if m.ctrl => e.text.len(), Key::Home => b.lines[n].start,
                    // The last place of a line that was broken off is before its space.
                    Key::End => { let end = b.lines[n].end; if n + 1 < b.lines.len() && b.lines[n + 1].start == end && end > b.lines[n].start { e.step(end, false) } else { end } }
                    _ => {
                        if !has_lines { return; }
                        let by = if matches!(k, Key::PageUp | Key::PageDown) { (high / b.lines[n].height).floor().max(1.0) as isize } else { 1 } * if matches!(k, Key::Up | Key::PageUp) { -1 } else { 1 };
                        let to = n as isize + by;
                        if to < 0 { 0 } else if to >= b.lines.len() as isize { e.text.len() } else { b.lines[to as usize].at_x(b.lines[n].x_of(e.caret)) }
                    }
                };
                e.go(to, m.shift);
            }
            _ => return,
        }
        if is_changed { self.changed(text, id, now, &mut out.actions); } else { self.touched(text, id, now); }
    }

    fn next_field(&mut self, text: &Text, is_back: bool, now: Ms, out: &mut Vec<A>) {
        let Some(root) = &self.root else { return };
        let all: Vec<Id> = root.all().iter().filter_map(|e| match &e.kind { Kind::Field(f) => Some(f.id), _ if e.has_keys => e.id, _ => None }).collect();
        if all.is_empty() { return; }
        let to = match self.focus.and_then(|id| all.iter().position(|i| *i == id)) { None => if is_back { all.len() - 1 } else { 0 }, Some(n) => (n + if is_back { all.len() - 1 } else { 1 }) % all.len() };
        self.take_focus(text, all[to], now, out);
        if let Some(e) = self.fields.get_mut(&all[to]) { e.mark_all(); }
        self.show(text, all[to]);
    }
    /// Scrolls so that it can be seen.
    fn show(&mut self, text: &Text, id: Id) {
        let (Some(r), Some(v)) = (self.rect(id), self.scroller(PANEL).map(|e| e.laid.at)) else { return };
        let by = if r.y < v.y { r.y - v.y - 10.0 } else if r.y + r.h > v.y + v.h { r.y + r.h - v.y - v.h + 10.0 } else { return };
        self.scroll_to(text, PANEL, self.scrolled(PANEL) + by);
    }

    // ---- Tips, time and drawing ----

    /// The tip to show now. It goes when the pointer leaves, something is clicked, or after a while.
    pub fn tip(&self, now: Ms) -> Option<ShownTip> {
        let (t, since) = self.tip_since.as_ref()?;
        let (x, y) = self.mouse?;
        (now - since >= t.after_ms && now - since < t.after_ms + t.for_ms).then(|| ShownTip { text: t.text.clone(), most: t.most, x: (x * self.scale) as i32, y: ((y + 19.0) * self.scale) as i32 })
    }
    /// The caret, in pixels, for the window of an input method.
    pub fn caret(&self) -> Option<Px> { let id = self.focus?; let (f, r, e) = (self.field(id)?, self.field_at(id)?, self.fields.get(&id)?); matches!(f.takes, Takes::Text(_)).then(|| self.px(caret_rect(f, r, e))) }
    /// In how many milliseconds `draw` and `tip` have something new, or None: not until something happens.
    pub fn next(&self, now: Ms) -> Option<Ms> {
        self.root.as_ref()?;
        let mut all = vec![];
        if self.moves(now) || self.was_moving { all.push(15); }
        if self.dirty.is_some() { all.push(0); }
        if self.caret().is_some() { all.push(BLINK - (now - self.blink).rem_euclid(BLINK)); }
        if let Some((t, since)) = &self.tip_since { all.extend([t.after_ms, t.after_ms + t.for_ms].into_iter().map(|n| since + n - now).filter(|n| *n > 0)); }
        all.into_iter().min()
    }
    fn moves(&self, now: Ms) -> bool { self.opened.is_some_and(|o| now - o < 380) || self.turning.is_some_and(|t| now - t < 2600) }

    /// Draws what changed since the last time into a premultiplied BGRA buffer of `size()`, and returns where; None: nothing did, and the window needs nothing.
    /// `is_new`: the buffer holds nothing yet.
    pub fn draw(&mut self, text: &Text, px: &mut [u8], is_new: bool, now: Ms) -> Option<Px> {
        let (w, h) = self.size();
        self.root.as_ref()?;
        let slide = self.opened.filter(|_| self.slides).map_or(1.0, |o| (now - o).max(0) as f32);
        let is_sliding = slide != 1.0 && slide < 170.0;
        let moves = self.moves(now);
        if is_new || is_sliding { self.dirty = Some(Px::new(0, 0, w, h)); }
        if moves || self.was_moving {
            if self.slides && self.opened.is_some_and(|o| now - o < 250) { self.spoil(); }
            let mut spoiled = vec![];
            for e in self.root.as_ref()?.all() { if matches!(&e.kind, Kind::Shape(Shape::Unwinding { .. })) || matches!(&e.kind, Kind::Box(s, _) if s.grows) { spoiled.push(e.laid.at); } }
            for r in spoiled { self.mark(r); }
        }
        self.was_moving = moves;
        if !moves { self.opened = None; }
        let is_lit = (now - self.blink).div_euclid(BLINK) % 2 == 0;
        if is_lit != self.was_lit { self.was_lit = is_lit; if let Some(id) = self.focus.filter(|_| self.caret().is_some()) { if let (Some(f), Some(r), Some(e)) = (self.field(id), self.field_at(id), self.fields.get(&id)) { let c = caret_rect(f, r, e); self.mark(c); } } }
        let d = self.dirty.take()?.and(Px::new(0, 0, w, h));
        if d.is_empty() { return None; }
        let mut to = Canvas::new(px, w, h);
        to.push(d);
        to.wipe();
        let ease = |ms: f32, all: f32| 1.0 - (1.0 - (ms / all).clamp(0.0, 1.0)).powi(3);
        let dy = if is_sliding { (-14.0 * (1.0 - ease(slide, 170.0)) * self.scale).round() as i32 } else { 0 };
        let grown = self.opened.map_or(1.0, |o| ease((now - o) as f32, 380.0));
        let turned = self.turning.map_or(1.0, |t| ease((now - t).max(0) as f32, 2600.0));
        let mut b = Brush { to, text, scale: self.scale, dy, grown, turned, scrolled: &self.scrolled, fields: &self.fields, focus: self.focus, says: self.says, is_lit };
        b.el(self.root.as_ref()?);
        if let Some(m) = &self.popup { b.el(&m.tree); }
        if is_sliding { b.to.fade(ease(slide, 150.0)); }
        Some(d)
    }
}

/// Draws a tree without a window, as it first shows: width, height and the pixels. For pictures and tests.
pub fn picture<A: Clone + PartialEq>(text: &Text, el: &El<A>, scale: f32) -> (i32, i32, Vec<u8>) {
    let mut v = View::new(scale);
    v.set(text, el.clone(), 0);
    let (w, h) = v.size();
    let mut px = vec![0; (w * h * 4) as usize];
    v.draw(text, &mut px, true, 0);
    (w, h, px)
}

/// The look of a tip, for a window of its own.
pub fn tip_box<A>(words: &str, most: f32, theme: &Theme) -> El<A> {
    let mut t = text(words, theme.text, 12.0);
    if let Kind::Text { wraps, .. } = &mut t.kind { *wraps = true; }
    boxed(t, Skin { back: theme.back, line: theme.line, edge: Edges::all(1.0), round: [4.0; 4], pad: Edges::new(9.0, 5.0, 9.0, 6.0), ..Skin::default() }).most(most)
}

fn each<A>(e: &mut El<A>, f: &mut dyn FnMut(&mut El<A>)) { f(e); for c in e.children_mut() { each(c, f); } }
/// The deepest and topmost element at a point that `wants`.
pub(crate) fn under<'a, A>(e: &'a El<A>, x: f32, y: f32, wants: &dyn Fn(&El<A>) -> bool) -> Option<&'a El<A>> {
    if matches!(e.kind, Kind::Scroll { .. }) && !e.laid.at.holds(x, y) { return None; }
    for c in e.children().into_iter().rev() { if let Some(f) = under(c, x, y, wants) { return Some(f); } }
    (e.laid.at.holds(x, y) && wants(e)).then_some(e)
}
fn scrollers<A>(e: &El<A>, p: (f32, f32), out: &mut Vec<(Id, bool)>) {
    match &e.kind { Kind::Scroll { id, .. } => { if !e.laid.at.holds(p.0, p.1) { return; } out.push((*id, false)); } Kind::Field(f) if f.has_lines && e.laid.at.holds(p.0, p.1) => out.push((f.id, true)), _ => {} }
    for c in e.children() { scrollers(c, p, out); }
}
/// Tells each element whether the pointer is on it, or on something in it.
fn light<A>(e: &mut El<A>, p: Option<(f32, f32)>, spoiled: &mut Vec<Rect>) {
    let on = p.is_some_and(|p| e.laid.at.holds(p.0, p.1));
    let p = if matches!(e.kind, Kind::Scroll { .. }) && !on { None } else { p };
    if e.laid.is_over != on { e.laid.is_over = on; if matches!(&e.kind, Kind::Box(s, _) if s.over.is_some()) { spoiled.push(e.laid.at); } }
    for c in e.children_mut() { light(c, p, spoiled); }
}

/// Lays out the words of a field, and scrolls so that the caret can be seen.
fn lay_field<A>(t: &Text, f: &Field<A>, e: &mut Edit, at: Rect, has_keys: bool) {
    let r = at.less(f.edges());
    let lay = |w: f32| t.lay(&[Span { text: e.text.clone(), color: Color::WHITE, size: 12.0, face: Face::Plain }], w, f.has_lines, false);
    let is_same = matches!(&e.block, Some((w, _)) if *w == r.w);
    if !is_same {
        let mut b = lay(r.w);
        // The bar takes the space inside first.
        if f.has_lines && b.height > scroll_rect(f, at).h + 0.01 { b = lay((r.w - BAR).max(0.0)); }
        e.block = Some((r.w, b));
    }
    let Some((_, b)) = &e.block else { return };
    if f.has_lines {
        let high = scroll_rect(f, at).h;
        if has_keys && !is_same || has_keys { let l = &b.lines[line_at(b, e.caret)]; if l.top < e.by { e.by = l.top; } else if l.top + l.height > e.by + high { e.by = l.top + l.height - high; } }
        e.by = e.by.clamp(0.0, (b.height - high).max(0.0));
    } else {
        let x = b.lines[0].x_of(e.caret);
        if has_keys { if x < e.by { e.by = x; } else if x + 1.0 > e.by + r.w { e.by = x + 1.0 - r.w; } }
        e.by = e.by.clamp(0.0, (b.width + 1.0 - r.w).max(0.0));
    }
}
/// Where the words of a field of many lines scroll.
pub(crate) fn scroll_rect<A>(f: &Field<A>, at: Rect) -> Rect { let e = f.edges(); at.less(Edges::new(1.0, e.t, 1.0, e.b)) }
/// Where the first letter of a field goes.
pub(crate) fn words_at<A>(f: &Field<A>, at: Rect, e: &Edit) -> (f32, f32) {
    let r = at.less(f.edges());
    if f.has_lines { return (r.x, r.y - e.by); }
    let wide = e.block.as_ref().map_or(0.0, |b| b.1.width);
    (r.x - e.by + if f.is_centered { ((r.w - wide) / 2.0).max(0.0) } else { 0.0 }, r.y)
}
pub(crate) fn caret_rect<A>(f: &Field<A>, at: Rect, e: &Edit) -> Rect {
    let (x, y) = words_at(f, at, e);
    let Some((_, b)) = &e.block else { return Rect::new(x, y, 1.0, 16.0) };
    let l = &b.lines[line_at(b, e.caret)];
    Rect::new(x + l.x_of(e.caret), y + l.top, 1.0, l.height)
}
