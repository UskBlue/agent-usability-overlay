//! Looks at the top strip of the app's window through the system's accessibility feature, the one screen readers use: where the app's own
//! icons are, and which chat is on screen. It reads the names of panes and the places of icons there, not the messages, and keeps nothing.
//! See TITLEBAR.md.
pub mod chat;
#[cfg(windows)]
mod drag;
mod look;
pub mod project;
mod recent;
mod screen;
mod span;
mod target;
mod watch;
#[cfg(windows)]
mod windows;

pub use look::{look, look_now, Look, Seen};
pub use recent::Recent;
pub use screen::{Ask, Fail, Kid, Kind, Place, Screen, WindowId};
pub use span::Span;
pub use target::{NameFrom, Target, TargetApp, ANTIGRAVITY, CLAUDE};
pub use watch::{most, pause, Next, Rounds, Watch};
#[cfg(windows)]
pub use crate::windows::{Buttons, Element, Uia};
