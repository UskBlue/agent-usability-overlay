//! Puts the parts of the overlay together: what a click, a key, a new reading or a timer leads to. From `Bar` and `Program` in C#.
mod core;
mod outside;
mod sheet;
pub mod page;
pub use crate::core::{Core, Post};
pub use outside::{open, real, Outside, Vault, Watching};
