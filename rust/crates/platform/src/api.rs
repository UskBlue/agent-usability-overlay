//! What the overlay and a desktop system say to each other. No types of Windows or Linux in here: see PLATFORM.md.
use crate::{keys::Combo, place::Taken, target::Target};
use overlay_model::Trouble;
use std::{sync::Arc, time::{Duration, Instant}};

/// In the screen's real pixels, or in those of one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
impl Rect {
    pub fn new(l: i32, t: i32, r: i32, b: i32) -> Self { Rect { l, t, r, b } }
    pub fn wide(&self) -> i32 { self.r - self.l }
    pub fn high(&self) -> i32 { self.b - self.t }
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.l && x < self.r && y >= self.t && y < self.b }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size { pub w: i32, pub h: i32 }

/// A picture: rows from the top down without gaps, 4 bytes a pixel in the order blue, green, red, alpha, with the colours already
/// multiplied by the alpha. Clicks go through a pixel whose alpha is 0. Cheap to clone: the bytes are shared.
#[derive(Clone, Default, PartialEq)]
pub struct Pixels { pub size: Size, pub data: Arc<Vec<u8>> }
impl Pixels {
    /// Fails if there are not exactly width x height x 4 bytes.
    pub fn new(w: i32, h: i32, data: Vec<u8>) -> Result<Self, Trouble> {
        if w < 0 || h < 0 || data.len() != w as usize * h as usize * 4 { return Err(Trouble::new(format!("a picture of {w} x {h} with {} bytes", data.len()))); }
        Ok(Pixels { size: Size { w, h }, data: Arc::new(data) })
    }
    /// One colour all over, as blue, green, red, alpha.
    pub fn plain(w: i32, h: i32, color: [u8; 4]) -> Self {
        let size = Size { w: w.max(0), h: h.max(0) };
        Pixels { size, data: Arc::new(color.repeat(size.w as usize * size.h as usize)) }
    }
    pub fn is_empty(&self) -> bool { self.size.w <= 0 || self.size.h <= 0 }
}
impl std::fmt::Debug for Pixels { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Pixels({} x {})", self.size.w, self.size.h) } }

/// The three small windows. Right: Logistics and usage. Middle: GalleryWalk and the others in the middle. Left: Sync and the dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part { Right, Middle, Left }
impl Part { pub const ALL: [Part; 3] = [Part::Right, Part::Middle, Part::Left]; }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape { Full, Tight }

/// How one part looks. It is given both ways at once, so that a window that gets narrower never has to wait for a drawing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Face {
    /// With all its words. An empty picture means that the person has hidden all of this part.
    pub full: Pixels,
    /// Without words, for when there is no room. None if that would look the same.
    pub tight: Option<Pixels>,
    /// While some button shows other words for a moment ("Sending..."): how wide `full` is with its usual words. Longer words may then not push the part away.
    pub usual_width: Option<i32>,
}

/// Any number of the app's own choice.
pub type MenuId = u32;
pub type TimerId = u32;
/// The app's window as its system numbers it: a window handle in Windows.
pub type WindowId = u64;

/// What a menu hangs under: a button's rectangle in the pixels of its part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor { pub part: Part, pub button: Rect, pub edge: Edge }
/// Which edge of the menu is in line with that edge of the button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge { Left, Right }

/// What makes a menu open or close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// A click on its button; `at` is that of the event. The menu gets the keyboard 300 ms later, or at once if another menu had it.
    Click { at: u32 },
    /// A shortcut: it gets the keyboard at once.
    Key,
    /// By itself: it leaves the keyboard where it is.
    Itself,
}

/// Where something of the mouse happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place { Part(Part, Shape), Menu(MenuId) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button { Left, Right, Middle }

/// In pixels of the window it is about. While a button is held, moves and the release are told also from outside of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mouse {
    Move { x: i32, y: i32 },
    Leave,
    Down { x: i32, y: i32, button: Button, at: u32 },
    /// `at` is when the system saw it, in milliseconds from an unknown start: for `By::Click`.
    Up { x: i32, y: i32, button: Button, at: u32 },
    /// 1.0 is one notch, away from the person.
    Wheel { x: i32, y: i32, notches: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held { pub ctrl: bool, pub alt: bool, pub shift: bool }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key { Escape, Enter, Tab, Backspace, Delete, Left, Right, Up, Down, Home, End, PageUp, PageDown, Letter(char), Digit(u8), F(u8) }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor { #[default] Arrow, Hand, Text }

/// What happens. Each is told on the thread that called `run`, one after the other.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// First of all, and once. The scale is 1.0 until the app's window is found.
    Start,
    /// The app's window has another scaling: draw everything again. 1.25 for 125%.
    Scale(f64),
    /// Whether the overlay can be seen. While not, reading and drawing can wait.
    Shown(bool),
    /// The app's window whose title bar is to be looked at; None while it cannot be seen.
    Window(Option<WindowId>),
    /// Its title bar may have changed: a click, another name, width or focus. Look at it soon, then call `Desk::set_taken`.
    LookSoon,
    /// A part went to its other shape, or out of sight (None).
    Shape { part: Part, shape: Option<Shape> },
    Mouse { on: Place, what: Mouse },
    /// Only while a menu has the keyboard. Escape too: the app closes the menu.
    Key { menu: MenuId, key: Key, held: Held },
    /// Typed text, after accents and input methods.
    Text { menu: MenuId, text: String },
    /// A menu is wanted: answer with `Desk::show_menu` before returning, or it stays closed. `is_quick`: one of a row of quick clicks, so without motion.
    MenuOpening { menu: MenuId, most: Size, is_quick: bool },
    MenuClosed { menu: MenuId },
    /// One that was torn off no longer has the keyboard.
    TornLeft { menu: MenuId },
    /// One of the shortcuts given with `Desk::set_shortcuts`, by its place in the list.
    Shortcut(usize),
    /// Something was copied, by any program. Only while `Desk::watch_copies` is on. What it is, is not told.
    Copied,
    /// Which of the shortcuts can't be used, by place: another program has it, or it types a letter on this keyboard.
    ShortcutsRefused { taken: Vec<usize>, typing: Vec<usize> },
    Timer(TimerId),
    /// Another thread called `Waker::wake`, once or more.
    Woken,
    /// The overlay goes to another of its apps: its place in `Options::targets`. Its window comes right after. Not told of the first one at the start.
    App(usize),
    /// All the apps the overlay sits on have ended. Told again every 3 seconds until `Desk::quit`, or until it is back.
    AppEnded,
}

/// What the overlay can ask for. Everything counts at once, but the parts are put in place after the event is done.
pub trait Desk {
    /// The scaling of the app's window.
    fn scale(&self) -> f64;
    fn is_shown(&self) -> bool;
    fn shape(&self, part: Part) -> Option<Shape>;
    /// Where a part is on the screen; None while it is out of sight. To tell over which part something is dragged.
    fn part_at(&self, part: Part) -> Option<Rect>;
    fn set_part(&mut self, part: Part, face: Face);
    /// What already lies in the title bar, as last seen. The parts keep clear of it.
    fn set_taken(&mut self, taken: Taken);
    fn set_cursor(&mut self, cursor: Cursor);

    /// Opens a menu, or closes it if it is open. Quick clicks are taken together when opening is slow.
    fn toggle_menu(&mut self, menu: MenuId, at: Anchor, by: By);
    /// Its picture: the answer to `MenuOpening`, or a new one for an open menu. Does nothing for a closed one.
    fn show_menu(&mut self, menu: MenuId, picture: Pixels);
    /// The button is at another place in its part.
    fn move_menu(&mut self, menu: MenuId, at: Anchor);
    fn close_menu(&mut self, menu: MenuId);
    fn is_open(&self, menu: MenuId) -> bool;
    /// The open menu lets go of its button and stays where it is, above all windows, under a number of its own, until `close_menu`. It no longer
    /// takes the keyboard, and stays when the app is hidden. No `MenuClosed` is told of it. False when it is not open.
    fn tear_menu(&mut self, menu: MenuId, torn: MenuId) -> bool;
    /// Moves one that was torn off. A part of it always stays on a screen.
    fn move_torn(&mut self, torn: MenuId, dx: i32, dy: i32);
    /// A field in it was clicked: it takes the keyboard, until `drop_torn` or something else is clicked.
    fn type_torn(&mut self, torn: MenuId);
    /// The drag or the typing is over: the app gets the keyboard back, if the menu still had it.
    fn drop_torn(&mut self, torn: MenuId);
    /// Where text is typed in a menu, in its pixels, for input methods.
    fn set_caret(&mut self, menu: MenuId, caret: Rect);
    /// A few words beside the mouse pointer, which never get a click; None takes them away.
    fn set_tip(&mut self, picture: Option<Pixels>);

    /// Fires once; the same number again starts it anew.
    fn set_timer(&mut self, timer: TimerId, after: Duration);
    fn stop_timer(&mut self, timer: TimerId);
    /// Taken only while the app or a menu is in front. `are_paused` while a new one is being picked: that frees them all.
    fn set_shortcuts(&mut self, combos: Vec<Option<Combo>>, are_paused: bool);
    /// While true, logging off waits: files are being written.
    fn hold_log_off(&mut self, is_held: bool);
    fn copy(&mut self, text: &str) -> Result<(), Trouble>;
    fn paste(&mut self) -> Option<String>;
    /// Whether to tell of `Event::Copied`. Off at first.
    fn watch_copies(&mut self, is_on: bool);
    /// The text on the clipboard, but only if it begins with `start` and has no more than `most` letters. Of any other, no more than those first
    /// letters is looked at. None too for what its program marked as not for others, as password managers do.
    fn peek(&mut self, start: &str, most: usize) -> Option<String>;
    /// Whether the person's apps are dark, and whether things may move.
    fn is_dark(&self) -> bool;
    fn can_move(&self) -> bool;
    /// Ends `run` once this event is done.
    fn quit(&mut self);
}

/// Wakes `run` from any thread: it then tells `Event::Woken`. Keep the news itself in a channel.
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);
impl Waker {
    pub fn from_fn(f: impl Fn() + Send + Sync + 'static) -> Self { Waker(Arc::new(f)) }
    pub fn wake(&self) { (self.0)() }
}

pub struct Options {
    /// It sits on whichever of these is in front; on the first one until then.
    pub targets: Vec<Target>,
    /// When to begin to look whether the app has ended; the overlay may be started a little before it.
    pub grace: Duration,
}
impl Options { pub fn new(targets: impl Into<Vec<Target>>) -> Self { Options { targets: targets.into(), grace: Duration::from_secs(20) } } }

#[derive(Default)]
pub(crate) struct Timers(Vec<(Instant, TimerId)>);
#[cfg_attr(not(windows), allow(dead_code))]
impl Timers {
    pub fn stop(&mut self, id: TimerId) { self.0.retain(|t| t.1 != id); }
    pub fn set(&mut self, id: TimerId, at: Instant) { self.stop(id); self.0.push((at, id)); }
    pub fn next(&self) -> Option<Instant> { self.0.iter().map(|t| t.0).min() }
    /// The one that is due longest.
    pub fn take(&mut self, now: Instant) -> Option<TimerId> {
        let first = self.0.iter().enumerate().filter(|(_, t)| t.0 <= now).min_by_key(|(_, t)| t.0)?.0;
        Some(self.0.swap_remove(first).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timers() {
        let (now, mut t) = (Instant::now(), Timers::default());
        let ms = Duration::from_millis;
        t.set(1, now + ms(10)); t.set(2, now + ms(5)); t.set(1, now + ms(20));
        assert_eq!((t.next(), t.take(now)), (Some(now + ms(5)), None));
        assert_eq!([t.take(now + ms(30)), t.take(now + ms(30)), t.take(now + ms(30))], [Some(2), Some(1), None], "in order, and one set again fires once");
        t.set(3, now); t.stop(3);
        assert_eq!(t.next(), None);
    }
    #[test]
    fn pictures() {
        assert!(Pixels::new(2, 2, vec![0; 16]).is_ok() && Pixels::new(2, 2, vec![0; 15]).is_err() && Pixels::new(-1, -4, vec![0; 16]).is_err());
        assert_eq!(Pixels::plain(2, 1, [1, 2, 3, 4]).data.as_slice(), [1, 2, 3, 4, 1, 2, 3, 4]);
        assert!(Pixels::plain(-2, -3, [1; 4]).is_empty());
    }
}
