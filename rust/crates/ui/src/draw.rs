//! Draws a laid out tree.
use crate::{edit::Edit, el::*, layout::*, paint::*, text::Text, view::{caret_rect, scroll_rect, words_at}};
use std::{collections::HashMap, fmt::Write};
use zeno::{Cap, Fill, Join, Mask, Stroke, Style, Transform};

pub(crate) struct Brush<'a, 'b> {
    pub to: Canvas<'a>, pub text: &'b Text, pub scale: f32, /** The whole goes that much down. */ pub dy: i32, /** From 0 to 1: how far what grows has grown, and what unwinds is unwound. */ pub grown: f32, pub turned: f32,
    pub scrolled: &'b Scrolled, pub fields: &'b HashMap<Id, Edit>, pub focus: Option<Id>, pub says: Option<&'static str>, pub is_lit: bool,
}

/// The icon font's signs as lines on a square of 14, for where that font is not there.
fn drawn_sign(c: char) -> &'static str {
    match c {
        '\u{E945}' => "M8,1 L3,8 H7 L6,13 L11,6 H7 Z",
        '\u{E82F}' => "M5,10 C5,8.5 3,7.5 3,5 A4,4 0 1 1 11,5 C11,7.5 9,8.5 9,10 Z M5.5,12.5 H8.5",
        '\u{E8FB}' => "M1.5,7.5 L5,11 L12.5,3.5",
        '\u{E943}' => "M5,1.5 C3,1.5 3.5,3 3.5,4.5 C3.5,6 3,7 1.5,7 C3,7 3.5,8 3.5,9.5 C3.5,11 3,12.5 5,12.5 M9,1.5 C11,1.5 10.5,3 10.5,4.5 C10.5,6 11,7 12.5,7 C11,7 10.5,8 10.5,9.5 C10.5,11 11,12.5 9,12.5",
        '\u{E90F}' => "M12.5,4 A3.5,3.5 0 0 1 8,7.5 L3.5,12.5 L1.5,10.5 L6.5,6 A3.5,3.5 0 0 1 10,1.5 L8.5,3.5 L10.5,5.5 Z",
        '\u{E721}' => "M10,5.5 A4.5,4.5 0 1 1 1,5.5 A4.5,4.5 0 1 1 10,5.5 M9,9 L13,13",
        '\u{E8A5}' => "M3,1 H8.5 L11.5,4 V13 H3 Z M8.5,1 V4 H11.5",
        '\u{E790}' => "M7,1 A6,6 0 1 0 7,13 C8.5,13 8,11.5 8,10.5 C8,9 9.5,9 11,9 C12.5,9 13,8 13,7 A6,6 0 0 0 7,1 Z M4,6 H4.1 M6.5,3.8 H6.6 M9.5,4.8 H9.6 M4.5,9 H4.6",
        '\u{E734}' => "M7,1 L8.8,5 L13,5.4 L9.8,8.3 L10.8,12.6 L7,10.3 L3.2,12.6 L4.2,8.3 L1,5.4 L5.2,5 Z",
        '\u{E7FC}' => "M4,3.5 H10 A3.5,3.5 0 0 1 10,10.5 H4 A3.5,3.5 0 0 1 4,3.5 Z M4.5,5.7 V8.3 M3.2,7 H5.8 M9,7.8 H9.1 M10.3,6.2 H10.4",
        '\u{E710}' => "M7,1.5 V12.5 M1.5,7 H12.5",
        '\u{E74E}' => "M1.5,1.5 H10 L12.5,4 V12.5 H1.5 Z M4,1.5 V5 H9 V1.5 M3.5,12.5 V8 H10.5 V12.5",
        '\u{E895}' => "M1.8,6 A5.3,5.3 0 0 1 11.8,4.4 M12,1.5 V4.6 H8.9 M12.2,8 A5.3,5.3 0 0 1 2.2,9.6 M2,12.5 V9.4 H5.1",
        _ => "M2,2 H12 V12 H2 Z",
    }
}
/// GitHub's mark, filled.
const GITHUB: &str = "M8,0 C12.42,0 16,3.58 16,8 A8.013,8.013 0 0 1 10.55,15.59 C10.15,15.67 10,15.42 10,15.21 C10,14.94 10.01,14.08 10.01,13.01 C10.01,12.26 9.76,11.78 9.47,11.53 C11.25,11.33 13.12,10.65 13.12,7.58 C13.12,6.7 12.81,5.99 12.3,5.43 C12.38,5.23 12.66,4.41 12.22,3.31 C12.22,3.31 11.55,3.09 10.02,4.13 C9.38,3.95 8.7,3.86 8.02,3.86 C7.34,3.86 6.66,3.95 6.02,4.13 C4.49,3.1 3.82,3.31 3.82,3.31 C3.38,4.41 3.66,5.23 3.74,5.43 C3.23,5.99 2.92,6.71 2.92,7.58 C2.92,10.64 4.78,11.33 6.56,11.53 C6.33,11.73 6.12,12.08 6.05,12.6 C5.59,12.81 4.44,13.15 3.72,11.94 C3.57,11.7 3.12,11.11 2.49,11.12 C1.82,11.13 2.22,11.5 2.5,11.65 C2.84,11.84 3.23,12.55 3.32,12.78 C3.48,13.23 4,14.09 6.01,13.72 C6.01,14.39 6.02,15.02 6.02,15.21 C6.02,15.42 5.87,15.66 5.47,15.59 A7.995,7.995 0 0 1 0,8 C0,3.58 3.58,0 8,0 Z";
const BLUR_BACK: Color = Color::rgb(0x0078D7);

impl Brush<'_, '_> {
    fn n(&self, v: f32) -> i32 { (v * self.scale).round() as i32 }
    /// Edges go to whole pixels, so all lines are sharp; what has a size of its own keeps it wherever it is.
    fn px(&self, r: Rect, w: Option<f32>, h: Option<f32>) -> Px {
        let (l, t) = (self.n(r.x), self.n(r.y) + self.dy);
        Px::new(l, t, w.map_or(self.n(r.x + r.w), |w| l + self.n(w)), h.map_or(self.n(r.y + r.h) + self.dy, |h| t + self.n(h)))
    }
    fn thin(&self, v: f32) -> i32 { if v > 0.0 { self.n(v).max(1) } else { 0 } }

    pub fn el<A>(&mut self, e: &El<A>) {
        let at = self.px(e.laid.at, e.width, e.height);
        // Nothing reaches further out of its place than this.
        if at.grow(self.n(9.0)).and(self.to.clip).is_empty() { return; }
        match &e.kind {
            Kind::Text { spans, align, .. } => {
                if spans[0].face == Face::Signs && !self.text.has_signs() { let c = spans[0].text.chars().next().unwrap_or(' '); self.path(drawn_sign(c), (at.l, at.t), self.scale * spans[0].size / 14.0, 1.2, true, spans[0].color); return; }
                if let Some(b) = &e.laid.block { self.text.draw(&mut self.to, spans, b, (e.laid.at.x * self.scale, e.laid.at.y * self.scale + self.dy as f32), self.scale, e.laid.at.w, *align); }
            }
            Kind::Shape(s) => self.shape(s, at),
            Kind::Icon(i, c) => {
                let sign = match i {
                    Icon::Road => { self.path("M4.6,1 L1,13 M9.4,1 L13,13 M7,1.5 L7,3.5 M7,6 L7,8.2 M7,10.6 L7,13", (at.l, at.t), self.scale, 1.3, true, *c); return; }
                    Icon::Frames => { self.path("M1,2 H6 V8 H1 Z M8,2 H13 V6 H8 Z M8,8.5 H13 V13 H8 Z M1,10.5 H6 V13 H1 Z", (at.l, at.t), self.scale, 1.3, true, *c); return; }
                    Icon::Baton => { self.path("M1,3 H7 M1,7 H5 M1,11 H7 M7,7 H13 M10,4 L13,7 L10,10", (at.l, at.t), self.scale, 1.3, true, *c); return; }
                    Icon::Folder => { self.path("M1,2.5 H5.3 L6.8,4.3 H13 V12 H1 Z M7,6.3 V10 M5.1,8.2 H8.9", (at.l, at.t), self.scale, 1.3, true, *c); return; }
                    Icon::Report => { self.path("M1,1.5 H13 V10 H7.5 L4.5,12.8 V10 H1 Z M3.8,4.6 H10.2 M3.8,7 H8", (at.l, at.t), self.scale, 1.3, true, *c); return; }
                    Icon::GitHub => { self.fill(GITHUB, (at.l, at.t), self.scale, *c); return; }
                    Icon::Disk => '\u{E74E}', Icon::Arrows => '\u{E895}', Icon::Plus => '\u{E710}',
                };
                let size = e.laid.at.w;
                if !self.text.has_signs() { self.path(drawn_sign(sign), (at.l, at.t), self.scale * size / 14.0, 1.2, true, *c); return; }
                let s = [Span { text: sign.into(), color: *c, size, face: Face::Signs }];
                let b = self.text.lay(&s, f32::INFINITY, false, false);
                self.text.draw(&mut self.to, &s, &b, (at.l as f32, at.t as f32), self.scale, size, 0.0);
            }
            Kind::Box(s, c) => {
                let mut back = s.back;
                if e.laid.is_over { back = s.over.unwrap_or(back); }
                if e.laid.is_down && e.laid.is_over { back = s.down.unwrap_or(back); }
                let mut r = at;
                if s.grows { r.r = r.l + (r.w() as f32 * self.grown).round() as i32; }
                self.skin(r, back, s.line, s.edge, s.round);
                for c in c { self.el(c); }
            }
            Kind::Scroll { id, child, .. } => {
                let was = self.to.push(at);
                for c in child { self.el(c); }
                self.thumb(e.laid.at, e.laid.tall, self.scrolled.get(id).copied().unwrap_or(0.0));
                self.to.clip = was;
            }
            Kind::Field(f) => self.field(f, e.laid.at, at),
            Kind::Slider(s) => {
                let r = e.laid.at;
                let (mid, x) = (r.y + r.h / 2.0, knob_at(r, s.value as f32));
                let one = |a: f32, b: f32, high: f32| Rect::new(a, mid - high / 2.0, b - a, high);
                let round = [3.0 * self.scale; 4];
                let (all, part) = (self.px(one(r.x + 2.0, r.x + r.w - 2.0, 6.0), None, None), self.px(one(r.x + 2.0, x, 6.0), None, None));
                self.to.round(all, round, s.theme.line);
                if s.value > 0 { self.to.round(part, round, PICKED); }
                if let Some(m) = s.mark { let m = knob_at(r, m); let m = self.px(one(m - 1.0, m + 1.0, 14.0), None, None); self.to.fill(m, s.theme.text); }
                let at = (x * self.scale, mid * self.scale + self.dy as f32);
                self.to.circle(at.0, at.1, KNOB * self.scale, 0.0, if s.value > 0 { PICKED } else { s.theme.dim });
                self.to.circle(at.0, at.1, (KNOB - 2.5) * self.scale, 0.0, Color::WHITE);
            }
            _ => for c in e.children() { self.el(c); },
        }
        if e.has_keys && e.id.is_some() && e.id == self.focus { let r = at.grow(self.n(2.0)); let one = self.thin(1.0); self.to.ring_of(r, [3.0 * self.scale; 4], r.grow(-one), [2.0 * self.scale; 4], BLUE); }
    }

    fn skin(&mut self, r: Px, back: Color, line: Color, edge: Edges, round: [f32; 4]) {
        let round = round.map(|n| n * self.scale);
        let (l, t, right, b) = (self.thin(edge.l), self.thin(edge.t), self.thin(edge.r), self.thin(edge.b));
        if l + t + right + b == 0 || line.a == 0 { self.to.round(r, round, back); return; }
        let inner = Px::new(r.l + l, r.t + t, r.r - right, r.b - b);
        let less = |n: f32, a: i32, b: i32| if n > 0.0 { (n - a.max(b) as f32).max(0.0) } else { 0.0 };
        let inside = [less(round[0], l, t), less(round[1], right, t), less(round[2], right, b), less(round[3], l, b)];
        // Under a full color the line can go whole: no light seam shows between the two.
        if back.a == 255 { self.to.round(r, round, line); } else { self.to.ring_of(r, round, inner, inside, line); }
        self.to.round(inner, inside, back);
    }

    fn thumb(&mut self, at: Rect, tall: f32, by: f32) {
        let Some((_, t)) = bar(at, tall, by) else { return };
        let r = self.px(t, Some(t.w), None);
        self.to.round(r, [3.0 * self.scale; 4], Color::rgb(0x808080).with(0.6));
    }

    fn shape(&mut self, s: &Shape, at: Px) {
        let k = self.scale;
        let (cx, cy, r) = ((at.l + at.r) as f32 / 2.0, (at.t + at.b) as f32 / 2.0, at.w().min(at.h()) as f32 / 2.0);
        match s {
            Shape::Ring { percent, color, faint } => { self.to.circle(cx, cy, r, r * 0.7, color.with(*faint)); self.arc((cx, cy), r, percent.clamp(0.0, 100.0), *color, true); }
            Shape::Unwinding { color } => { self.to.circle(cx, cy, r, r * 0.7, color.with(0.35)); self.arc((cx, cy), r, 100.0 * (1.0 - self.turned), *color, false); }
            Shape::Glow { color } => self.to.glow(cx, cy, r, color.with(0.45)),
            Shape::Disc { color } => self.to.circle(cx, cy, r, 0.0, *color),
            Shape::Path { data, color, thick, is_round } => self.path(data, (at.l, at.t), k, *thick, *is_round, *color),
            Shape::Dots { color } => for i in 0..8 { let y = at.t + self.n(1.0 + 3.0 * i as f32); let w = self.thin(1.0); if i < 7 || self.n(23.0) > self.n(22.0) { self.to.fill(Px::new(at.l, y, at.l + w, y + w), *color); } },
        }
    }

    /// A part of the ring, clockwise from the top.
    fn arc(&mut self, c: (f32, f32), r: f32, percent: f32, color: Color, is_round: bool) {
        if percent >= 100.0 { self.to.circle(c.0, c.1, r, r * 0.7, color); return; }
        if percent <= 0.0 { return; }
        let (thick, r) = (r * 0.3, r * 0.85);
        let a = percent / 100.0 * std::f32::consts::TAU;
        let mut path = String::new();
        let _ = write!(path, "M{},{} A{r},{r} 0 {} 1 {},{}", c.0, c.1 - r, (percent > 50.0) as u8, c.0 + r * a.sin(), c.1 - r * a.cos());
        self.path(&path, (0, 0), 1.0, thick, is_round, color);
    }

    fn path(&mut self, data: &str, at: (i32, i32), scale: f32, thick: f32, is_round: bool, color: Color) {
        let mut pen = Stroke::new(thick);
        if is_round { pen.cap(Cap::Round).join(Join::Round); } else { pen.cap(Cap::Butt).join(Join::Miter); }
        self.styled(data, at, scale, pen, color);
    }
    fn fill(&mut self, data: &str, at: (i32, i32), scale: f32, color: Color) { self.styled(data, at, scale, Fill::NonZero, color); }
    fn styled<'s>(&mut self, data: &str, at: (i32, i32), scale: f32, style: impl Into<Style<'s>>, color: Color) {
        let (px, p) = Mask::new(data).style(style).transform(Some(Transform::scale(scale, scale))).render();
        if p.width > 0 { self.to.mask((at.0 + p.left, at.1 + p.top), (p.width as i32, p.height as i32), &px, None, color); }
    }

    fn field<A>(&mut self, f: &Field<A>, r: Rect, at: Px) {
        let Some(e) = self.fields.get(&f.id) else { return };
        let (t, k) = (&f.theme, self.scale);
        let has_keys = self.focus == Some(f.id);
        let is_keys = matches!(f.takes, Takes::Keys(_));
        let (back, ink) = if f.look == Look::Chip && !e.text.is_empty() { (PICKED, Color::WHITE) } else { (t.raised, t.text) };
        if f.look == Look::Chip { self.skin(at, back, Color::CLEAR, Edges::default(), [12.0; 4]); } else { self.skin(at, back, if is_keys && has_keys { BLUE } else { t.line }, Edges::all(1.0), [0.0; 4]); }
        let one = |words: &str, color| [Span { text: words.into(), color, size: 12.0, face: Face::Plain }];
        let inner = r.less(f.edges());
        let says = if is_keys { Some(self.says.filter(|_| has_keys).unwrap_or(&e.text)) } else if e.text.is_empty() && !has_keys && !f.hint.is_empty() { Some(f.hint) } else { None };
        if let Some(words) = says {
            let s = one(words, if is_keys { t.text } else { t.dim });
            let b = self.text.lay(&s, inner.w, false, true);
            self.text.draw(&mut self.to, &s, &b, (inner.x * k, inner.y * k + self.dy as f32), k, inner.w, if f.is_centered { 0.5 } else { 0.0 });
            return;
        }
        let Some((_, b)) = &e.block else { return };
        let see = if f.has_lines { scroll_rect(f, r) } else { Rect::new(inner.x - 1.0, r.y, inner.w + 2.0, r.h) };
        let was = self.to.push(self.px(see, None, None));
        let (x, y) = words_at(f, r, e);
        let (from, to) = e.marked();
        if has_keys && from != to {
            for l in &b.lines {
                if l.end < from || l.start >= to { continue; }
                let (a, z) = (l.x_of(from.max(l.start)), l.x_of(to.min(l.end)));
                // A marked line end shows as a small piece.
                let z = if to > l.end { z + 4.0 } else { z };
                let mark = self.px(Rect::new(x + a.min(z), y + l.top, (z - a).abs(), l.height), None, None);
                self.to.fill(mark, BLUR_BACK.with(0.4));
            }
        }
        self.text.draw(&mut self.to, &one(&e.text, ink), b, (x * k, y * k + self.dy as f32), k, b.width, 0.0);
        if has_keys && self.is_lit && from == to { let c = self.px(caret_rect(f, r, e), Some(1.0), None); let c = Px::new(c.l, c.t, c.r.max(c.l + 1), c.b); self.to.fill(c, ink); }
        self.to.clip = was;
        if f.has_lines { self.thumb(see, b.height, e.by); }
    }
}
