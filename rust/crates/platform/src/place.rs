//! Where the parts and the menus go. Only numbers, so that it is the same everywhere.
use crate::{api::*, target::Target};

/// A piece of the title bar, in pixels from the window's left edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span { pub l: i32, pub r: i32 }
impl Span { pub fn new(l: i32, r: i32) -> Self { Span { l, r } } }

/// What lies in the title bar already.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Taken {
    pub spans: Vec<Span>,
    /// How wide the window was then; 0 if that is not known.
    pub wide: i32,
    /// How far below the window's top the middle of the app's icons is; None for the target's own.
    pub middle: Option<i32>,
}
impl Taken {
    /// Where the icons are once the window has another width: those in the right half go along with its right edge.
    pub fn at(&self, wide: i32) -> Vec<Span> {
        self.spans.iter().map(|s| if self.wide == 0 || s.l + s.r < self.wide { *s } else { Span::new(s.l + wide - self.wide, s.r + wide - self.wide) }).collect()
    }
}

/// The place for something this wide that is nearest to where it wants to be and covers nothing; None if there is none.
pub fn fit(taken: &[Span], from: i32, to: i32, width: i32, want: i32, gap: i32) -> Option<i32> {
    let first = [from.max(want.min(to - width)), from, to - width];
    first.into_iter().chain(taken.iter().flat_map(|s| [s.l - gap - width, s.r + gap]))
        .filter(|x| *x >= from && x + width <= to && taken.iter().all(|s| x + width + gap <= s.l || *x >= s.r + gap))
        .min_by_key(|x| (x - want).abs())
}
/// The place for the left part, whose left end is at the least `from`: as far from the app's last button, and from the sidebar's line, as it is from the top of the window.
pub fn fit_left(taken: &[Span], from: i32, to: i32, width: i32, top: i32) -> Option<i32> { fit(taken, from, to, width, from, top) }

/// Where a part goes, from the window's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot { pub shape: Shape, pub x: i32, pub y: i32, pub size: Size }

/// Which parts are without their words now.
#[derive(Debug, Clone, Default)]
pub struct Layout { is_right_tight: bool, is_middle_tight: bool, is_left_tight: bool }

impl Layout {
    /// In the order of `Part::ALL`. None: hidden by the person, or no room at all, as it must not cover the app's own buttons.
    pub fn place(&mut self, target: &Target, scale: f64, wide: i32, taken: &Taken, faces: &[Face; 3]) -> [Option<Spot>; 3] {
        let px = |v: f64| (v * scale).round_ties_even() as i32;
        let (y, gap) = (taken.middle.unwrap_or(px(target.middle)), px(8.0));
        let (from, to) = (px(target.from), wide - px(target.right));
        let mut taken = taken.at(wide);
        // Longer words that only show for a moment may not push all the buttons away.
        let tight = |face: &Face, was: bool, has_room: &dyn Fn(i32) -> bool| face.tight.is_some() && (!has_room(face.usual_width.unwrap_or(face.full.size.w)) || face.usual_width.is_some() && (was || !has_room(face.full.size.w)));
        let spot = |face: &Face, is_tight: bool, at: &dyn Fn(Size) -> Option<i32>| {
            let (shape, picture) = match &face.tight { Some(p) if is_tight => (Shape::Tight, p), _ => (Shape::Full, &face.full) };
            let size = picture.size;
            if picture.is_empty() { None } else { at(size).map(|x| Spot { shape, x, y: y - size.h / 2, size }) }
        };
        let around = |s: &Spot| Span::new(s.x - gap, s.x + s.size.w + gap);

        let [right, middle, left] = faces;
        self.is_right_tight = tight(right, self.is_right_tight, &|w| fit(&taken, from, to, w, to, gap).is_some());
        let right = spot(right, self.is_right_tight, &|s| fit(&taken, from, to, s.w, to - s.w, gap));
        taken.extend(right.as_ref().map(around));

        // As far left as it can be, beside the app's own buttons, with as much room there as above it.
        let beside = |s: Size| fit_left(&taken, px(target.left_from), to, s.w, y - s.h / 2);
        self.is_left_tight = tight(left, self.is_left_tight, &|w| beside(Size { w, h: left.full.size.h }).is_some());
        let left = spot(left, self.is_left_tight, &beside);
        taken.extend(left.as_ref().map(around));

        let centred = |w: i32| fit(&taken, from, to, w, (wide - w) / 2, gap);
        self.is_middle_tight = tight(middle, self.is_middle_tight, &|w| centred(w).is_some());
        let middle = spot(middle, self.is_middle_tight, &|s| centred(s.w));
        [right, middle, left]
    }
}

/// The largest a menu can be. Too tall for the space below: it scrolls. With hardly any space there, it moves up instead.
pub fn menu_room(button: Rect, work: Rect) -> Size { Size { w: work.wide(), h: (work.b - button.b - 4).max(work.high().min(400)) } }

/// Hangs a menu under its button, one edge in line with it, and all of it on the button's screen.
pub fn menu_place(button: Rect, edge: Edge, size: Size, work: Rect) -> (i32, i32) {
    let x = match edge { Edge::Left => button.l, Edge::Right => button.r - size.w };
    (work.l.max(x.min(work.r - size.w)), work.t.max((button.b + 4).min(work.b - size.h)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(t: &Taken, wide: i32) -> String { t.at(wide).iter().map(|s| format!("{}-{}", s.l, s.r)).collect::<Vec<_>>().join(",") }

    #[test]
    fn icons_go_along() {
        let t = Taken { wide: 1000, spans: vec![Span::new(60, 120), Span::new(800, 840)], middle: None };
        assert_eq!([at(&t, 1000), at(&t, 700), at(&t, 1900)], ["60-120,800-840", "60-120,500-540", "60-120,1700-1740"], "the same width, smaller, larger");
        assert_eq!((at(&Taken::default(), 900), at(&Taken { wide: 0, ..t }, 900)), (String::new(), "60-120,800-840".into()), "width not known: nothing moves");
    }
    #[test]
    fn beside_the_sidebar() {
        // Chat and Code end at 279, the sidebar's line is the pixel at 287, and Sync is 91 wide with 9 pixels above it.
        let sync = |line: i32| { let mut s = vec![Span::new(211, 245), Span::new(245, 279)]; if line > 0 { s.push(Span::new(line, line + 1)); } fit_left(&s, 286, 1900, 91, 9) };
        assert_eq!([sync(287), sync(0), sync(60), sync(600), sync(340)], [Some(297), Some(288), Some(288), Some(288), Some(350)]);
    }

    fn face(full: i32, tight: Option<i32>) -> Face { Face { full: Pixels::plain(full, 26, [1; 4]), tight: tight.map(|w| Pixels::plain(w, 26, [1; 4])), usual_width: None } }
    fn shapes(l: &mut Layout, wide: i32, faces: &[Face; 3]) -> String {
        let icons = Taken { wide: 1500, spans: vec![Span::new(60, 120), Span::new(1274, 1306), Span::new(1318, 1350)], middle: None };
        let got = l.place(&Target::claude(), 1.0, wide, &icons, faces);
        // Nothing may lie over anything.
        let mut all = icons.at(wide);
        for s in got.iter().flatten() { all.push(Span::new(s.x, s.x + s.size.w)); assert_eq!(s.y, 9); assert!(s.x >= 286 && s.x + s.size.w <= wide - 144); }
        all.sort_by_key(|s| s.l);
        assert!(all.windows(2).all(|w| w[0].r <= w[1].l), "{wide}: {all:?}");
        got.iter().map(|s| match s { None => '-', Some(s) if s.shape == Shape::Full => 'F', _ => 'T' }).collect()
    }
    #[test]
    fn narrower_and_narrower() {
        let (mut l, faces) = (Layout::default(), [face(200, Some(120)), face(400, Some(180)), face(90, None)]);
        assert_eq!([1500, 1200, 1050, 900, 800, 700, 600, 1500].map(|w| shapes(&mut l, w, &faces)).join(" "), "FFF FTF FTF F-F F-- T-- --- FFF");
    }
    #[test]
    fn words_for_a_moment() {
        let mut l = Layout::default();
        let mut f = [face(200, None), face(300, Some(150)), face(90, None)];
        assert_eq!(shapes(&mut l, 1200, &f), "FFF");
        f[1] = Face { usual_width: Some(300), ..face(700, Some(150)) };
        assert_eq!(shapes(&mut l, 1200, &f), "FTF", "longer words do not push the buttons away");
        f[1] = Face { usual_width: Some(300), ..face(310, Some(150)) };
        assert_eq!(shapes(&mut l, 1200, &f), "FTF", "and do not make it jump while they show");
        f[1] = face(300, Some(150));
        assert_eq!(shapes(&mut l, 1200, &f), "FFF", "the usual ones come back");
        // The left part's own words.
        f[1] = face(0, None);
        f[2] = Face { usual_width: Some(90), ..face(600, Some(90)) };
        assert_eq!(shapes(&mut l, 900, &f), "F-T");
        f[2] = Face { usual_width: Some(90), ..face(100, Some(90)) };
        assert_eq!(shapes(&mut l, 900, &f), "F-T", "stays so while it says something");
        // Buttons with words that were dragged there.
        f[2] = face(500, Some(90));
        assert_eq!([900, 1500, 900].map(|w| shapes(&mut l, w, &f)).join(" "), "F-T F-F F-T", "the words come back with the room");
        f[2] = face(90, None);
        assert_eq!(shapes(&mut l, 900, &f), "F-F");
        assert_eq!(shapes(&mut l, 900, &[face(0, None), face(0, Some(0)), face(0, None)]), "---", "all hidden by the person");
    }
    #[test]
    fn antigravity() {
        // Its title bar as measured, 1416 wide.
        let spans = [(20, 62), (66, 94), (98, 126), (130, 158), (162, 190), (273, 354), (362, 477), (1212, 1240), (1244, 1272), (1276, 1304), (1312, 1340), (1342, 1370), (1372, 1400)].map(|(l, r)| Span::new(l, r));
        let taken = Taken { spans: spans.into(), wide: 1416, middle: Some(25) };
        let got = Layout::default().place(&Target::antigravity(), 1.0, 1416, &taken, &[face(200, None), face(300, None), face(150, None)]).map(|s| s.map(|s| (s.x, s.y)));
        assert_eq!(got, [Some((1004, 12)), Some((655, 12)), Some((489, 12))]);
        for wide in (400..2000).step_by(7) {
            let mut all = taken.at(wide);
            all.extend(Layout::default().place(&Target::antigravity(), 1.0, wide, &taken, &[face(200, None), face(300, None), face(60, None)]).iter().flatten().map(|s| Span::new(s.x, s.x + s.size.w)));
            let icons = &all[..13];
            assert!(all[13..].iter().all(|p| icons.iter().all(|s| p.r <= s.l || p.l >= s.r)), "{wide}");
        }
    }
    #[test]
    fn menus() {
        let (work, size) = (Rect::new(0, 0, 1000, 800), Size { w: 300, h: 200 });
        let b = |l, t| Rect::new(l, t, l + 100, t + 26);
        assert_eq!([menu_place(b(500, 10), Edge::Left, size, work), menu_place(b(500, 10), Edge::Right, size, work)], [(500, 40), (300, 40)]);
        assert_eq!([menu_place(b(850, 10), Edge::Left, size, work), menu_place(b(20, 10), Edge::Right, size, work)], [(700, 40), (0, 40)], "stays on the screen");
        assert_eq!((menu_room(b(0, 10), work).h, menu_room(b(0, 700), work).h, menu_place(b(0, 700), Edge::Left, Size { w: 300, h: 400 }, work)), (760, 400, (0, 400)), "hardly any space below: moves up");
    }
}
