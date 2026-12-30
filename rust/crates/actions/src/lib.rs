//! What the overlay's buttons do, without any drawing: save points, the person's own buttons and keys, GalleryWalk, Continue with New,
//! and the way of a prompt to a chat. Sync has its own crate, which uses `paths`, `savepoint`, `settings` and `sha1` from here.
//! ACTIONS.md lists which function belongs to which button.
pub mod ask;
pub mod caps;
pub mod choices;
pub mod courier;
pub mod gallery;
pub mod keys;
pub mod local;
pub mod long;
pub mod menu;
pub mod newer;
pub mod paths;
pub mod picks;
pub mod quiet;
pub mod reports;
pub mod savepoint;
pub mod settings;
pub mod sha1;
mod shrink;
pub mod todo;

pub use caps::Caps;
pub use choices::{Choices, OwnButton};
pub use courier::Courier;
pub use keys::Keys;
pub use overlay_model::Trouble;
pub use paths::Paths;
pub use savepoint::SavePoint;

/// What a button says when something failed that the person can't put right.
pub const DIDNT_WORK: &str = "Didn't work";
fn failed(_: impl std::fmt::Debug) -> Trouble { Trouble::new(DIDNT_WORK) }

#[cfg(test)]
pub(crate) fn test_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("overlay-actions-tests").join(format!("{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir); // This test's own folder.
    std::fs::create_dir_all(&dir).unwrap();
    paths::full(dir.to_str().unwrap()).unwrap()
}
