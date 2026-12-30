//! Each app has an overlay of its own, on a thread of its own, with its own windows, chats and way to talk with its app. This is all they share:
//! what the person chose, and the program they run in, which is updated and closed only once none of them is in the middle of something.
use crate::core::{Core, Post};
use overlay_actions::Choices;
use overlay_model::App;
use overlay_platform::Desk;
use overlay_setup::life::Doing;
use std::sync::{Arc, Mutex, MutexGuard};

struct Member { app: App, post: Post, doing: Doing, /** Its app has ended. */ is_alone: bool }
#[derive(Default)]
struct Shared { members: Vec<Member>, choices: Option<Choices>, is_updating: bool, is_over: bool }

#[derive(Clone, Default)]
pub struct Together(Arc<Mutex<Shared>>);
impl Together {
    fn all(&self) -> MutexGuard<'_, Shared> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    pub(crate) fn join(&self, app: App, post: Post) {
        let mut all = self.all();
        if all.is_over { post.send(|c, d| c.end(d)); } // Another one ended the program before this one was there.
        all.members.push(Member { app, post, doing: Doing::default(), is_alone: false });
    }
    /// Has all the other overlays do this, each on its own thread.
    pub(crate) fn tell(&self, from: App, act: impl Fn(&mut Core, &mut dyn Desk) + Clone + Send + 'static) {
        let to: Vec<Post> = self.all().members.iter().filter(|m| m.app != from).map(|m| m.post.clone()).collect();
        for post in to { post.send(act.clone()); }
    }
    /// One that could not go on: the program ends, so that a new start can bring all of them back.
    pub fn end(&self, from: App) { self.all().is_over = true; self.tell(from, |c, d| c.end(d)); }
    /// The one that looks for new versions, so that it is done once.
    pub(crate) fn is_first(&self, app: App) -> bool { self.all().members.iter().map(|m| m.app as u8).min() == Some(app as u8) }

    pub(crate) fn set_doing(&self, app: App, doing: Doing) { if let Some(m) = self.all().members.iter_mut().find(|m| m.app == app) { m.doing = doing; } }
    pub(crate) fn set_alone(&self, app: App, is: bool) { if let Some(m) = self.all().members.iter_mut().find(|m| m.app == app) { m.is_alone = is; } }
    pub(crate) fn are_all_alone(&self) -> bool { self.all().members.iter().all(|m| m.is_alone) }
    /// What all of them are in the middle of, with `mine` as it is right now.
    pub(crate) fn doing(&self, app: App, mine: Doing) -> Doing {
        self.all().members.iter().filter(|m| m.app != app).fold(mine, |a, m| { let b = m.doing; Doing {
            is_saving: a.is_saving || b.is_saving, is_making_new: a.is_making_new || b.is_making_new, is_syncing: a.is_syncing || b.is_syncing, is_sending: a.is_sending || b.is_sending,
            is_replaced: a.is_replaced || b.is_replaced, is_ending: a.is_ending || b.is_ending, is_in_hand: a.is_in_hand || b.is_in_hand, is_own_open: a.is_own_open || b.is_own_open,
        } })
    }

    /// Kept for the others, which take it once nothing is typed in them.
    pub(crate) fn set_choices(&self, choices: Choices) { self.all().choices = Some(choices); }
    pub(crate) fn choices(&self) -> Option<Choices> { self.all().choices.clone() }

    /// False while another overlay is at it already.
    pub(crate) fn begin_update(&self) -> bool { !std::mem::replace(&mut self.all().is_updating, true) }
    pub(crate) fn end_update(&self) { self.all().is_updating = false; }
}
