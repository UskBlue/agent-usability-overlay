//! Puts small windows on another app's title bar, and keeps them there: see PLATFORM.md.
mod api;
mod drag;
pub mod keys;
mod place;
mod target;
pub use api::*;
pub use keys::Combo;
pub use place::*;
pub use target::Target;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::run;
#[cfg(windows)]
#[doc(hidden)]
pub use windows::testing;

// Also built for the tests in Windows, so that it is known to build.
#[cfg(any(not(windows), test))]
mod linux;
#[cfg(not(windows))]
pub use linux::run;
