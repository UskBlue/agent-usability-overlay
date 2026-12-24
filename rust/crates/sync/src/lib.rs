//! Takes the newest version of a GitHub project into a chat's folder. It draws nothing, and downloads nothing itself: see SYNC.md.
mod link;
pub mod menu;
mod names;
mod parts;
mod paths;
mod record;
mod sum;
mod sync;
pub use link::{is_home, is_ours, Repo, HOME};
pub use parts::{name_of, part_of, Part};
pub use paths::{uses_git, Places};
pub use sync::{Download, GitSync, Holds, Outcome, Save, MOST_BYTES};
