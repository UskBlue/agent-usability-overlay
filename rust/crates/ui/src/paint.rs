//! Colors, and drawing into a premultiplied BGRA buffer: rectangles, round corners, rings, a glow, masks and small color pictures.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Color { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
impl Color {
    pub const CLEAR: Color = Color { r: 0, g: 0, b: 0, a: 0 };
    pub const WHITE: Color = Color::rgb(0xFFFFFF);
    pub const fn rgb(n: u32) -> Color { Color { r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8, a: 255 } }
    /// #RRGGBB, as chats have it. Anything else is gray.
    pub fn hex(s: &str) -> Color { s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).map_or(Color::rgb(0x8A8A8A), Color::rgb) }
    pub fn with(self, opacity: f32) -> Color { Color { a: (self.a as f32 * opacity).round() as u8, ..self } }
}

/// The two looks. The app asks the platform which one is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme { pub back: Color, pub raised: Color, pub line: Color, pub text: Color, pub dim: Color }
impl Theme {
    pub const DARK: Theme = Theme { back: Color::rgb(0x262626), raised: Color::rgb(0x333333), line: Color::rgb(0x3D3D3D), text: Color::rgb(0xECECEC), dim: Color::rgb(0xA0A0A0) };
    pub const LIGHT: Theme = Theme { back: Color::rgb(0xFFFFFF), raised: Color::rgb(0xEFEFEC), line: Color::rgb(0xDDDDD8), text: Color::rgb(0x1F1F1E), dim: Color::rgb(0x6B6B68) };
    pub fn of(is_light: bool) -> Theme { if is_light { Theme::LIGHT } else { Theme::DARK } }
}
pub const AMBER: Color = Color::rgb(0xD1A12A);
pub const RED: Color = Color::rgb(0xE05A4F);
pub const BLUE: Color = Color::rgb(0x4C8DF6);
pub const GREEN: Color = Color::rgb(0x3FAF6C);
/// A picked chip and the big button; that one with the pointer on it; and pressed.
pub const PICKED: Color = Color::rgb(0x2F6BD8);
pub const PICKED_LIT: Color = Color::rgb(0x3B78E7);
pub const PICKED_DOWN: Color = Color::rgb(0x285DBE);
/// Nearly clear, not clear: a fully clear window lets clicks through.
pub const NEARLY_CLEAR: Color = Color { r: 0x80, g: 0x80, b: 0x80, a: 3 };

/// Whole pixels: left and top are in it, right and bottom are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Px { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
impl Px {
    pub const fn new(l: i32, t: i32, r: i32, b: i32) -> Px { Px { l, t, r, b } }
    pub fn w(&self) -> i32 { self.r - self.l }
    pub fn h(&self) -> i32 { self.b - self.t }
    pub fn is_empty(&self) -> bool { self.r <= self.l || self.b <= self.t }
    pub fn and(&self, o: Px) -> Px { Px::new(self.l.max(o.l), self.t.max(o.t), self.r.min(o.r), self.b.min(o.b)) }
    pub fn or(&self, o: Px) -> Px { if self.is_empty() { o } else if o.is_empty() { *self } else { Px::new(self.l.min(o.l), self.t.min(o.t), self.r.max(o.r), self.b.max(o.b)) } }
    pub fn grow(&self, n: i32) -> Px { Px::new(self.l - n, self.t - n, self.r + n, self.b + n) }
    pub fn holds(&self, x: i32, y: i32) -> bool { x >= self.l && x < self.r && y >= self.t && y < self.b }
}

pub struct Canvas<'a> { px: &'a mut [u8], w: i32, h: i32, pub clip: Px }

fn mul(a: u32, b: u32) -> u32 { let x = a * b + 128; (x + (x >> 8)) >> 8 }

impl<'a> Canvas<'a> {
    /// `px` holds w * h * 4 bytes, rows from the top.
    pub fn new(px: &'a mut [u8], w: i32, h: i32) -> Self { assert!(w >= 0 && h >= 0 && px.len() >= (w * h * 4) as usize, "the buffer is too small"); Canvas { px, w, h, clip: Px::new(0, 0, w, h) } }
    pub fn size(&self) -> (i32, i32) { (self.w, self.h) }
    /// Clips to that and to what it was; returns what it was.
    pub fn push(&mut self, to: Px) -> Px { let was = self.clip; self.clip = was.and(to); was }

    #[inline]
    fn blend(p: &mut [u8], c: Color, cover: u32) {
        let a = mul(c.a as u32, cover);
        if a == 0 { return; }
        if a == 255 { p.copy_from_slice(&[c.b, c.g, c.r, 255]); return; }
        let keep = 255 - a;
        p[0] = (mul(c.b as u32, a) + mul(p[0] as u32, keep)) as u8;
        p[1] = (mul(c.g as u32, a) + mul(p[1] as u32, keep)) as u8;
        p[2] = (mul(c.r as u32, a) + mul(p[2] as u32, keep)) as u8;
        p[3] = (a + mul(p[3] as u32, keep)) as u8;
    }
    fn row(&mut self, y: i32, l: i32, r: i32) -> &mut [u8] { let at = (y * self.w) as usize; &mut self.px[(at + l as usize) * 4..(at + r as usize) * 4] }

    pub fn wipe(&mut self) { let c = self.clip; if !c.is_empty() { for y in c.t..c.b { self.row(y, c.l, c.r).fill(0); } } }

    pub fn fill(&mut self, r: Px, c: Color) {
        let r = r.and(self.clip);
        if r.is_empty() || c.a == 0 { return; }
        for y in r.t..r.b { for p in self.row(y, r.l, r.r).chunks_exact_mut(4) { Self::blend(p, c, 255); } }
    }

    /// A rectangle with round corners: left top, right top, right bottom, left bottom.
    pub fn round(&mut self, r: Px, round: [f32; 4], c: Color) { self.frame(r, round, r, [0.0; 4], c, false); }

    /// What lies between two rounded rectangles.
    pub fn ring_of(&mut self, out: Px, round: [f32; 4], inner: Px, round_in: [f32; 4], c: Color) { self.frame(out, round, inner, round_in, c, true); }

    fn frame(&mut self, out: Px, round: [f32; 4], inner: Px, round_in: [f32; 4], c: Color, is_ring: bool) {
        let see = out.and(self.clip);
        if see.is_empty() || c.a == 0 { return; }
        let most = round.iter().fold(0f32, |a, b| a.max(*b)).ceil() as i32 + 1;
        for y in see.t..see.b {
            let is_corner = y < out.t + most || y >= out.b - most;
            let is_edge = y < inner.t || y >= inner.b;
            let mut x = see.l;
            while x < see.r {
                // The long straight middle part goes at once. No corner of the inner one reaches it.
                let (from, to) = if is_ring && !is_edge { (out.l.max(inner.l) + most, out.r.min(inner.r) - most) } else { (out.l + most, out.r - most) };
                if x >= from && x < to {
                    let end = see.r.min(to);
                    if !is_ring || is_edge { for p in self.row(y, x, end).chunks_exact_mut(4) { Self::blend(p, c, 255); } }
                    x = end;
                    continue;
                }
                let mut cover = if is_corner { inside(out, round, x, y) } else { 1.0 };
                if is_ring { cover *= 1.0 - inside(inner, round_in, x, y); }
                if cover > 0.0 { let at = ((y * self.w + x) * 4) as usize; Self::blend(&mut self.px[at..at + 4], c, (cover * 255.0 + 0.5) as u32); }
                x += 1;
            }
        }
    }

    /// Between two circles; `inner` 0 or less gives a full one.
    pub fn circle(&mut self, x: f32, y: f32, r: f32, inner: f32, c: Color) {
        let b = Px::new((x - r).floor() as i32 - 1, (y - r).floor() as i32 - 1, (x + r).ceil() as i32 + 1, (y + r).ceil() as i32 + 1).and(self.clip);
        if b.is_empty() { return; }
        for py in b.t..b.b {
            for px in b.l..b.r {
                let d = ((px as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt();
                let mut cover = (r - d + 0.5).clamp(0.0, 1.0);
                if inner > 0.0 { cover = (cover - (inner - d + 0.5).clamp(0.0, 1.0)).max(0.0); }
                if cover > 0.0 { let at = ((py * self.w + px) * 4) as usize; Self::blend(&mut self.px[at..at + 4], c, (cover * 255.0 + 0.5) as u32); }
            }
        }
    }

    /// Full color in the middle, nothing at the edge.
    pub fn glow(&mut self, x: f32, y: f32, r: f32, c: Color) {
        let b = Px::new((x - r).floor() as i32, (y - r).floor() as i32, (x + r).ceil() as i32, (y + r).ceil() as i32).and(self.clip);
        if b.is_empty() { return; }
        for py in b.t..b.b {
            for px in b.l..b.r {
                let d = ((px as f32 + 0.5 - x).powi(2) + (py as f32 + 0.5 - y).powi(2)).sqrt() / r;
                if d < 1.0 { let at = ((py * self.w + px) * 4) as usize; Self::blend(&mut self.px[at..at + 4], c, ((1.0 - d) * 255.0) as u32); }
            }
        }
    }

    /// One color through a mask of w * h coverages. `curve` turns each into what is used.
    pub fn mask(&mut self, at: (i32, i32), size: (i32, i32), mask: &[u8], curve: Option<&[u8; 256]>, c: Color) {
        let ((x, y), (w, h)) = (at, size);
        let b = Px::new(x, y, x + w, y + h).and(self.clip);
        if b.is_empty() { return; }
        for py in b.t..b.b {
            let from = ((py - y) * w + b.l - x) as usize;
            let line = &mask[from..from + b.w() as usize];
            for (p, m) in self.row(py, b.l, b.r).chunks_exact_mut(4).zip(line) { if *m != 0 { Self::blend(p, c, curve.map_or(*m, |t| t[*m as usize]) as u32); } }
        }
    }

    /// A small RGBA picture, not premultiplied.
    pub fn picture(&mut self, at: (i32, i32), size: (i32, i32), px: &[u8]) {
        let ((x, y), (w, h)) = (at, size);
        let b = Px::new(x, y, x + w, y + h).and(self.clip);
        if b.is_empty() { return; }
        for py in b.t..b.b {
            let from = (((py - y) * w + b.l - x) * 4) as usize;
            let line = &px[from..from + b.w() as usize * 4];
            for (p, m) in self.row(py, b.l, b.r).chunks_exact_mut(4).zip(line.chunks_exact(4)) { Self::blend(p, Color { r: m[0], g: m[1], b: m[2], a: m[3] }, 255); }
        }
    }

    /// Fades all in the clip.
    pub fn fade(&mut self, opacity: f32) {
        let (c, o) = (self.clip, (opacity.clamp(0.0, 1.0) * 255.0) as u32);
        if c.is_empty() || o == 255 { return; }
        for y in c.t..c.b { for v in self.row(y, c.l, c.r) { *v = mul(*v as u32, o) as u8; } }
    }
}

/// How much of a pixel lies in a rounded rectangle.
fn inside(r: Px, round: [f32; 4], x: i32, y: i32) -> f32 {
    if !r.holds(x, y) { return 0.0; }
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let (l, t, right, b) = (r.l as f32, r.t as f32, r.r as f32, r.b as f32);
    let most = ((right - l) / 2.0).min((b - t) / 2.0);
    let is_left = fx < (l + right) / 2.0;
    let is_top = fy < (t + b) / 2.0;
    let c = round[match (is_left, is_top) { (true, true) => 0, (false, true) => 1, (false, false) => 2, (true, false) => 3 }].min(most);
    let dx = if is_left { l + c - fx } else { fx - (right - c) };
    let dy = if is_top { t + c - fy } else { fy - (b - c) };
    if dx <= 0.0 || dy <= 0.0 { return 1.0; }
    (c - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blends_and_clips() {
        let mut b = vec![0u8; 20 * 20 * 4];
        let mut c = Canvas::new(&mut b, 20, 20);
        c.round(Px::new(0, 0, 20, 20), [6.0; 4], Color::rgb(0x102030));
        c.push(Px::new(5, 5, 10, 10));
        c.fill(Px::new(-50, -50, 90, 90), Color::rgb(0xFFFFFF).with(0.5));
        assert_eq!(&b[..4], &[0, 0, 0, 0], "the corner is cut off");
        assert_eq!(&b[(10 * 20 + 10) * 4..][..4], &[0x30, 0x20, 0x10, 255], "blue first");
        assert!(b[(6 * 20 + 6) * 4] > 0x90 && b[(6 * 20 + 6) * 4 + 3] == 255);
        assert!(b.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]), "premultiplied");
        assert_eq!((Color::hex("#4C8DF6"), Color::hex("nope")), (BLUE, Color::rgb(0x8A8A8A)));
    }
}
