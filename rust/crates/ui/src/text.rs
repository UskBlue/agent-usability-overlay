//! Text: opens the system's fonts by name when one is first needed, shapes with swash and keeps what it drew.
//! No list of all fonts is made at the start: the usual font is mapped, not read, and one for another alphabet only when a chat needs it.
use crate::{el::{Face, Span}, paint::Canvas};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};
use swash::{scale::{image::Content, Render, ScaleContext, Source, StrikeWith}, shape::{Direction, ShapeContext}, text::{Codepoint, Script}, zeno::Vector, FontRef};
use unicode_segmentation::UnicodeSegmentation;

struct Font { at: FontRef<'static>, coords: Vec<i16>, bolder: f32 }
#[derive(Debug, Clone, Copy)]
struct Glyph { font: u16, id: u16, x: f32, y: f32 }
/// A part of a text that can't be cut: mostly one letter.
#[derive(Debug, Clone)]
struct Cluster { start: u32, end: u32, width: f32, glyphs: (u32, u32), level: u8, space: bool }
#[derive(Debug, Default)]
struct Run { clusters: Vec<Cluster>, glyphs: Vec<Glyph>, width: f32 }

/// Text laid out, in units of 1/96 inch: scaled only when drawn.
#[derive(Debug, Clone, Default)]
pub struct Block { pub lines: Vec<Line>, pub width: f32, pub height: f32, pub is_cut: bool }
#[derive(Debug, Clone, Default)]
pub struct Line { pub top: f32, pub height: f32, pub base: f32, pub width: f32, /** Bytes of the text. */ pub start: usize, pub end: usize, pieces: Vec<Piece>, /* of each letter: its bytes, and where its first and last side are */ stops: Vec<(usize, usize, f32, f32)> }
#[derive(Debug, Clone)]
struct Piece { run: Rc<Run>, glyphs: (u32, u32), x: f32, span: u16 }

impl Line {
    /// Where the caret stands before that byte.
    pub fn x_of(&self, at: usize) -> f32 {
        for &(s, e, a, b) in &self.stops { if at == s { return a; } if at > s && at < e { return a + (b - a) * (at - s) as f32 / (e - s) as f32; } }
        self.stops.iter().filter(|s| s.1 <= at).max_by_key(|s| s.1).map_or(0.0, |s| s.3)
    }
    /// The byte the caret goes to for a click there.
    pub fn at_x(&self, x: f32) -> usize {
        let mut best = (f32::MAX, self.start);
        for &(s, e, a, b) in &self.stops { for (at, pos) in [(s, a), (e, b)] { let far = (pos - x).abs(); if far < best.0 { best = (far, at); } } }
        best.1
    }
}

#[derive(Default)]
struct Drawn { is_color: bool, at: (i32, i32), size: (i32, i32), px: Vec<u8> }
/// Keeps two rounds: what was not used in the last one goes.
struct Keep<K, V> { new: HashMap<K, V>, old: HashMap<K, V>, size: usize, most: usize }
impl<K: std::hash::Hash + Eq + Clone, V: Clone> Keep<K, V> {
    fn new(most: usize) -> Self { Keep { new: HashMap::new(), old: HashMap::new(), size: 0, most } }
    fn get(&mut self, k: &K, size: impl Fn(&V) -> usize) -> Option<V> {
        if let Some(v) = self.new.get(k) { return Some(v.clone()); }
        let v = self.old.remove(k)?;
        self.put(k.clone(), v.clone(), size(&v));
        Some(v)
    }
    fn put(&mut self, k: K, v: V, size: usize) {
        if self.size + size > self.most { self.old = std::mem::take(&mut self.new); self.size = 0; }
        self.size += size;
        self.new.insert(k, v);
    }
    fn clear(&mut self) { *self = Keep::new(self.most); }
}

/// One for all views.
pub struct Text { me: RefCell<Inner> }
struct Inner {
    find: Finder, fonts: Vec<Font>, opened: HashMap<(String, bool), Option<u16>>, plain: Option<u16>, strong: Option<u16>, signs: Option<u16>, height: f32, base: f32,
    shaping: Option<ShapeContext>, scaling: Option<ScaleContext>, runs: Keep<(String, u32, Face), Rc<Run>>, drawn: Keep<(u16, u16, u32, u8), Rc<Drawn>>, light: [u8; 256], dark: [u8; 256],
}

/// Where the font files are.
struct Finder { dirs: Vec<PathBuf>, names: Option<HashMap<String, PathBuf>> }
impl Finder {
    fn get(&mut self, name: &str) -> Option<PathBuf> {
        if cfg!(windows) { return self.dirs.iter().map(|d| d.join(name)).find(|p| p.is_file()); }
        // Linux keeps them in many folders: their names are read once, and no font is opened for that.
        let dirs = &self.dirs;
        self.names.get_or_insert_with(|| {
            let (mut all, mut todo) = (HashMap::new(), dirs.clone());
            while let Some(d) = todo.pop() {
                for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if e.file_type().is_ok_and(|t| t.is_dir()) { todo.push(p); } else if let Some(n) = p.file_name().and_then(|n| n.to_str()) { all.entry(n.to_string()).or_insert_with(|| p.clone()); }
                }
            }
            all
        }).get(name).cloned()
    }
}

/// The usual font and its half bold one, the best first. Half bold comes from the same file where that can be made bolder.
#[cfg(windows)]
const PLAIN: &[(&str, &str)] = &[("SegUIVar.ttf", "SegUIVar.ttf"), ("segoeui.ttf", "seguisb.ttf")];
#[cfg(not(windows))]
const PLAIN: &[(&str, &str)] = &[("InterVariable.ttf", "InterVariable.ttf"), ("Inter[opsz,wght].ttf", "Inter[opsz,wght].ttf"), ("Inter-Regular.otf", "Inter-SemiBold.otf"), ("AdwaitaSans-Regular.ttf", "AdwaitaSans-Regular.ttf"), ("NotoSans[wght].ttf", "NotoSans[wght].ttf"),
    ("NotoSans-Regular.ttf", "NotoSans-SemiBold.ttf"), ("Ubuntu[wdth,wght].ttf", "Ubuntu[wdth,wght].ttf"), ("Ubuntu-R.ttf", "Ubuntu-M.ttf"), ("OpenSans-Regular.ttf", "OpenSans-SemiBold.ttf"), ("Cantarell-VF.otf", "Cantarell-VF.otf"),
    ("LiberationSans-Regular.ttf", "LiberationSans-Bold.ttf"), ("DejaVuSans.ttf", "DejaVuSans-Bold.ttf")];
const EMOJI: &[&str] = if cfg!(windows) { &["seguiemj.ttf"] } else { &["NotoColorEmoji.ttf", "NotoColorEmoji-Regular.ttf", "Noto-COLRv1.ttf", "NotoEmoji-Regular.ttf"] };
const LAST: &[&str] = if cfg!(windows) { &["segoeui.ttf", "seguisym.ttf", "msyh.ttc", "seguiemj.ttf", "seguihis.ttf"] } else { &["NotoSans-Regular.ttf", "DejaVuSans.ttf", "NotoSansSymbols-Regular.ttf", "NotoSansSymbols2-Regular.ttf", "NotoSansMath-Regular.ttf", "FreeSans.ttf", "NotoColorEmoji.ttf"] };

/// The fonts to try for a letter the usual one lacks.
fn others(c: char, is_japanese: bool) -> &'static [&'static str] {
    let u = c as u32;
    if cfg!(windows) {
        match u {
            0x0E00..=0x0EFF | 0x1780..=0x17FF | 0x1950..=0x1A1F => &["LeelawUI.ttf"],
            0x0900..=0x0DFF | 0x1C50..=0x1C7F | 0xA8E0..=0xA8FF => &["Nirmala.ttc", "Nirmala.ttf"],
            0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7FF => &["malgun.ttf"],
            0x3040..=0x30FF | 0x31F0..=0x31FF => &["YuGothR.ttc", "YuGothM.ttc", "meiryo.ttc", "msgothic.ttc", "msyh.ttc"],
            0x2E80..=0x303F | 0x3100..=0x312F | 0x3200..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF => if is_japanese { &["YuGothR.ttc", "YuGothM.ttc", "msgothic.ttc", "msyh.ttc", "simsun.ttc", "simsunb.ttf"] } else { &["msyh.ttc", "YuGothR.ttc", "simsun.ttc", "simsunb.ttf"] },
            0x1000..=0x109F => &["mmrtext.ttf"], 0x0F00..=0x0FFF => &["himalaya.ttf"], 0x1200..=0x139F | 0x2D30..=0x2DDF | 0x07C0..=0x07FF => &["ebrima.ttf"],
            0x13A0..=0x167F | 0xAB70..=0xABBF => &["gadugi.ttf"], 0x1800..=0x18AF => &["monbaiti.ttf"], 0xA980..=0xA9DF => &["javatext.ttf"], _ => &[],
        }
    } else {
        match u {
            0x0590..=0x05FF => &["NotoSansHebrew-Regular.ttf"], 0x0600..=0x08FF | 0xFB50..=0xFEFF => &["NotoSansArabic-Regular.ttf", "NotoNaskhArabic-Regular.ttf"], 0x0E00..=0x0E7F => &["NotoSansThai-Regular.ttf", "Loma.ttf"],
            0x0900..=0x097F => &["NotoSansDevanagari-Regular.ttf", "Lohit-Devanagari.ttf"], 0x0980..=0x09FF => &["NotoSansBengali-Regular.ttf"], 0x0B80..=0x0BFF => &["NotoSansTamil-Regular.ttf"], 0x0C00..=0x0C7F => &["NotoSansTelugu-Regular.ttf"],
            0x0530..=0x058F => &["NotoSansArmenian-Regular.ttf"], 0x10A0..=0x10FF => &["NotoSansGeorgian-Regular.ttf"], 0x1200..=0x139F => &["NotoSansEthiopic-Regular.ttf"],
            _ => &["NotoSansCJK-Regular.ttc", "NotoSansCJK-VF.ttc", "NotoSansCJKjp-Regular.otf", "DroidSansFallbackFull.ttf", "wqy-microhei.ttc", "wqy-zenhei.ttc"],
        }
    }
}

/// Shows as a colored picture without being asked to.
fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x231A..=0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x25FD..=0x25FE | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1 | 0x26AA..=0x26AB | 0x26BD..=0x26BE | 0x26C4..=0x26C5 | 0x26CE | 0x26D4 | 0x26EA
        | 0x26F2..=0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A..=0x270B | 0x2728 | 0x274C | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55)
}
fn is_silent(c: char) -> bool { matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFE00..=0xFE0F | 0xE0000..=0xE01EF) || c.is_control() }
fn is_turned(c: char) -> bool { matches!(c as u32, 0x0590..=0x08FF | 0x200F | 0x202B | 0x202E | 0x2067 | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF) }
/// Written without spaces: a line may end after any of them.
fn is_free(c: char) -> bool { matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7FF | 0xF900..=0xFAFF | 0xFF00..=0xFF60 | 0x20000..=0x3FFFF) }

/// How heavy letters are drawn: under 1 is heavier. Light ones on dark and dark ones on light differ, measured against the C# version's picture.
const LIGHT: f32 = 0.85;
const DARK: f32 = 0.82;
fn curve(to: f32) -> [u8; 256] { std::array::from_fn(|i| ((i as f32 / 255.0).powf(to) * 255.0).round() as u8) }

impl Default for Text { fn default() -> Self { Self::new() } }
impl Text {
    pub fn new() -> Text {
        let mut dirs: Vec<PathBuf> = vec![];
        if cfg!(windows) {
            dirs.push(PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts"));
            if let Some(l) = std::env::var_os("LOCALAPPDATA") { dirs.push(PathBuf::from(l).join("Microsoft\\Windows\\Fonts")); }
        } else {
            for d in ["/usr/share/fonts", "/usr/local/share/fonts", "/run/host/fonts"] { dirs.push(d.into()); }
            if let Some(h) = std::env::var_os("HOME").map(PathBuf::from) { dirs.push(h.join(".local/share/fonts")); dirs.push(h.join(".fonts")); }
        }
        Text::within(dirs)
    }
    /// With the fonts of these folders alone.
    pub fn within(dirs: Vec<PathBuf>) -> Text {
        let mut me = Inner { find: Finder { dirs, names: None }, fonts: vec![], opened: HashMap::new(), plain: None, strong: None, signs: None, height: 1.330_078_1, base: 1.079_101_6, shaping: None, scaling: None, runs: Keep::new(24_000), drawn: Keep::new(300_000), light: curve(LIGHT), dark: curve(DARK) };
        for (plain, strong) in PLAIN {
            let Some(p) = me.open(plain, false) else { continue };
            me.plain = Some(p);
            me.strong = me.open(strong, true).or(Some(p));
            let m = me.fonts[p as usize].at.metrics(&[]);
            let em = m.units_per_em as f32;
            me.height = (m.ascent + m.descent + m.leading) / em;
            me.base = (m.ascent + m.leading / 2.0) / em;
            break;
        }
        me.signs = me.open("SegoeIcons.ttf", false).or_else(|| me.open("segmdl2.ttf", false));
        Text { me: RefCell::new(me) }
    }
    /// Whether the font with the icons is there. If not, they are drawn as lines.
    pub fn has_signs(&self) -> bool { self.me.borrow().signs.is_some() }
    pub fn line_height(&self, size: f32) -> f32 { self.me.borrow().height * size }
    /// Lets go of what was drawn, as when all menus are closed. The fonts stay.
    pub fn rest(&self) { let me = &mut *self.me.borrow_mut(); me.runs.clear(); me.drawn.clear(); me.shaping = None; me.scaling = None; }
    pub fn width(&self, text: &str, size: f32, face: Face) -> f32 { self.me.borrow_mut().run(text, size, face).width }

    /// One line, cut with an ellipsis where it gets wider than `most`; or, if it wraps, as many as it takes. A "\n" always starts a line.
    pub fn lay(&self, spans: &[Span], most: f32, wraps: bool, cuts: bool) -> Block { Layer { me: &mut self.me.borrow_mut(), spans, all: vec![], out: Block::default() }.lay(most, wraps, cuts) }

    /// `at` in pixels: the left top of the block. `align`: 0 left, 0.5 middle, 1 right in that width.
    pub fn draw(&self, to: &mut Canvas, spans: &[Span], block: &Block, at: (f32, f32), scale: f32, width: f32, align: f32) {
        let me = &mut *self.me.borrow_mut();
        for l in &block.lines {
            let base = (at.1 + (l.top + l.base) * scale).round() as i32;
            let high = (l.height * scale) as i32 + 1;
            if base + high < to.clip.t || base - 2 * high > to.clip.b { continue; }
            let left = at.0 + ((width - l.width) * align * scale).max(0.0);
            for p in &l.pieces {
                let s = &spans[p.span as usize];
                let is_light = s.color.r as u32 * 3 + s.color.g as u32 * 6 + s.color.b as u32 > 1000;
                for g in &p.run.glyphs[p.glyphs.0 as usize..p.glyphs.1 as usize] {
                    let x = left + (p.x + g.x) * scale;
                    let Some(d) = me.glyph(g.font, g.id, s.size * scale, ((x - x.floor()) * 4.0) as u8) else { continue };
                    let place = (x.floor() as i32 + d.at.0, base - d.at.1 - (g.y * scale).round() as i32);
                    if d.is_color { to.picture(place, d.size, &d.px); } else { to.mask(place, d.size, &d.px, Some(if is_light { &me.light } else { &me.dark }), s.color); }
                }
            }
        }
    }
}

/// One letter of all spans.
struct Letter { span: u16, run: Rc<Run>, n: usize, from: usize }
impl Letter {
    fn c(&self) -> &Cluster { &self.run.clusters[self.n] }
    fn start(&self) -> usize { self.from + self.c().start as usize }
    fn end(&self) -> usize { self.from + self.c().end as usize }
}
struct Layer<'a> { me: &'a mut Inner, spans: &'a [Span], all: Vec<Letter>, out: Block }
impl Layer<'_> {
    fn lay(mut self, most: f32, wraps: bool, cuts: bool) -> Block {
        let whole: String = self.spans.iter().map(|s| s.text.as_str()).collect();
        let mut from = 0;
        for (i, s) in self.spans.iter().enumerate() {
            for part in s.text.split_inclusive('\n') {
                let words = part.strip_suffix('\n').unwrap_or(part);
                if !words.is_empty() { let run = self.me.run(words, s.size, s.face); for n in 0..run.clusters.len() { self.all.push(Letter { span: i as u16, run: run.clone(), n, from }); } }
                from += part.len();
            }
        }
        let mut i = 0;
        let mut at = 0;
        for part in whole.split('\n') {
            let end = at + part.len();
            let mut j = i;
            let mut wide = 0.0;
            while j < self.all.len() && self.all[j].start() < end { wide += self.all[j].c().width; j += 1; }
            if wide <= most + 0.01 || !wraps && !cuts { self.finish(i, j, at, end, None); }
            else if wraps { self.wrap(i, j, at, end, most, &whole); }
            else {
                let (mut n, mut sum) = (i, 0.0);
                while n < j {
                    let s = &self.spans[self.all[n].span as usize];
                    if sum + self.all[n].c().width + self.me.run("\u{2026}", s.size, s.face).width > most { break; }
                    sum += self.all[n].c().width;
                    n += 1;
                }
                let to = if n > i { self.all[n - 1].end() } else { at };
                self.finish(i, n, at, to, Some(self.all[n.saturating_sub(1).max(i)].span));
                self.out.is_cut = true;
            }
            i = j;
            at = end + 1;
        }
        self.out
    }

    fn wrap(&mut self, mut i: usize, j: usize, mut at: usize, end: usize, most: f32, whole: &str) {
        while i < j {
            let (mut n, mut sum, mut cut) = (i, 0.0, i);
            while n < j {
                let c = &self.all[n];
                if !c.c().space && sum + c.c().width > most && n > i { break; }
                sum += c.c().width;
                n += 1;
                let last = whole[..c.end()].chars().next_back().unwrap_or(' ');
                let next = whole[c.end()..].chars().next().unwrap_or(' ');
                if c.c().space || matches!(last, '-' | '/' | '\u{2013}' | '\u{2014}') && next.is_alphabetic() || (is_free(last) || is_free(next)) && next.is_alphanumeric() { cut = n; }
            }
            if n < j && cut > i { n = cut; }
            let to = if n < j { self.all[n].start() } else { end };
            // Spaces at the end of a line take no room.
            let mut see = n;
            if n < j { while see > i && self.all[see - 1].c().space { see -= 1; } }
            self.finish(i, see, at, to, None);
            i = n;
            at = to;
        }
    }

    fn finish(&mut self, i: usize, j: usize, start: usize, end: usize, dots: Option<u16>) {
        let all = &self.all[i..j];
        let mut l = Line { top: self.out.height, start, end, ..Default::default() };
        let first = [0u16];
        for s in all.iter().map(|c| c.span).chain(first.into_iter().filter(|_| all.is_empty())).chain(dots) {
            let Some(s) = self.spans.get(s as usize) else { continue };
            let (h, b) = if s.face == Face::Signs { (s.size, s.size) } else { (s.size * self.me.height, s.size * self.me.base) };
            l.height = l.height.max(h);
            l.base = l.base.max(b);
        }
        // Letters written from right to left are turned round here, level by level, as Unicode has it.
        let mut order: Vec<usize> = (0..all.len()).collect();
        for level in (1..=all.iter().map(|c| c.c().level).max().unwrap_or(0)).rev() {
            let mut n = 0;
            while n < order.len() {
                let mut m = n;
                while m < order.len() && all[order[m]].c().level >= level { m += 1; }
                order[n..m].reverse();
                n = m.max(n + 1);
            }
        }
        for c in order.into_iter().map(|n| &all[n]) {
            let w = c.c().width;
            l.stops.push(if c.c().level & 1 == 1 { (c.start(), c.end(), l.width + w, l.width) } else { (c.start(), c.end(), l.width, l.width + w) });
            let glyphs = c.c().glyphs;
            if glyphs.0 != glyphs.1 { l.pieces.push(Piece { run: c.run.clone(), glyphs, x: l.width, span: c.span }); }
            l.width += w;
        }
        if let Some(span) = dots {
            let s = &self.spans[span as usize];
            let run = self.me.run("\u{2026}", s.size, s.face);
            let w = run.width;
            l.pieces.push(Piece { glyphs: (0, run.glyphs.len() as u32), run, x: l.width, span });
            l.width += w;
        }
        self.out.width = self.out.width.max(l.width);
        self.out.height += l.height;
        self.out.lines.push(l);
    }
}

impl Inner {
    fn open(&mut self, name: &str, is_strong: bool) -> Option<u16> {
        let key = (name.to_string(), is_strong);
        if let Some(f) = self.opened.get(&key) { return *f; }
        let got = self.find.get(name).and_then(|p| {
            let file = std::fs::File::open(p).ok()?;
            // Mapped: only the parts in use take memory, and all programs share that. It is never let go, as there are only a few.
            // SAFETY: a font file of the system is replaced, not written over, while programs have it open.
            let map: &'static memmap2::Mmap = Box::leak(Box::new(unsafe { memmap2::Mmap::map(&file) }.ok()?));
            let at = FontRef::from_index(map, 0)?;
            let can_vary = at.variations().any(|v| v.tag() == u32::from_be_bytes(*b"wght"));
            let coords = if can_vary { at.variations().normalized_coords([("wght", if is_strong { 600.0 } else { 400.0 }), ("opsz", 10.5)]).collect() } else { vec![] };
            Some(Font { at, coords, bolder: 0.0 })
        });
        let got = got.map(|f| { self.fonts.push(f); (self.fonts.len() - 1) as u16 });
        self.opened.insert(key, got);
        got
    }

    fn has(&self, font: u16, g: &str) -> bool { let m = self.fonts[font as usize].at.charmap(); g.chars().all(|c| is_silent(c) || m.map(c) != 0) }

    fn font_for(&mut self, g: &str, main: u16, is_japanese: bool) -> u16 {
        let first = g.chars().next().unwrap_or(' ');
        if is_emoji(first) || g.contains('\u{FE0F}') { for n in EMOJI { if let Some(f) = self.open(n, false).filter(|f| self.fonts[*f as usize].at.charmap().map(first) != 0) { return f; } } }
        if self.has(main, g) { return main; }
        for n in others(first, is_japanese).iter().chain(LAST) { if let Some(f) = self.open(n, false).filter(|f| self.has(*f, g)) { return f; } }
        main
    }

    fn run(&mut self, text: &str, size: f32, face: Face) -> Rc<Run> {
        let key = (text.to_string(), (size * 16.0) as u32, face);
        if let Some(r) = self.runs.get(&key, |r| r.clusters.len() + 20) { return r; }
        let r = Rc::new(self.shape(text, size, face));
        self.runs.put(key, r.clone(), text.len() + 20);
        r
    }

    fn shape(&mut self, text: &str, size: f32, face: Face) -> Run {
        let mut out = Run::default();
        let Some(main) = (match face { Face::Plain => self.plain, Face::Strong => self.strong, Face::Signs => self.signs }) else {
            // No font at all: the room is kept, and nothing is drawn.
            for (at, g) in text.grapheme_indices(true) { out.clusters.push(Cluster { start: at as u32, end: (at + g.len()) as u32, width: size * 0.5, glyphs: (0, 0), level: 0, space: g == " " }); out.width += size * 0.5; }
            return out;
        };
        let levels = text.chars().any(is_turned).then(|| unicode_bidi::BidiInfo::new(text, Some(unicode_bidi::Level::ltr())).levels);
        let is_japanese = text.chars().any(|c| matches!(c as u32, 0x3040..=0x30FF));
        // What has one font, one direction and one alphabet is shaped together.
        let mut parts: Vec<(usize, usize, u16, u8, Script)> = vec![];
        for (at, g) in text.grapheme_indices(true) {
            let font = if g.is_ascii() { main } else { self.font_for(g, main, is_japanese) };
            let level = levels.as_ref().map_or(0, |l| l[at].number());
            let script = g.chars().next().map_or(Script::Common, |c| c.script());
            let is_common = matches!(script, Script::Common | Script::Inherited | Script::Unknown);
            match parts.last_mut() {
                Some(p) if p.2 == font && p.3 == level && (is_common || p.4 == script || p.4 == Script::Common) => { p.1 = at + g.len(); if !is_common { p.4 = script; } }
                _ => parts.push((at, at + g.len(), font, level, if is_common { Script::Common } else { script })),
            }
        }
        let shaping = self.shaping.get_or_insert_with(|| ShapeContext::with_max_entries(8));
        for (from, to, font, level, script) in parts {
            let f = &self.fonts[font as usize];
            let direction = if level & 1 == 1 { Direction::RightToLeft } else { Direction::LeftToRight };
            let mut s = shaping.builder(f.at).size(size).script(if script == Script::Common { Script::Latin } else { script }).direction(direction).normalized_coords(f.coords.iter()).build();
            s.add_str(&text[from..to]);
            s.shape_with(|c| {
                let first = out.glyphs.len() as u32;
                let mut x = 0.0;
                for g in c.glyphs { out.glyphs.push(Glyph { font, id: g.id, x: x + g.x, y: g.y }); x += g.advance; }
                let (start, end) = (from as u32 + c.source.start, from as u32 + c.source.end);
                let words = &text[start as usize..end as usize];
                // Signs without a look of their own. A tab is a wide space.
                if words == "\t" { out.glyphs.truncate(first as usize); x = size * 2.0; } else if !words.is_empty() && words.chars().all(is_silent) { out.glyphs.truncate(first as usize); x = 0.0; }
                out.clusters.push(Cluster { start, end, width: x, glyphs: (first, out.glyphs.len() as u32), level, space: words.chars().all(|c| c == ' ' || c == '\t') });
                out.width += x;
            });
        }
        out
    }

    fn glyph(&mut self, font: u16, id: u16, size: f32, sub: u8) -> Option<Rc<Drawn>> {
        let key = (font, id, (size * 8.0).round() as u32, sub);
        if let Some(d) = self.drawn.get(&key, |d| d.px.len() + 64) { return (d.size.0 > 0).then_some(d); }
        let f = &self.fonts[font as usize];
        let mut scaler = self.scaling.get_or_insert_with(|| ScaleContext::with_max_entries(8)).builder(f.at).size(size).hint(true).normalized_coords(f.coords.iter()).build();
        let image = Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline]).offset(Vector::new(sub as f32 / 4.0 + 0.125, 0.0)).embolden(f.bolder * size).render(&mut scaler, id);
        let d = Rc::new(image.map_or_else(Drawn::default, |i| { let p = i.placement; Drawn { is_color: i.content == Content::Color, at: (p.left, p.top), size: (p.width as i32, p.height as i32), px: i.data } }));
        self.drawn.put(key, d.clone(), d.px.len() + 64);
        (d.size.0 > 0).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Color;
    fn s(t: &str) -> Vec<Span> { vec![Span { text: t.into(), color: Color::WHITE, size: 12.0, face: Face::Plain }] }
    #[test]
    fn cuts_wraps_and_finds_the_caret() {
        let t = Text::new();
        let b = t.lay(&s("a file with quite a long name.txt"), 80.0, false, true);
        assert!(b.is_cut && b.width <= 80.0 && b.width > 60.0 && b.lines.len() == 1, "{}", b.width);
        let words = "one two three four five six seven";
        let b = t.lay(&s(words), 60.0, true, false);
        assert!(b.lines.len() >= 3 && b.lines.iter().all(|l| l.width <= 60.0));
        assert_eq!(b.lines.iter().map(|l| &words[l.start..l.end]).collect::<String>(), words, "no letter is lost");
        let b = t.lay(&s("ab\n\ncd\n"), 500.0, true, false);
        assert_eq!(b.lines.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(), [(0, 2), (3, 3), (4, 6), (7, 7)]);
        for (w, n) in [("", 1), ("\n", 2), ("\n\n", 3), ("a", 1), ("a\n", 2), ("\na", 2), ("a\nb", 2), ("\n\na", 3)] { let b = t.lay(&s(w), 500.0, true, false); assert_eq!(b.lines.len(), n, "{w:?}"); assert!((b.height - n as f32 * 15.96).abs() < 0.1 || !cfg!(windows)); }
        let l = &t.lay(&s("hello"), 500.0, false, false).lines[0];
        assert!(l.x_of(0) == 0.0 && l.x_of(5) == l.width && l.at_x(l.x_of(3)) == 3 && l.at_x(999.0) == 5);
        assert!(t.lay(&s(&"x".repeat(400)), 60.0, true, false).lines.iter().all(|l| l.width <= 60.0), "a word longer than a line");
    }
    #[test]
    fn other_alphabets() {
        let t = Text::new();
        for w in ["Привет мир", "日本語のチャット", "中文聊天", "한국어", "สวัสดี", "नमस्ते", "שלום", "مرحبا", "😀 👩‍👩‍👧 🇸🇪 ❤️", "e\u{301}", "\u{0}\u{7}\u{200B}", "\u{10FFFF}", "a\tb", "ab שלום 12 مرحبا cd"] {
            let b = t.lay(&s(w), 500.0, false, true);
            let mut px = vec![0; 500 * 30 * 4];
            t.draw(&mut Canvas::new(&mut px, 500, 30), &s(w), &b, (0.0, 0.0), 1.0, 500.0, 0.0);
            for n in 0..40 { t.lay(&s(w), n as f32, false, true); t.lay(&s(w), n as f32, true, false); }
        }
        if cfg!(windows) {
            let mut me = t.me.borrow_mut();
            for w in ["Привет", "日本語のチャット", "中文聊天", "한국어", "สวัสดี", "नमस्ते", "שלום", "مرحبا", "😀"] { let r = me.run(w, 12.0, Face::Plain); assert!(!r.glyphs.is_empty() && r.glyphs.iter().all(|g| g.id != 0), "{w}: every letter is found"); }
        }
        let l = &t.lay(&s("ab שלום"), 500.0, false, false).lines[0];
        assert!(l.x_of(3) > l.x_of(5), "Hebrew goes from right to left");
        assert_eq!(Text::within(vec![]).lay(&s("no fonts at all"), 500.0, false, true).lines.len(), 1);
    }
}
