/// A piece of the title bar, in pixels from the window's left edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span { pub l: i32, pub r: i32 }

impl Span {
    pub const fn new(l: i32, r: i32) -> Span { Span { l, r } }

    /// The place for Sync, whose left end is at the least `from`: as far from the app's last button on the left, and from the sidebar's line,
    /// as it is from the top of the window.
    pub fn fit_sync(taken: &[Span], from: i32, to: i32, width: i32, top: i32) -> Option<i32> { Span::fit(taken, from, to, width, from, top) }

    /// The place for something this wide that is nearest to where it wants to be and covers nothing; None if there is none.
    pub fn fit(taken: &[Span], from: i32, to: i32, width: i32, want: i32, gap: i32) -> Option<i32> {
        let places = [from.max(want.min(to - width)), from, to - width].into_iter().chain(taken.iter().flat_map(|s| [s.l - gap - width, s.r + gap]));
        places.filter(|&x| x >= from && x + width <= to && taken.iter().all(|s| x + width + gap <= s.l || x >= s.r + gap)).min_by_key(|x| (x - want).abs())
    }
}
