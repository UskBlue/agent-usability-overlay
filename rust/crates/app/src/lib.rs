//! Puts the parts of the overlay together: what a click, a key, a new reading or a timer leads to. Each app has a `Core` of its own; `Together` is what they share.
mod core;
mod outside;
mod sheet;
mod talk;
mod together;
pub mod page;
pub use crate::core::{Core, Post};
pub use outside::{open, real, Outside, Vault, Watching};
pub use together::Together;
