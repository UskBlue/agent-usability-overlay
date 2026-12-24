/// The system's own number for a window: an HWND on Windows.
pub type WindowId = isize;

/// Where something is on the screen, in real pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
impl Place {
    pub const fn new(l: i32, t: i32, r: i32, b: i32) -> Place { Place { l, t, r, b } }
    pub fn width(&self) -> i32 { self.r - self.l }
    pub fn height(&self) -> i32 { self.b - self.t }
    pub(crate) fn is_sized(&self) -> bool { self.width() > 3 && self.height() > 3 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Button, SplitButton, Link, Edit, ComboBox, Tab, CheckBox, RadioButton, MenuItem, Text, Image, ToolBar, Group, Document, Other(i32) }
impl Kind {
    /// What the overlay must not cover.
    pub(crate) fn is_solid(self) -> bool { !matches!(self, Kind::ToolBar | Kind::Group | Kind::Document | Kind::Other(_)) }
}

/// Why there is no answer: it is no longer there, or anything else, such as an app that is busy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail { Gone, Busy }

/// How much to ask for. Only `All` gives pieces that can be asked again; the others are cheaper for the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask { All, Places, PlacesAndNames }

/// One thing on the screen, as it was when asked for. Dropping the piece gives its memory back, also the app's.
#[derive(Debug)]
pub struct Kid<P> { pub piece: P, pub place: Place, pub kind: Kind, pub name: String, pub scrolls: bool }

/// What a system can tell about windows. Windows has UI Automation (`Uia`), Linux would have AT-SPI. Used by one thread only.
pub trait Screen {
    type Piece;
    /// Where the window is, without its shadow; None if there is no such window.
    fn frame(&self, window: WindowId) -> Option<Place>;
    /// 1 at 96 dpi.
    fn scale(&self, window: WindowId) -> f64;
    /// What the window is called now. Must not wait for the app.
    fn title(&self, window: WindowId) -> String;
    /// Whether the window is in front and the PC was used in the last 10 seconds.
    fn is_used(&self, window: WindowId) -> bool;
    /// Milliseconds, from any start.
    fn now(&self) -> u64;
    fn root(&self, window: WindowId) -> Result<Self::Piece, Fail>;
    /// What is directly in it.
    fn kids(&self, of: &Self::Piece, ask: Ask) -> Result<Vec<Kid<Self::Piece>>, Fail>;
    /// The address of a page.
    fn address(&self, of: &Self::Piece) -> Result<String, Fail>;
}
