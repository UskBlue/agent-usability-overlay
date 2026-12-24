//! All menus but Usage and Logistics, as pure functions from plain data to a tree. See MENUS.md.
mod act;
mod draw;
mod state;
pub use act::*;
pub use draw::draw;
pub use state::*;

#[cfg(test)]
mod tests;
