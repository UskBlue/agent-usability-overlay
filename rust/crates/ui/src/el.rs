//! The elements a view is made of, and the ready-made parts of the menus. A tree of them is plain data: it is built anew from the state each
//! time, and `View` lays it out, draws it and turns input into the caller's own actions `A`.
use crate::{layout::Laid, paint::*};

/// A name for what has to be found again in the next tree: a text field, a scrolled list, a button a menu hangs under. The number tells rows apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id(pub &'static str, pub u32);
impl From<&'static str> for Id { fn from(s: &'static str) -> Id { Id(s, 0) } }
impl From<(&'static str, usize)> for Id { fn from(s: (&'static str, usize)) -> Id { Id(s.0, s.1 as u32) } }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align { #[default] Fill, Start, Middle, End }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor { #[default] Arrow, Hand, Beam }
/// The usual font, its half bold, or the font with the icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Face { #[default] Plain, Strong, Signs }

/// Left, top, right, bottom.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Edges { pub l: f32, pub t: f32, pub r: f32, pub b: f32 }
impl Edges {
    pub const fn new(l: f32, t: f32, r: f32, b: f32) -> Edges { Edges { l, t, r, b } }
    pub const fn all(n: f32) -> Edges { Edges::new(n, n, n, n) }
}

/// Words of one look. A text can have several.
#[derive(Debug, Clone, PartialEq)]
pub struct Span { pub text: String, pub color: Color, pub size: f32, pub face: Face }

/// Shows after the pointer rested on something. `most` is where it wraps.
#[derive(Debug, Clone, PartialEq)]
pub struct Tip { pub text: String, pub most: f32, pub after_ms: i64, pub for_ms: i64 }

/// The drawn icons (14 by 14). GitHub's own mark is 16 by 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon { Road, Frames, Baton, Folder, Report, Disk, Arrows, Plus, GitHub }

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// The dial: a faint ring with a part of it filled.
    Ring { percent: f32, color: Color, faint: f32 },
    /// The same, unwinding from full to empty once, from when it first shows.
    Unwinding { color: Color },
    /// A faint, still light behind the ring.
    Glow { color: Color },
    Disc { color: Color },
    /// SVG path data in units of 1/96 inch.
    Path { data: std::borrow::Cow<'static, str>, color: Color, thick: f32, is_round: bool },
    /// The dotted line between a button's words and its arrow.
    Dots { color: Color },
}

/// The look of a box: background, that with the pointer on it and pressed, a line around it, round corners (left top, right top, right bottom, left bottom).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Skin { pub back: Color, pub over: Option<Color>, pub down: Option<Color>, pub line: Color, pub edge: Edges, pub round: [f32; 4], pub pad: Edges, /* grows from the left as a menu opens */ pub grows: bool }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Look {
    /// With a line around it.
    #[default] Box,
    /// Round like a chip, blue once something is in it.
    Chip,
}

/// What a text field tells: each carries the field's id, so one variant of your action can serve all fields.
pub struct Told<A> { /** Each change. */ pub typed: fn(Id, String) -> A, /** The keyboard came to it. */ pub got: Option<fn(Id) -> A>, /** And went away: the time to save. */ pub left: Option<fn(Id) -> A> }
impl<A> Told<A> {
    pub fn new(typed: fn(Id, String) -> A) -> Self { Told { typed, got: None, left: None } }
    pub fn left(mut self, f: fn(Id) -> A) -> Self { self.left = Some(f); self }
    pub fn got(mut self, f: fn(Id) -> A) -> Self { self.got = Some(f); self }
}
impl<A> Clone for Told<A> { fn clone(&self) -> Self { *self } }
impl<A> Copy for Told<A> {}
impl<A> std::fmt::Debug for Told<A> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Told") } }
/// The same functions each time, by contract, so they do not make two trees differ.
impl<A> PartialEq for Told<A> { fn eq(&self, _: &Self) -> bool { true } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTold { /** It has the keyboard: the overlay's own keys must pause. */ Start, /** It no longer has. */ Stop }
/// What a box that takes a key combination tells.
pub struct Keyed<A> { pub turned: fn(Id, KeyTold) -> A, /** Such as "Ctrl+Alt+K", or "" for none. */ pub pressed: fn(Id, String) -> A }
impl<A> Clone for Keyed<A> { fn clone(&self) -> Self { *self } }
impl<A> Copy for Keyed<A> {}
impl<A> std::fmt::Debug for Keyed<A> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Keyed") } }
impl<A> PartialEq for Keyed<A> { fn eq(&self, _: &Self) -> bool { true } }

#[derive(Debug, Clone, PartialEq)]
pub enum Takes<A> { Text(Told<A>), Keys(Keyed<A>) }

/// A text field. While it has the keyboard, what the person typed stands; it is replaced only when the caller's text changes to something else than what was typed.
#[derive(Debug, Clone, PartialEq)]
pub struct Field<A> { pub id: Id, pub text: String, pub hint: &'static str, pub most: usize, pub has_lines: bool, pub is_centered: bool, pub digits_only: bool, pub look: Look, pub theme: Theme, pub takes: Takes<A>, /** What Enter gives, in a field of one line. */ pub enter: Option<A> }

/// A bar with a knob, from 0 to 100. `moved` comes while it is dragged, `set` once it is let go.
#[derive(Debug, Clone)]
pub struct Slider<A> { pub id: Id, pub value: u8, /** A small line on the bar. */ pub mark: Option<f32>, pub theme: Theme, pub moved: fn(Id, u8) -> A, pub set: fn(Id, u8) -> A }
/// The same functions each time, by contract.
impl<A> PartialEq for Slider<A> { fn eq(&self, o: &Self) -> bool { (self.id, self.value, self.mark, self.theme) == (o.id, o.value, o.mark, o.theme) } }

#[derive(Debug, Clone, PartialEq)]
pub enum Kind<A> {
    Text { spans: Vec<Span>, wraps: bool, align: f32 },
    Shape(Shape),
    Icon(Icon, Color),
    Box(Skin, Vec<El<A>>),
    Column(Vec<El<A>>),
    Row(Vec<El<A>>),
    /// All on top of each other.
    Layers(Vec<El<A>>),
    /// From left to right, and on to the next line.
    Wrap(Vec<El<A>>),
    /// Each takes its place at the left or right (`Align::End`) in turn; the last one gets what is left.
    Dock(Vec<El<A>>),
    /// Shares of the width: positive ones are parts, negative ones fixed widths.
    Shares(Vec<(f32, El<A>)>),
    Scroll { id: Id, most: f32, pad: Edges, child: Vec<El<A>> },
    Field(Field<A>),
    Slider(Slider<A>),
}

/// One element. Make it with the functions below, and finish it with its methods.
#[derive(Debug, Clone, PartialEq)]
pub struct El<A> {
    pub kind: Kind<A>, pub margin: Edges, pub width: Option<f32>, pub height: Option<f32>, /** No wider than this. */ pub most: f32, pub ha: Align, pub va: Align,
    pub id: Option<Id>, pub on: Option<A>, pub tip: Option<Tip>, pub cursor: Cursor, /* the Tab key stops at it */ pub(crate) has_keys: bool, pub(crate) laid: Laid,
}

impl<A> El<A> {
    pub fn new(kind: Kind<A>) -> El<A> { El { kind, margin: Edges::default(), width: None, height: None, most: f32::INFINITY, ha: Align::Fill, va: Align::Fill, id: None, on: None, tip: None, cursor: Cursor::Arrow, has_keys: false, laid: Laid::default() } }
    /// Room above it. Replaces its margin.
    pub fn gap(self, top: f32) -> Self { self.margin(0.0, top, 0.0, 0.0) }
    pub fn margin(mut self, l: f32, t: f32, r: f32, b: f32) -> Self { self.margin = Edges::new(l, t, r, b); self }
    pub fn wide(mut self, w: f32) -> Self { self.width = Some(w); self }
    pub fn high(mut self, h: f32) -> Self { self.height = Some(h); self }
    /// No wider than this.
    pub fn most(mut self, w: f32) -> Self { self.most = w; self }
    /// Where it stands from left to right in the room it gets.
    pub fn across(mut self, a: Align) -> Self { self.ha = a; self }
    /// And from top to bottom.
    pub fn down(mut self, a: Align) -> Self { self.va = a; self }
    pub fn id(mut self, id: impl Into<Id>) -> Self { self.id = Some(id.into()); self }
    /// What a click on it gives. Of two in each other, the inner one gets the click.
    pub fn on(mut self, action: A) -> Self { self.on = Some(action); self.cursor = Cursor::Hand; self }
    pub fn tip(mut self, words: impl Into<String>) -> Self { let text = words.into(); self.tip = (!text.is_empty()).then_some(Tip { text, most: 420.0, after_ms: 400, for_ms: 5000 }); self }
    /// One that comes sooner and stays longer.
    pub fn quick_tip(mut self, words: impl Into<String>) -> Self { self = self.tip(words); if let Some(t) = &mut self.tip { t.after_ms = 200; t.for_ms = 20000; } self }
    /// Where the tip wraps, if not at 420.
    pub fn tip_width(mut self, most: f32) -> Self { if let Some(t) = &mut self.tip { t.most = most; } self }
    /// More words on the same line, in another look. For texts only.
    pub fn and(mut self, words: impl Into<String>, color: Color, size: f32) -> Self { if let Kind::Text { spans, .. } = &mut self.kind { spans.push(Span { text: words.into(), color, size, face: Face::Plain }); } self }
    pub fn right(mut self) -> Self { if let Kind::Text { align, .. } = &mut self.kind { *align = 1.0; } self }
    /// The space inside a box, in place of what it had.
    pub fn pad(mut self, l: f32, t: f32, r: f32, b: f32) -> Self { if let Kind::Box(s, _) = &mut self.kind { s.pad = Edges::new(l, t, r, b); } self }

    pub(crate) fn children_mut(&mut self) -> Vec<&mut El<A>> {
        match &mut self.kind {
            Kind::Box(_, c) | Kind::Column(c) | Kind::Row(c) | Kind::Layers(c) | Kind::Wrap(c) | Kind::Dock(c) | Kind::Scroll { child: c, .. } => c.iter_mut().collect(),
            Kind::Shares(c) => c.iter_mut().map(|c| &mut c.1).collect(),
            _ => vec![],
        }
    }
    pub fn children(&self) -> Vec<&El<A>> {
        match &self.kind {
            Kind::Box(_, c) | Kind::Column(c) | Kind::Row(c) | Kind::Layers(c) | Kind::Wrap(c) | Kind::Dock(c) | Kind::Scroll { child: c, .. } => c.iter().collect(),
            Kind::Shares(c) => c.iter().map(|c| &c.1).collect(),
            _ => vec![],
        }
    }
    /// The same tree with other actions, as to put the trees of two enums in one window. Fields can't be carried over: they show as they are, and take nothing.
    pub fn map<B>(self, f: &dyn Fn(A) -> B) -> El<B> {
        let all = |c: Vec<El<A>>| c.into_iter().map(|c| c.map(f)).collect::<Vec<_>>();
        let kind = match self.kind {
            Kind::Text { spans, wraps, align } => Kind::Text { spans, wraps, align }, Kind::Shape(s) => Kind::Shape(s), Kind::Icon(i, c) => Kind::Icon(i, c),
            Kind::Box(s, c) => Kind::Box(s, all(c)), Kind::Column(c) => Kind::Column(all(c)), Kind::Row(c) => Kind::Row(all(c)), Kind::Layers(c) => Kind::Layers(all(c)), Kind::Wrap(c) => Kind::Wrap(all(c)), Kind::Dock(c) => Kind::Dock(all(c)),
            Kind::Shares(c) => Kind::Shares(c.into_iter().map(|(n, c)| (n, c.map(f))).collect()), Kind::Scroll { id, most, pad, child } => Kind::Scroll { id, most, pad, child: all(child) },
            Kind::Slider(s) => return ring(s.value as f32, PICKED, 14.0),
            Kind::Field(x) => { let s = x.look == Look::Chip; let on = s && !x.text.is_empty(); let e = x.edges(); let is_hint = x.text.is_empty(); let mut t = text(if is_hint { x.hint.into() } else { x.text }, if on { Color::WHITE } else if is_hint { x.theme.dim } else { x.theme.text }, 12.0).down(Align::Start); if x.is_centered { t = t.across(Align::Middle); } if let Kind::Text { wraps, .. } = &mut t.kind { *wraps = x.has_lines; }
                let edge = if s { 0.0 } else { 1.0 };
                Kind::Box(Skin { back: if on { PICKED } else { x.theme.raised }, line: x.theme.line, edge: Edges::all(edge), round: [if s { 12.0 } else { 0.0 }; 4], pad: Edges::new(e.l - edge, e.t - edge, e.r - edge, e.b - edge), ..Skin::default() }, vec![t]) }
        };
        El { kind, margin: self.margin, width: self.width, height: self.height, most: self.most, ha: self.ha, va: self.va, id: self.id, on: self.on.map(f), tip: self.tip, cursor: self.cursor, has_keys: self.has_keys, laid: self.laid }
    }
    /// Without actions, for a picture.
    pub fn drop_actions(self) -> El<()> { self.map(&|_| ()) }
    /// This one and all in it. For tests: `el.all().iter().filter_map(|e| e.words())`.
    pub fn all(&self) -> Vec<&El<A>> { let mut out = vec![self]; for c in self.children() { out.extend(c.all()); } out }
    /// The words of a text, or what stands in a field.
    pub fn words(&self) -> Option<String> { match &self.kind { Kind::Text { spans, .. } => Some(spans.iter().map(|s| s.text.as_str()).collect()), Kind::Field(f) => Some(f.text.clone()), _ => None } }
    /// What a click on the element with exactly these words gives, as if a person clicked there. For tests.
    pub fn click(&self, words: &str) -> Option<A> where A: Clone {
        for c in self.children() { if let Some(a) = c.click(words) { return Some(a); } }
        let has = self.on.is_some() && self.all().iter().any(|e| e.words().as_deref() == Some(words));
        has.then(|| self.on.clone()).flatten()
    }
}

// ---- Plain elements ----

/// One line, cut with an ellipsis where it does not fit.
pub fn text<A>(words: impl Into<String>, color: Color, size: f32) -> El<A> { El::new(Kind::Text { spans: vec![Span { text: words.into(), color, size, face: Face::Plain }], wraps: false, align: 0.0 }).down(Align::Middle) }
/// The same in half bold.
pub fn strong<A>(words: impl Into<String>, color: Color, size: f32) -> El<A> { El::new(Kind::Text { spans: vec![Span { text: words.into(), color, size, face: Face::Strong }], wraps: false, align: 0.0 }).down(Align::Middle) }
/// Size 11, on as many lines as it takes.
pub fn wrapped<A>(words: impl Into<String>, color: Color) -> El<A> { El::new(Kind::Text { spans: vec![Span { text: words.into(), color, size: 11.0, face: Face::Plain }], wraps: true, align: 0.0 }).down(Align::Middle) }
pub fn column<A>(children: Vec<El<A>>) -> El<A> { El::new(Kind::Column(children)) }
pub fn row<A>(children: Vec<El<A>>) -> El<A> { El::new(Kind::Row(children)) }
pub fn layers<A>(children: Vec<El<A>>) -> El<A> { El::new(Kind::Layers(children)) }
pub fn wrap<A>(children: Vec<El<A>>) -> El<A> { El::new(Kind::Wrap(children)) }
/// `right` keeps its width, `left` gets the rest and is cut if need be.
pub fn ends<A>(left: El<A>, right: El<A>) -> El<A> { El::new(Kind::Dock(vec![right.across(Align::End), left])) }
pub fn shape<A>(s: Shape, w: f32, h: f32) -> El<A> { El::new(Kind::Shape(s)).wide(w).high(h).down(Align::Middle) }
pub fn icon<A>(icon: Icon, color: Color) -> El<A> { let n = match icon { Icon::Plus => 12.0, Icon::GitHub => 16.0, _ => 14.0 }; El::new(Kind::Icon(icon, color)).wide(n).high(n).down(Align::Middle) }
/// A sign from the icon font, such as an own button has. `size` is mostly 14.
pub fn sign<A>(sign: &str, color: Color, size: f32) -> El<A> { El::new(Kind::Text { spans: vec![Span { text: sign.into(), color, size, face: Face::Signs }], wraps: false, align: 0.0 }).down(Align::Middle) }
/// A box around one element.
pub fn boxed<A>(child: El<A>, skin: Skin) -> El<A> { El::new(Kind::Box(skin, vec![child])) }
/// Nothing, but it takes this much room from top to bottom.
pub fn room<A>(height: f32) -> El<A> { El::new(Kind::Column(vec![])).high(height) }
/// The thin line between two parts of a menu.
pub fn line<A>(theme: &Theme) -> El<A> { El::new(Kind::Box(Skin { back: theme.line, ..Skin::default() }, vec![])).high(1.0) }
/// The dial, 14 wide.
pub fn ring<A>(percent: f32, color: Color, size: f32) -> El<A> { shape(Shape::Ring { percent, color, faint: 0.28 }, size, size) }

// ---- The parts menus are made of ----

/// The panel itself: background, line, round corners and the space inside. The root of every menu.
pub fn menu<A>(child: El<A>, width: f32, theme: &Theme) -> El<A> {
    boxed(child, Skin { back: theme.back, line: theme.line, edge: Edges::all(1.0), round: [10.0; 4], pad: Edges::new(14.0, 12.0, 14.0, 13.0), ..Skin::default() }).wide(width)
}
/// Puts the top on a `menu`. While it hangs under its button, a small handle: dragged by that, or by any place that does nothing, it stays open where it
/// is let go. Then it has its name and a cross, which gives `away`.
pub fn topped<A>(mut menu: El<A>, name: &str, away: Option<A>, theme: &Theme) -> El<A> {
    let top = match away {
        Some(away) => {
            let cross = shape(Shape::Path { data: "M0,0 L8,8 M8,0 L0,8".into(), color: theme.dim, thick: 1.4, is_round: false }, 8.0, 8.0);
            let cross = boxed(cross, Skin { over: Some(theme.raised), down: Some(theme.line), round: [6.0; 4], pad: Edges::all(6.0), ..Skin::default() }).margin(0.0, -4.0, -5.0, -2.0).tip("Close").on(away);
            ends(strong(name, theme.dim, 11.0), cross).margin(0.0, 0.0, 0.0, 7.0)
        }
        None => boxed(room(0.0), Skin { back: theme.line, round: [1.5; 4], ..Skin::default() }).wide(34.0).high(3.0).across(Align::Middle).margin(0.0, -7.0, 0.0, 4.0),
    };
    if let Kind::Box(_, inside) = &mut menu.kind { let all = std::iter::once(top).chain(std::mem::take(inside)).collect(); inside.push(column(all)); }
    menu
}
/// A row that lights up under the pointer. It reaches 7 past both sides, so the words in it stay in line with the others.
pub fn clickable<A>(child: El<A>, theme: &Theme, tip: &str, action: A) -> El<A> {
    boxed(child, Skin { over: Some(theme.raised), down: Some(theme.line), round: [6.0; 4], pad: Edges::new(7.0, 3.0, 7.0, 3.0), ..Skin::default() }).margin(-7.0, 0.0, -7.0, 0.0).tip(tip).on(action)
}
/// A list that scrolls once it is higher than `most`. How far it is scrolled is kept by its id for as long as the menu is open.
pub fn scroll<A>(id: impl Into<Id>, child: El<A>, most: f32) -> El<A> { El::new(Kind::Scroll { id: id.into(), most, pad: Edges::new(7.0, 0.0, 7.0, 0.0), child: vec![child] }).margin(-7.0, 0.0, -7.0, 0.0) }
/// The big blue button, 13 below what is above it.
pub fn go<A>(words: &str, action: A) -> El<A> {
    boxed(strong(words, Color::WHITE, 13.0).across(Align::Middle), Skin { back: PICKED, over: Some(PICKED_LIT), down: Some(PICKED_DOWN), round: [8.0; 4], pad: Edges::new(0.0, 7.0, 0.0, 8.0), ..Skin::default() }).on(action).gap(13.0)
}
/// Words that can be clicked, size 11, such as "change" in blue.
pub fn small<A>(words: &str, color: Color, action: A) -> El<A> { boxed(text(words, color, 11.0), Skin { pad: Edges::new(6.0, 2.0, 6.0, 2.0), ..Skin::default() }).down(Align::Middle).on(action) }
/// A switch: blue with the knob at the right when on, gray with the knob at the left when off. A little larger than it looks, so it is easy to hit.
pub fn switch<A>(is_on: bool, theme: &Theme, action: A) -> El<A> {
    let knob = shape(Shape::Disc { color: if is_on { Color::WHITE } else { theme.dim } }, 12.0, 12.0).margin(2.0, 0.0, 2.0, 0.0).across(if is_on { Align::End } else { Align::Start });
    let track = boxed(knob, Skin { back: if is_on { BLUE } else { theme.line }, round: [8.0; 4], ..Skin::default() }).wide(30.0).high(16.0);
    boxed(track, Skin { pad: Edges::new(6.0, 2.0, 0.0, 2.0), ..Skin::default() }).down(Align::Middle).on(action)
}
/// A white box with a tick, and words. The space bar turns it too.
pub fn check<A>(id: impl Into<Id>, is_on: bool, words: &str, theme: &Theme, action: A) -> El<A> {
    let ink = Color::rgb(0x212121);
    let tick = if is_on { vec![shape(Shape::Path { data: "M2.6,6 L5,8.8 L9.4,2.8".into(), color: ink, thick: 1.8, is_round: false }, 12.0, 12.0)] } else { vec![] };
    let mark = El::new(Kind::Box(Skin { back: Color::WHITE, line: Color::rgb(0x707070), edge: Edges::all(1.0), ..Skin::default() }, tick)).wide(14.0).high(14.0).down(Align::Middle).margin(1.0, 0.0, 0.0, 0.0);
    let mut e = row(vec![mark, text(words, theme.text, 12.0).margin(5.0, 0.0, 0.0, 0.0)]).across(Align::Start).id(id).on(action);
    e.has_keys = true;
    e
}
/// The headings of a menu with more than one page: put them in a `row`.
pub fn tab<A>(words: &str, is_on: bool, theme: &Theme, action: A) -> El<A> {
    let w = if is_on { strong(words, theme.text, 12.0) } else { text(words, theme.dim, 12.0) };
    boxed(w, Skin { line: if is_on { BLUE } else { Color::CLEAR }, edge: Edges::new(0.0, 0.0, 0.0, 2.0), pad: Edges::new(0.0, 0.0, 0.0, 5.0), ..Skin::default() }).margin(0.0, 0.0, 18.0, 0.0).on(action)
}
/// One choice of several, blue when picked.
pub fn chip<A>(words: &str, is_on: bool, theme: &Theme, action: A) -> El<A> {
    boxed(text(words, if is_on { Color::WHITE } else { theme.text }, 12.0), Skin { back: if is_on { PICKED } else { theme.raised }, round: [12.0; 4], pad: Edges::new(11.0, 3.0, 11.0, 4.0), ..Skin::default() }).margin(0.0, 0.0, 6.0, 6.0).on(action)
}
/// A label with chips under it, 11 below what is above. Chips get a tip with `.quick_tip(..)`.
pub fn pick<A>(label: &str, chips: Vec<El<A>>, theme: &Theme) -> El<A> { column(vec![text(label, theme.dim, 11.0), wrap(chips).margin(0.0, 4.0, 0.0, -6.0)]).gap(11.0) }

/// A label, and a field of several lines under it, 11 below what is above.
pub fn text_box<A>(id: impl Into<Id>, label: &str, words: &str, height: f32, theme: &Theme, told: Told<A>) -> El<A> { long_box(id, label, words, 1500, height, theme, told) }
/// The same, for at most `most` letters.
pub fn long_box<A>(id: impl Into<Id>, label: &str, words: &str, most: usize, height: f32, theme: &Theme, told: Told<A>) -> El<A> { labelled(label, field(id, words, theme, told).lines(most).high(height), theme) }
/// A label, and a field of one line, at most `most` letters long.
pub fn line_box<A>(id: impl Into<Id>, label: &str, words: &str, most: usize, theme: &Theme, told: Told<A>) -> El<A> { let mut f = field(id, words, theme, told); if let Kind::Field(x) = &mut f.kind { x.most = most; } labelled(label, f, theme) }
fn labelled<A>(label: &str, field: El<A>, theme: &Theme) -> El<A> { column(vec![text(label, theme.dim, 11.0), field.margin(0.0, 4.0, 0.0, 0.0)]).gap(11.0) }
/// The field alone.
pub fn field<A>(id: impl Into<Id>, words: &str, theme: &Theme, told: Told<A>) -> El<A> {
    let mut e = El::new(Kind::Field(Field { id: id.into(), text: words.into(), hint: "", most: 1500, has_lines: false, is_centered: false, digits_only: false, look: Look::Box, theme: *theme, takes: Takes::Text(told), enter: None }));
    e.cursor = Cursor::Beam;
    e
}
/// A round field for a number of at most `most` digits, such as "Custom" after the chips. Blue once something is in it.
pub fn number_chip<A>(id: impl Into<Id>, digits: &str, hint: &'static str, most: usize, theme: &Theme, told: Told<A>) -> El<A> {
    let mut e = field(id, digits, theme, told);
    if let Kind::Field(f) = &mut e.kind { f.hint = hint; f.most = most; f.is_centered = true; f.digits_only = true; f.look = Look::Chip; }
    e.wide(66.0).margin(0.0, 0.0, 6.0, 6.0)
}
/// As wide as there is room.
pub fn slider<A>(id: impl Into<Id>, value: u8, mark: Option<f32>, theme: &Theme, moved: fn(Id, u8) -> A, set: fn(Id, u8) -> A) -> El<A> {
    let id = id.into();
    let mut e = El::new(Kind::Slider(Slider { id, value: value.min(100), mark, theme: *theme, moved, set })).high(22.0).id(id);
    e.cursor = Cursor::Hand;
    e
}
/// Shows a key combination. Once clicked it says "press keys" and takes the next one; Backspace turns it off, Esc leaves it as it was.
pub fn key_box<A>(id: impl Into<Id>, shown: &str, theme: &Theme, keyed: Keyed<A>) -> El<A> {
    let mut e = El::new(Kind::Field(Field { id: id.into(), text: shown.into(), hint: "", most: 40, has_lines: false, is_centered: true, digits_only: false, look: Look::Box, theme: *theme, takes: Takes::Keys(keyed), enter: None })).wide(118.0);
    e.cursor = Cursor::Hand;
    e
}
impl<A> El<A> { pub fn lines(mut self, most: usize) -> Self { if let Kind::Field(f) = &mut self.kind { f.has_lines = true; f.most = most; } self } }

/// The part of a two-part button that acts at once. Leave the words empty where there is no room.
pub fn main_part<A>(icon: El<A>, words: &str, theme: &Theme) -> El<A> {
    let mut all = vec![icon];
    if !words.is_empty() { all.push(text(words, theme.text, 12.0).margin(7.0, 0.0, 0.0, 0.0)); }
    boxed(row(all).down(Align::Middle), Skin { back: NEARLY_CLEAR, over: Some(theme.raised), down: Some(theme.line), line: theme.line, edge: Edges::new(1.0, 1.0, 0.0, 1.0), round: [7.0, 0.0, 0.0, 7.0], pad: Edges::new(9.0, 0.0, 7.0, 0.0), ..Skin::default() }).high(26.0)
}
/// Its other part, that opens the menu.
pub fn arrow_part<A>(theme: &Theme, is_open: bool) -> El<A> {
    boxed(row(vec![dots(theme), arrow(is_open, theme)]), Skin { back: if is_open { theme.raised } else { NEARLY_CLEAR }, over: Some(theme.raised), down: Some(theme.line), line: theme.line, edge: Edges::new(0.0, 1.0, 1.0, 1.0), round: [0.0, 7.0, 7.0, 0.0], pad: Edges::new(0.0, 0.0, 8.0, 0.0), ..Skin::default() }).high(26.0)
}
/// A button in one piece: an icon, and words if there is room.
pub fn whole<A>(icon: El<A>, words: &str, theme: &Theme, is_open: bool) -> El<A> {
    let mut b = main_part(icon, words, theme);
    if let Kind::Box(s, _) = &mut b.kind { s.round = [7.0; 4]; s.edge = Edges::all(1.0); s.pad = Edges::new(9.0, 0.0, 9.0, 0.0); if is_open { s.back = theme.raised; } }
    b
}
pub fn dots<A>(theme: &Theme) -> El<A> { shape(Shape::Dots { color: theme.dim.with(0.75) }, 1.0, 24.0).margin(0.0, 0.0, 7.0, 0.0) }
pub fn arrow<A>(is_open: bool, theme: &Theme) -> El<A> { shape(Shape::Path { data: if is_open { "M0,3.5 L3.5,0 L7,3.5" } else { "M0,0 L3.5,3.5 L7,0" }.into(), color: theme.dim, thick: 1.2, is_round: false }, 7.42, if is_open { 3.92 } else { 4.35 }) }
/// A small red dot at the top right of an icon.
pub fn dotted<A>(icon: El<A>, is_on: bool) -> El<A> {
    dot(icon, is_on.then_some(RED))
}
/// The same in a color of your own.
pub fn dot<A>(icon: El<A>, color: Option<Color>) -> El<A> {
    let mut all = vec![icon];
    if let Some(color) = color { all.push(shape(Shape::Disc { color }, 6.0, 6.0).across(Align::End).down(Align::Start).margin(0.0, -2.0, -4.0, 0.0)); }
    layers(all).down(Align::Middle)
}
/// Three dots, one above the other.
pub fn three_dots<A>(color: Color) -> El<A> { column((0..3).map(|i| shape(Shape::Disc { color }, 2.6, 2.6).gap(if i == 0 { 0.0 } else { 2.2 }).across(Align::Middle)).collect()).wide(10.0).down(Align::Middle) }
