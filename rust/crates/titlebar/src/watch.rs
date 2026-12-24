use crate::{look, Look, NameFrom, Place, Screen, Seen, Span, Target};
use overlay_model::App;
use std::{collections::HashMap, sync::{atomic::{AtomicU32, Ordering}, Arc, Condvar, Mutex, MutexGuard}, thread, time::{Duration, Instant}};

/// The longest time between whole looks, in milliseconds. `calm`: how many of them in a row told nothing new.
pub fn most(is_used: bool, calm: u32) -> u64 { (if is_used { 5000 } else { 12000 } << calm.min(3)).min(if is_used { 30000 } else { 60000 }) }

/// The time between looks that see no icons: the app may only have been busy, so the first ones follow soon.
pub fn pause(blind: u32) -> u64 { (500 << blind.min(4)).min(5000) }

/// What to do before the next round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next { /** Wait 50 ms: the window is on the move. */ Settle, /** Go on at once. */ Again, /** Wait a second or more. */ Rest }

/// Checks once a second while the app is in front and the PC is in use, else every 4 seconds, whether the icons still lie as they did.
/// A whole look costs the app and the PC some ten times as much, so that is only for when they do not, when told that something changed
/// (a click, another name, another size), and now and then: less and less often while whole looks tell nothing new.
/// This is the thinking of `Watch`, without its thread and clock.
pub struct Rounds<S: Screen> {
    pub screen: S,
    /// How many whole looks are still to come, whatever the check says.
    pub due: u32,
    /// How many whole looks there were.
    pub looks: u32,
    last: Option<Look>,
    seen: Option<Seen<S::Piece>>,
    seen_at: u64,
    /// How many whole looks in a row told nothing new, and how many saw no icons to check.
    calm: u32,
    blind: u32,
    last_frame: Option<Place>,
    renamed: u32,
    /// By app and window width, as they were last seen.
    icons: HashMap<(App, i32), Vec<Span>>,
}

impl<S: Screen> Rounds<S> {
    pub fn new(screen: S) -> Self { Rounds { screen, due: 0, looks: 0, last: None, seen: None, seen_at: 0, calm: 0, blind: 0, last_frame: None, renamed: 0, icons: HashMap::new() } }

    /// One round. `target` tells the window to look at, also when that changes meanwhile. Gives a look if it tells anything new.
    pub fn round(&mut self, target: &dyn Fn() -> Option<Target>) -> (Next, Option<Look>) {
        let Some(at) = target() else { self.seen = None; return (Next::Rest, None) }; // Out of sight: the app's memory is not held on to.
        let h = at.window;
        let Some(frame) = self.screen.frame(h) else { return (Next::Rest, None) };
        // While it is dragged or resized, a look would only slow the app down: once it stays put.
        if self.last_frame != Some(frame) { self.last_frame = Some(frame); self.due = 2; return (Next::Settle, None); }
        let (scale, title) = (self.screen.scale(h), self.screen.title(h));
        if let Some(seen) = self.seen.as_ref().filter(|s| self.due == 0 && s.look.title == title && s.look.window == h) {
            let age = self.screen.now().saturating_sub(self.seen_at);
            // Without icons, as with a picture open on top, there is nothing to check by. A click or key that closes it is heard of.
            let holds = if self.blind > 0 { age < pause(self.blind) } else { age < most(self.screen.is_used(h), self.calm) && seen.is_still(&self.screen, frame, scale) };
            if holds { return (Next::Rest, None); }
        }
        let is_asked = self.due > 0;
        self.looks += 1;
        // Closed or busy: looked at again soon.
        let nothing = || Seen::empty(Look { window: h, title: title.clone(), wide: frame.width(), ..Look::default() }, at.app);
        let mut seen = look(&self.screen, at, frame, scale, &title).unwrap_or_else(|_| nothing());
        match self.screen.frame(h) {
            // Moved or resized meanwhile: the places do not belong together. Looked at again once it stays put.
            Some(now) if now != frame => return (Next::Again, None),
            Some(_) => {}
            None => seen = nothing(),
        }
        if target() != Some(at) { return (Next::Again, None); } // Another window by now.
        // Another chat was opened meanwhile: the names may be of both. Once more, and if the name still does not hold, it tells no chat.
        if matches!(at.app.name, NameFrom::Window { .. }) && self.screen.title(h) != title {
            self.due = 2;
            if self.renamed < 2 { self.renamed += 1; return (Next::Again, None); }
            seen.look.is_read = false;
            seen.look.names.clear();
        } else { self.renamed = 0; }
        self.seen_at = self.screen.now();
        self.blind = if seen.can_check() { 0 } else { self.blind.saturating_add(1) };
        self.due = self.due.saturating_sub(1);
        // With a file or picture open on top, the app stops telling of its icons, though they are still there.
        let mut told = seen.look.clone();
        self.seen = Some(seen);
        let key = (at.app.app, frame.width());
        if !told.taken.is_empty() {
            told.taken.extend(told.line);
            if self.icons.len() > 50 { self.icons.clear(); }
            self.icons.insert(key, told.taken.clone());
        } else if let Some(before) = self.icons.get(&key) { told.taken = before.clone(); }
        if self.last.as_ref() != Some(&told) { self.last = Some(told.clone()); self.calm = 0; return (Next::Rest, Some(told)); }
        if !is_asked { self.calm = self.calm.saturating_add(1); }
        (Next::Rest, None)
    }
}

#[derive(Default)]
struct State { target: Option<Target>, is_soon: bool, is_over: bool }
#[derive(Default)]
struct Shared { state: Mutex<State>, bell: Condvar, looks: AtomicU32 }
impl Shared { fn state(&self) -> MutexGuard<'_, State> { self.state.lock().unwrap_or_else(|e| e.into_inner()) } }

/// Looks on a thread of its own, so a busy app never holds up another one. Ends when dropped.
pub struct Watch { shared: Arc<Shared> }

impl Watch {
    /// `make` and `on_change` run on the thread that looks.
    pub fn start<S: Screen + 'static>(make: impl FnOnce() -> Option<S> + Send + 'static, mut on_change: impl FnMut(Look) + Send + 'static) -> std::io::Result<Watch> {
        let shared = Arc::new(Shared::default());
        let mine = shared.clone();
        thread::Builder::new().name("Look".into()).spawn(move || {
            let Some(screen) = make() else { return };
            let mut rounds = Rounds::new(screen);
            while !mine.state().is_over {
                let (next, look) = rounds.round(&|| mine.state().target);
                mine.looks.store(rounds.looks, Ordering::Relaxed);
                if mine.state().is_over { return; }
                if let Some(look) = look { on_change(look); }
                match next { Next::Settle => thread::sleep(Duration::from_millis(50)), Next::Again => {} Next::Rest => rest(&mine, &mut rounds) }
            }
        })?;
        Ok(Watch { shared })
    }

    /// The window to look at; None while it cannot be seen. Another one is looked at at once.
    pub fn set_target(&self, target: Option<Target>) {
        let mut state = self.shared.state();
        if state.target != target { state.target = target; state.is_soon = true; self.shared.bell.notify_one(); }
    }

    /// Something may have changed: a click, another name or size.
    pub fn soon(&self) { self.shared.state().is_soon = true; self.shared.bell.notify_one(); }

    /// How many whole looks there were.
    pub fn looks(&self) -> u32 { self.shared.looks.load(Ordering::Relaxed) }
}

impl Drop for Watch { fn drop(&mut self) { self.shared.state().is_over = true; self.shared.bell.notify_one(); } }

/// Icons seldom move while nobody touches anything.
fn rest<S: Screen>(shared: &Shared, rounds: &mut Rounds<S>) {
    for _ in 0..4 {
        let until = Instant::now() + Duration::from_secs(1);
        let mut state = shared.state();
        while !state.is_soon && !state.is_over {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            state = shared.bell.wait_timeout(state, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        if state.is_over { return; }
        let (is_soon, target) = (state.is_soon, state.target);
        drop(state);
        if is_soon {
            // Several changes often come together, and the app needs a moment to draw them. The second look is for what comes later.
            thread::sleep(Duration::from_millis(100));
            shared.state().is_soon = false;
            rounds.due = 2;
            return;
        }
        if rounds.due > 0 || target.is_some_and(|t| rounds.screen.is_used(t.window)) { return; }
    }
}
