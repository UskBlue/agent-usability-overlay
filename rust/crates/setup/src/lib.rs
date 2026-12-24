//! Putting the overlay on a PC, taking it off again, starting it with its app, and the rules for its start and end. See SETUP.md.
pub mod back;
pub mod dry;
#[doc(hidden)]
pub mod fake;
pub mod files;
pub mod find;
pub mod install;
pub mod life;
pub mod sample;
pub mod system;
pub mod task;
pub mod uninstall;
#[cfg(windows)]
pub mod windows;
pub use install::{install, Options};
pub use system::{Places, System, Tone};
pub use uninstall::uninstall;
