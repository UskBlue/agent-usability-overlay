//! Pictures of trees: the rows of buttons, each with and without words, and the one menu that is open.
use overlay_menus::{Facts, MenuAction};
use overlay_model::time::Ms;
use overlay_platform::{Face, Pixels};
use overlay_ui::*;

/// A view with the picture it last drew.
pub struct Drawn<A> { pub view: View<A>, px: Vec<u8>, size: (i32, i32) }
impl<A: Clone + PartialEq> Drawn<A> {
    pub fn new(scale: f32) -> Self { Drawn { view: View::new(scale), px: vec![], size: (0, 0) } }
    /// The new picture, or None while it is the same.
    pub fn draw(&mut self, text: &Text, now: Ms) -> Option<Pixels> {
        let size = self.view.size();
        let is_new = size != self.size || self.px.is_empty();
        if is_new { self.size = size; self.px.clear(); self.px.resize((size.0.max(0) * size.1.max(0) * 4) as usize, 0); }
        let is_changed = self.view.draw(text, &mut self.px, is_new, now).is_some();
        (is_new && !self.px.is_empty() || is_changed).then(|| self.pixels())
    }
    pub fn pixels(&self) -> Pixels { Pixels::new(self.size.0.max(0), self.size.1.max(0), self.px.clone()).unwrap_or_default() }
}

/// One row of buttons.
pub struct Strip { pub full: Drawn<BarAction>, pub tight: Drawn<BarAction>, has_tight: bool, usual: Option<i32>, face: Face }
impl Strip {
    pub fn new(scale: f32) -> Self { Strip { full: Drawn::new(scale), tight: Drawn::new(scale), has_tight: false, usual: None, face: Face::default() } }
    /// `usual`: how wide it is with its usual words, while it says others.
    pub fn set(&mut self, text: &Text, full: El<BarAction>, tight: El<BarAction>, usual: Option<i32>, now: Ms) {
        self.has_tight = full != tight;
        self.usual = usual;
        self.full.view.set(text, full, now);
        self.tight.view.set(text, tight, now);
    }
    pub fn draw(&mut self, text: &Text, now: Ms) -> Option<Face> {
        let (full, tight) = (self.full.draw(text, now), self.tight.draw(text, now));
        if let Some(p) = full { self.face.full = p; } else if self.full.view.size().0 <= 0 { self.face.full = Pixels::default(); }
        if let Some(p) = tight.filter(|_| self.has_tight) { self.face.tight = Some(p); }
        if !self.has_tight { self.face.tight = None; } else if self.face.tight.is_none() { self.face.tight = Some(self.tight.pixels()); }
        self.face.usual_width = self.usual;
        Some(self.face.clone())
    }
    pub fn next(&self, now: Ms) -> Option<Ms> { [self.full.view.next(now), self.tight.view.next(now)].into_iter().flatten().min() }
}

pub enum Body { List(Drawn<ListAction>), Menu(Drawn<MenuAction>), Bar(Drawn<BarAction>) }
pub enum Did { List(ListAction), Menu(MenuAction), Bar(BarAction) }

macro_rules! each { ($body:expr, $d:ident => $do:expr) => { match $body { Body::List($d) => $do, Body::Menu($d) => $do, Body::Bar($d) => $do } } }

/// The open menu. `menu` is None for the one of the right mouse button.
pub struct Sheet { pub menu: Option<Menu>, pub body: Body, /** What it was drawn for. */ pub facts: Facts }
impl Sheet {
    pub fn draw(&mut self, text: &Text, now: Ms) -> Option<Pixels> { each!(&mut self.body, d => d.draw(text, now)) }
    pub fn next(&self, now: Ms) -> Option<Ms> { each!(&self.body, d => d.view.next(now)) }
    pub fn tip(&self, now: Ms) -> Option<ShownTip> { each!(&self.body, d => d.view.tip(now)) }
    /// Whether it can be taken there, to drag it off its button.
    pub fn is_free(&self) -> bool { self.menu.is_some() && each!(&self.body, d => d.view.is_free()) }
    /// Whether something in it has the keyboard: a text field, or a box for keys.
    pub fn has_focus(&self) -> bool { each!(&self.body, d => d.view.focused().is_some()) }
    pub fn has_lines(&self) -> bool { each!(&self.body, d => d.view.has_lines()) }
    pub fn cursor(&self) -> Cursor { each!(&self.body, d => d.view.cursor()) }
    pub fn caret(&self) -> Option<Px> { each!(&self.body, d => d.view.caret()) }
    /// Cut, Copy and Paste are open in it.
    pub fn has_popup(&self) -> bool { each!(&self.body, d => d.view.has_popup()) }
    pub fn input(&mut self, text: &Text, host: &mut dyn Host, input: Input, now: Ms) -> (Vec<Did>, bool) {
        match &mut self.body {
            Body::List(d) => { let r = d.view.input(text, host, input, now); (r.actions.into_iter().map(Did::List).collect(), r.close) }
            Body::Menu(d) => { let r = d.view.input(text, host, input, now); (r.actions.into_iter().map(Did::Menu).collect(), r.close) }
            Body::Bar(d) => { let r = d.view.input(text, host, input, now); (r.actions.into_iter().map(Did::Bar).collect(), r.close) }
        }
    }
}
