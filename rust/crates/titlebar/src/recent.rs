use crate::{Look, NameFrom, TargetApp};

/// What tells the chat on screen, for words that are sent to it. For a moment that the title bar can't be read, that is what it said last,
/// but only while the window is still called the same; after it, no chat.
#[derive(Debug, Default)]
pub struct Recent { now: Option<Look>, read: Option<Look>, unread_at: Option<u64> }

impl Recent {
    pub const MOMENT: u64 = 10_000;

    /// A new look. `at`: milliseconds, from any start.
    pub fn take(&mut self, look: Look, at: u64) {
        if look.is_read { self.read = Some(look.clone()); self.unread_at = None; } else { self.unread_at.get_or_insert(at); }
        self.now = Some(look);
    }

    pub fn look(&self) -> Option<&Look> { self.now.as_ref() }

    /// For `Snapshot::show`. `title`: what the window is called now. None if nothing was read yet.
    pub fn names(&self, app: &TargetApp, title: &str, at: u64) -> Option<&[String]> {
        let read = self.read.as_ref()?;
        let is_same = |l: &Look| !matches!(app.name, NameFrom::Window { .. }) || l.title == title;
        let holds = match (&self.now, self.unread_at) {
            (Some(now), None) => is_same(now),
            (Some(now), Some(since)) => matches!(app.name, NameFrom::Window { .. }) && now.window == read.window && is_same(read) && at.saturating_sub(since) < Recent::MOMENT,
            _ => false,
        };
        Some(if holds { &read.names } else { &[] })
    }
}
