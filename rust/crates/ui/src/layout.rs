//! Where each element goes. Units of 1/96 inch, as in the C# version, and by the same rules as WPF; pixels only come in when it is drawn.
use crate::{el::*, text::{Block, Text}};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
    pub fn holds(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    pub fn less(&self, e: Edges) -> Rect { Rect::new(self.x + e.l, self.y + e.t, (self.w - e.l - e.r).max(0.0), (self.h - e.t - e.b).max(0.0)) }
}

/// What the last layout found, and whether the pointer is on it. It does not count when two trees are compared.
#[derive(Debug, Clone, Default)]
pub struct Laid { pub want: (f32, f32), pub at: Rect, pub block: Option<Block>, /** How high the content of a scrolled list is. */ pub tall: f32, pub is_over: bool, pub is_down: bool }
impl PartialEq for Laid { fn eq(&self, _: &Self) -> bool { true } }

/// The scroll bar's width.
pub const BAR: f32 = 9.0;
pub type Scrolled = HashMap<Id, f32>;

impl<A> Field<A> {
    /// The line around it and the space inside; two more at the sides, as Windows' own text boxes have.
    pub(crate) fn edges(&self) -> Edges {
        match (self.look, &self.takes) { (Look::Chip, _) => Edges::new(6.0, 3.0, 6.0, 4.0), (_, Takes::Keys(_)) => Edges::new(7.0, 4.0, 7.0, 4.0), _ => Edges::new(9.0, 5.0, 9.0, 5.0) }
    }
}

impl<A> El<A> {
    /// How much room it wants, its margin included, with `room` from left to right.
    pub(crate) fn measure(&mut self, t: &Text, room: f32) -> (f32, f32) {
        let m = self.margin;
        let a = self.width.unwrap_or((room - m.l - m.r).min(self.most)).max(0.0);
        let block = &mut self.laid.block;
        let tall = &mut self.laid.tall;
        let (w, h) = match &mut self.kind {
            Kind::Text { spans, wraps, .. } => { let b = t.lay(spans, a, *wraps, true); let size = (b.width.min(a), b.height); *block = Some(b); size }
            Kind::Shape(_) | Kind::Icon(..) | Kind::Slider(_) => (0.0, 0.0),
            Kind::Box(s, c) => {
                let (x, y) = (s.edge.l + s.edge.r + s.pad.l + s.pad.r, s.edge.t + s.edge.b + s.pad.t + s.pad.b);
                let (w, h) = c.iter_mut().fold((0f32, 0f32), |n, c| { let s = c.measure(t, (a - x).max(0.0)); (n.0.max(s.0), n.1.max(s.1)) });
                (w + x, h + y)
            }
            Kind::Column(c) => c.iter_mut().fold((0f32, 0.0), |n, c| { let s = c.measure(t, a); (n.0.max(s.0), n.1 + s.1) }),
            Kind::Row(c) => c.iter_mut().fold((0.0, 0f32), |n, c| { let s = c.measure(t, f32::INFINITY); (n.0 + s.0, n.1.max(s.1)) }),
            Kind::Layers(c) => c.iter_mut().fold((0f32, 0f32), |n, c| { let s = c.measure(t, a); (n.0.max(s.0), n.1.max(s.1)) }),
            Kind::Wrap(c) => {
                let (mut most, mut x, mut y, mut high) = (0f32, 0f32, 0.0, 0f32);
                for c in c { let s = c.measure(t, a); if x > 0.0 && x + s.0 > a + 0.01 { y += high; x = 0.0; high = 0.0; } x += s.0; high = high.max(s.1); most = most.max(x); }
                (most, y + high)
            }
            Kind::Dock(c) => {
                let (mut used, mut high) = (0.0, 0f32);
                for c in c { let s = c.measure(t, (a - used).max(0.0)); used += s.0; high = high.max(s.1); }
                (used, high)
            }
            Kind::Shares(c) => {
                let widths = shares(c, a);
                c.iter_mut().zip(widths).fold((0.0, 0f32), |n, (c, w)| { let s = c.1.measure(t, w); (n.0 + s.0, n.1.max(s.1)) })
            }
            Kind::Scroll { most, pad, child, .. } => {
                let mut all = |a: f32| child.iter_mut().fold((0f32, 0.0), |n, c| { let s = c.measure(t, (a - pad.l - pad.r).max(0.0)); (n.0.max(s.0), n.1 + s.1) });
                let mut s = all(a);
                let mut bar = 0.0;
                if s.1 > *most + 0.01 { bar = BAR; if a.is_finite() { s = all(a - BAR); } }
                *tall = s.1;
                (s.0 + pad.l + pad.r + bar, s.1.min(*most))
            }
            Kind::Field(f) => { let e = f.edges(); (e.l + e.r, t.line_height(12.0) + e.t + e.b) }
        };
        let w = self.width.unwrap_or(w.min(a));
        let h = self.height.unwrap_or(h);
        self.laid.want = ((w + m.l + m.r).max(0.0), (h + m.t + m.b).max(0.0));
        self.laid.want
    }

    pub(crate) fn arrange(&mut self, t: &Text, slot: Rect, scrolled: &mut Scrolled) {
        let m = self.margin;
        let place = |from: f32, room: f32, want: f32, fixed: Option<f32>, a: Align| {
            let size = fixed.unwrap_or(if a == Align::Fill { room.max(0.0) } else { want.min(room.max(0.0)) });
            (match a { Align::Start => from, Align::End => from + room - size, Align::Middle => from + (room - size) / 2.0, Align::Fill => if fixed.is_some() && room > size { from + (room - size) / 2.0 } else { from } }, size)
        };
        let (x, w) = place(slot.x + m.l, slot.w - m.l - m.r, self.laid.want.0 - m.l - m.r, self.width, self.ha);
        let (y, h) = place(slot.y + m.t, slot.h - m.t - m.b, self.laid.want.1 - m.t - m.b, self.height, self.va);
        let at = Rect::new(x, y, w, h);
        self.laid.at = at;
        let tall = self.laid.tall;
        match &mut self.kind {
            Kind::Text { spans, wraps, .. } => if let Some(b) = &mut self.laid.block { if !*wraps && (b.width > w + 0.1 || b.is_cut && w > b.width + 12.0) { *b = t.lay(spans, w, false, true); } },
            Kind::Box(s, c) => { let r = at.less(s.edge).less(s.pad); for c in c { c.arrange(t, r, scrolled); } }
            Kind::Column(c) => { let mut y = y; for c in c { let h = c.laid.want.1; c.arrange(t, Rect::new(x, y, w, h), scrolled); y += h; } }
            Kind::Row(c) => { let mut x = x; for c in c { let w = c.laid.want.0; c.arrange(t, Rect::new(x, y, w, h), scrolled); x += w; } }
            Kind::Layers(c) => for c in c { c.arrange(t, at, scrolled); },
            Kind::Wrap(c) => {
                let (mut i, mut top) = (0, y);
                while i < c.len() {
                    let (mut n, mut sum, mut high) = (i, 0.0, 0f32);
                    while n < c.len() && (n == i || sum + c[n].laid.want.0 <= w + 0.02) { sum += c[n].laid.want.0; high = high.max(c[n].laid.want.1); n += 1; }
                    let mut left = x;
                    for c in &mut c[i..n] { let w = c.laid.want.0; c.arrange(t, Rect::new(left, top, w, high), scrolled); left += w; }
                    top += high;
                    i = n;
                }
            }
            Kind::Dock(c) => {
                let (mut l, mut r) = (x, x + w);
                let last = c.len().saturating_sub(1);
                for (i, c) in c.iter_mut().enumerate() {
                    let want = c.laid.want.0;
                    let room = if i == last { Rect::new(l, y, (r - l).max(0.0), h) } else if c.ha == Align::End { r -= want; Rect::new(r, y, want, h) } else { l += want; Rect::new(l - want, y, want, h) };
                    c.arrange(t, room, scrolled);
                }
            }
            Kind::Shares(c) => { let widths = shares(c, w); let mut x = x; for (c, w) in c.iter_mut().zip(widths) { c.1.arrange(t, Rect::new(x, y, w, h), scrolled); x += w; } }
            Kind::Scroll { id, pad, child, .. } => {
                let most = (tall - h).max(0.0);
                let bar = if most > 0.01 { BAR } else { 0.0 };
                let by = scrolled.get(id).copied().unwrap_or(0.0).clamp(0.0, most);
                if by > 0.0 { scrolled.insert(*id, by); } else { scrolled.remove(id); }
                let mut y = y - by;
                for c in child { let high = c.laid.want.1; c.arrange(t, Rect::new(x + pad.l, y, (w - pad.l - pad.r - bar).max(0.0), high), scrolled); y += high; }
            }
            _ => {}
        }
    }
}

fn shares<A>(c: &[(f32, El<A>)], room: f32) -> Vec<f32> {
    let fixed: f32 = c.iter().map(|c| (-c.0).max(0.0)).sum();
    let parts: f32 = c.iter().map(|c| c.0.max(0.0)).sum();
    let left = if room.is_finite() { (room - fixed).max(0.0) } else { 0.0 };
    c.iter().map(|c| if c.0 < 0.0 { -c.0 } else if parts > 0.0 { left * c.0 / parts } else { 0.0 }).collect()
}

/// Half the knob of a slider.
pub(crate) const KNOB: f32 = 8.0;
/// Where the middle of the knob is at a value, and which value is at a place.
pub(crate) fn knob_at(at: Rect, value: f32) -> f32 { at.x + KNOB + (at.w - 2.0 * KNOB).max(1.0) * value.clamp(0.0, 100.0) / 100.0 }
pub(crate) fn value_at(at: Rect, x: f32) -> u8 { ((x - at.x - KNOB) * 100.0 / (at.w - 2.0 * KNOB).max(1.0)).round().clamp(0.0, 100.0) as u8 }

/// The scroll bar of a list: where it runs, and its thumb. None while all fits.
pub(crate) fn bar(at: Rect, tall: f32, by: f32) -> Option<(Rect, Rect)> {
    if tall <= at.h + 0.01 { return None; }
    let track = Rect::new(at.x + at.w - BAR, at.y, BAR, at.h);
    let high = (at.h * at.h / tall).max(16.0).min(at.h);
    Some((track, Rect::new(track.x + 2.0, at.y + (at.h - high) * by / (tall - at.h), 6.0, high)))
}
