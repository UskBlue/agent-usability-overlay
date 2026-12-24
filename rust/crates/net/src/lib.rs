//! My PCs (over Tailscale: `Link`, by hand: `Pcs`), the overlay's own updates and a small HTTPS reader. No drawing: see NET.md for the menu.
pub mod get;
pub mod js;
mod kept;
mod link;
mod listen;
pub mod list;
pub mod menu;
mod pcs;
pub mod repo;
pub mod update;
pub use link::{Link, Net, Peer};
pub use list::{answer, merge};
pub use pcs::{here, Pc, Pcs};

#[cfg(test)]
mod testing;
#[cfg(all(test, windows))]
mod interop_tests;
