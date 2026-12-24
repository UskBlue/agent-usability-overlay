//! While a window is dragged to the top of the screen, Windows shows its snap bar and draws the window small, but still tells its full size.
//! The overlay can't shrink along, so it is out of sight until the window is let go or dragged away from there.
#![cfg_attr(not(windows), allow(dead_code))]
use crate::api::Rect;

/// When the snap bar is down, told from the pointer alone, as measured on Windows 11: it comes down once the pointer is at the very top,
/// the window is small while the pointer is on it, and it goes back up about half a second after the pointer went well below it.
/// Until then the window gets small again as soon as the pointer is back on the bar.
#[derive(Default)]
pub struct SnapBar { is_down: bool, below: Option<u32> }
impl SnapBar {
    /// The pointer's distance from the top of the screen, and the time in milliseconds.
    pub fn hides(&mut self, y: f64, now: u32) -> bool {
        if y < 12.0 { self.is_down = true; }
        if y < 150.0 { self.below = None; } else {
            match self.below { None => self.below = Some(now), Some(b) if now.wrapping_sub(b) > 600 => self.is_down = false, _ => {} }
        }
        self.is_down && y < 125.0
    }
}

struct Now { bar: SnapBar, start: (i32, i32), monitor: isize, is_resized: bool, is_away: bool }
#[derive(Default)]
pub struct Drag(Option<Now>);
impl Drag {
    pub fn is_on(&self) -> bool { self.0.is_some() }
    pub fn let_go(&mut self) { self.0 = None; }
    /// One look at a drag. Every look must come here, or a short visit to the top of the screen is missed.
    pub fn step(&mut self, p: (i32, i32), monitor: isize, screen_top: i32, frame: Rect, scale: f64, now: u32) -> bool {
        // Only asked at the start whether it is a resize: in a fast move the pointer is ahead of the window.
        let d = self.0.get_or_insert_with(|| Now { bar: SnapBar::default(), start: p, monitor, is_resized: is_at_edge(p, frame, screen_top, scale), is_away: false });
        if monitor != d.monitor { d.monitor = monitor; d.bar = SnapBar::default(); }
        if ((p.0 - d.start.0).abs() + (p.1 - d.start.1).abs()) as f64 > 30.0 * scale { d.is_away = true; }
        let hides = d.bar.hides((p.1 - screen_top) as f64 / scale, now);
        !d.is_resized && d.is_away && hides
    }
}

pub fn is_at_edge(p: (i32, i32), f: Rect, screen_top: i32, scale: f64) -> bool {
    let (x, y, edge) = (p.0 as f64, p.1 as f64, 6.0 * scale);
    x < f.l as f64 + edge || x > f.r as f64 - edge || y < f.t as f64 + edge && f.t > screen_top || y > f.b as f64 - edge
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A real drag, in and out of the bar again and again: milliseconds, the pointer's place, and 1 where Windows was seen to draw the window small.
    const DRAG: &[u32] = &[ 0,100,0, 83,330,0, 174,300,0, 248,155,0, 329,70,0, 403,25,0, 642,20,0, 730,0,0, 797,0,0, 855,0,0, 920,0,0, 980,5,0, 1047,20,0, 1123,55,1, 1179,70,1, 1246,75,1, 1372,70,1, 1430,70,1, 1497,70,1, 1570,65,1, 1628,65,1, 1880,70,1, 1964,105,1, 2040,215,0, 2097,245,0, 2162,250,0, 2220,255,0, 2597,250,0, 2678,240,0, 2753,100,0, 2830,30,0, 2916,10,0, 2982,0,0, 3041,0,0, 3170,0,0, 3248,5,0, 3314,50,1, 3373,70,1, 3438,80,1, 3522,85,1, 3645,80,1, 4479,85,1, 4550,110,1, 4615,140,0, 4688,170,0, 4754,185,0, 5188,180,0, 5255,175,0, 5313,155,0, 5382,25,0, 5440,0,0, 5509,0,0, 5572,0,0, 5629,0,0, 5697,0,0, 5755,15,0, 5824,95,1, 5882,135,0, 5946,135,0, 6071,130,0, 6143,115,0, 6215,95,1, 6273,90,1, 6340,90,0, 6654,95,0, 6713,100,0, 9331,120,1, 9399,140,0, 9470,140,0, 9537,135,0, 9596,120,0, 9722,125,0, 9846,130,0, 9911,135,0, 10047,110,0, 10113,50,1, 10181,35,1, 10313,35,0, 10379,40,0, 10437,45,0, 10505,55,0, 10578,60,0, 10704,65,0, 10763,70,0, 10820,80,0, 10887,85,0, 10946,90,0, 11071,95,0, 11140,170,0, 11207,215,0, 11337,200,0, 11404,155,0, 11462,120,0, 11531,100,1, 11607,95,1, 11746,100,1, 11823,110,1, 11882,115,0, 12003,120,0, 12129,115,0, 12198,100,1, 12256,85,1, 12323,80,1, 12379,85,1, 12446,90,1, 12504,95,1, 12571,100,1, 12629,105,1, 12699,120,0, 12771,130,0, 12895,125,0, 12964,95,1, 13040,80,1, 13228,85,1, 14236,90,1, 15862,95,1 ];
    #[test]
    fn recorded() {
        let (mut bar, mut small, mut missed, mut normal, mut gone) = (SnapBar::default(), 0, 0, 0, 0);
        for d in DRAG.chunks(3) {
            let hides = bar.hides(d[1] as f64, d[0]);
            if d[2] == 1 { small += 1; missed += !hides as i32; } else if d[1] >= 125 { normal += 1; gone += hides as i32; }
        }
        assert!(small > 30 && normal > 20, "{small} {normal}");
        assert_eq!((missed, gone), (0, 0));
    }
    #[test]
    fn stays_for_a_normal_drag() {
        let mut b = SnapBar::default();
        let got = [(30, 0), (100, 100), (3, 200), (100, 300), (200, 400), (100, 700), (200, 800), (210, 1500), (100, 1600)].map(|(y, at)| b.hides(y as f64, at) as u8);
        assert_eq!(got, [0, 0, 1, 1, 0, 1, 0, 0, 0], "and once the bar has gone up again");
    }
    #[test]
    fn a_resize_is_no_drag() {
        let low = Rect::new(200, 300, 1400, 1100);
        assert!(is_at_edge((203, 400), low, 0, 1.0) && is_at_edge((700, 303), low, 0, 1.0) && !is_at_edge((700, 320), low, 0, 1.0) && !is_at_edge((700, 2), Rect::new(0, 0, 1400, 800), 0, 1.0));
    }
    #[test]
    fn between_screens() {
        // Where the pointer goes, on screens one above the other; 1 where the overlay must be gone.
        let moved = |grab: i32, ys: &[i32]| {
            let mut d = Drag::default();
            ys.iter().enumerate().map(|(i, y)| if d.step((700, *y), if *y < 0 { 1 } else { 2 }, if *y < 0 { -1080 } else { 0 }, Rect::new(200, y - grab, 1400, y - grab + 800), 1.0, i as u32 * 60) { '1' } else { '0' }).collect::<String>()
        };
        assert_eq!([moved(22, &[500, 200, 50, -50, -200, -370, -450]), moved(22, &[-600, -300, -100, -30, 130, 300])], ["0000000", "000000"], "stays while the app is moved between screens above each other");
        assert_eq!([moved(22, &[22, 10, 0, 0, 30, 55, 80, 100, 130]), moved(22, &[5, 5, 5])], ["000001110", "000"], "grabbed near the top and moved up: gone on the snap bar, not at a click");
    }
}
