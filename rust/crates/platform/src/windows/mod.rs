//! The overlay on Windows: finds and follows the app's window, and shows the parts and menus.
//!
//! The thread sleeps until Windows tells of a change. Windows does not tell everything, and may tell it a little early, so after each change
//! it looks again 400 ms later until all is still, and every 4 seconds to be sure.
mod sys;
mod window;

use crate::{api::*, drag::Drag, keys::Combo, place::*, target::Target};
use overlay_model::Trouble;
use std::{collections::{HashMap, VecDeque}, sync::Arc, time::{Duration, Instant}};
use sys::{above, is_topmost, none, thread_and_pid, ticks, Owned};
use window::{change, create, Kind, Raw, INBOX};
use ::windows::Win32::{Foundation::*, Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST}, System::Threading::*, UI::{Accessibility::*, HiDpi::*, Input::{Ime::*, KeyboardAndMouse::*}, WindowsAndMessaging::*}};

/// For the tests: on a desktop that is not shown there is no mouse, and Windows gives the keyboard to nobody.
pub mod testing {
    use std::sync::atomic::*;
    /// 1: not in the snap bar, 2: in it, 0: asks Windows.
    pub static SNAP: AtomicU8 = AtomicU8::new(0);
    /// The window that counts as the one in front, 0: asks Windows.
    pub static FRONT: AtomicIsize = AtomicIsize::new(0);
    /// How many times a menu took the keyboard, and how many times the thread woke up.
    pub static FRONTS: AtomicU32 = AtomicU32::new(0);
    pub static WAKES: AtomicU32 = AtomicU32::new(0);
}
use std::sync::atomic::{AtomicU32, Ordering::{Relaxed, SeqCst}};

const LOOK_AGAIN: Duration = Duration::from_millis(400);
const TO_BE_SURE: Duration = Duration::from_secs(4);
const IN_A_DRAG: Duration = Duration::from_millis(100);
const LEAVE: Duration = Duration::from_secs(3);
/// The app may be away for days, while the overlay of another app goes on.
const IS_AWAY: Duration = Duration::from_secs(15);
const KEYS_AGAIN: Duration = Duration::from_millis(20);
/// The thread of the overlay that has the shortcuts, 0: none. Windows gives a key to one only, so the next one waits until they are let go.
static KEYS: AtomicU32 = AtomicU32::new(0);
const STAY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOSIZE.0 | SWP_NOMOVE.0 | SWP_NOACTIVATE.0);

struct PartWindow { h: HWND, is_stale: bool, shown: Option<Shape> }
struct Menu { id: MenuId, h: HWND, at: Anchor, picture: Pixels, is_active: bool }
/// A menu that was dragged off its button.
struct Torn { id: MenuId, h: HWND, picture: Pixels }
struct Opening { id: MenuId, at: Anchor, by: By }
struct Pending { id: MenuId, at: Anchor, by: By, is_wanted: bool }

/// All that the overlay's place hangs on, and the place itself.
#[derive(PartialEq)]
struct Standing { frame: Option<Rect>, dpi: u32, above: isize, is_there: bool, parts: [(Rect, bool); 3] }

struct Overlay {
    target: Target,
    app: HWND, pid: u32, scale: f64, is_shown: bool, wide: i32, told: Option<WindowId>,
    parts: [PartWindow; 3], faces: [Face; 3], taken: Taken, layout: Layout, tip: Option<HWND>,
    torn: Vec<Torn>, menu: Option<Menu>, opening: Option<Opening>, pending: Option<Pending>, clicks: HashMap<MenuId, u32>, is_quick: bool, turned_at: Option<u32>, front_at: Option<Instant>,
    /// The window the mouse is on.
    hover: Option<(isize, Place)>,
    drag: Drag,
    combos: Vec<Option<Combo>>, are_paused: bool, are_on: bool, keyboard: HKL, keys_at: Option<Instant>, refused: Option<(Vec<usize>, Vec<usize>)>,
    timers: Timers, out: VecDeque<Event>, is_quitting: bool, is_watching_copies: bool,
    /// Something changed: the parts are to be put in place.
    is_dirty: bool, settled: Option<Standing>, looks: u8, check_at: Instant, find_at: Instant, last_front: HWND,
    front_hooks: Vec<HWINEVENTHOOK>, hooks: Vec<HWINEVENTHOOK>,
    program: Option<Owned>, leave_at: Option<Instant>, misses: u32, grace: Instant,
}

/// The window in front. On a desktop that is not shown there is none, so there a test says which.
fn front() -> HWND { match testing::FRONT.load(Relaxed) { 0 => unsafe { GetForegroundWindow() }, h => HWND(h as _) } }
/// One of this overlay's own windows. Those of the overlays of other apps are in this program too, on other threads.
fn is_mine(h: HWND) -> bool { thread_and_pid(h).0 == unsafe { GetCurrentThreadId() } }
fn index(part: Part) -> usize { match part { Part::Right => 0, Part::Middle => 1, Part::Left => 2 } }

/// Sits on the app's title bar until `Desk::quit`. `make` gets what wakes it from other threads, and gives what is told of all events.
pub fn run<H: FnMut(Event, &mut dyn Desk)>(options: Options, make: impl FnOnce(Waker) -> H) -> Result<(), Trouble> {
    let bad = |e: ::windows::core::Error| Trouble::new(format!("Windows did not make the overlay's windows: {}", e.message()));
    unsafe {
        // From here on this thread gets and gives the screen's real pixels, on every monitor.
        let mut was = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if was.0.is_null() { was = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE); }
        let bell = Arc::new(Owned(CreateEventW(None, false, false, None).map_err(bad)?));
        // Windows' usual clock is only exact to 16 ms, too rough for motion.
        let clock = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).ok().map(Owned);
        let ring = bell.clone();
        let mut handler = make(Waker::from_fn(move || _ = SetEvent(ring.0)));
        let mut o = Overlay::new(options).map_err(bad)?;
        o.find();
        if !o.app.is_invalid() { o.scale = sys::dpi(o.app) as f64 / 96.0; }
        o.out.push_front(Event::Start);
        let mut is_rung = false;
        while !o.is_quitting {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { _ = TranslateMessage(&m); DispatchMessageW(&m); }
            o.hear_changes();
            o.settle(&mut handler);
            let mut is_quiet = true;
            while let Some(raw) = INBOX.with(|i| i.raw.borrow_mut().pop_front()) { is_quiet = false; o.input(raw); o.settle(&mut handler); if o.is_quitting { break; } }
            if std::mem::take(&mut is_rung) { o.out.push_back(Event::Woken); }
            o.run_clocks();
            // Clicks that waited were all heard now.
            if is_quiet { if let Some(p) = o.pending.take() { if o.is_open(p.id) != p.is_wanted { o.turn(p.id, p.at, p.by); } } }
            o.settle(&mut handler);
            if o.is_quitting { break; }
            // Input is waiting: a menu that waits for quiet comes after it.
            if o.pending.is_some() { continue; }

            let now = Instant::now();
            let left = o.next().map(|at| at.saturating_duration_since(now));
            let mut handles = vec![bell.0];
            let mut wait = left.map_or(INFINITE, |d| d.as_micros().div_ceil(1000).min(3_600_000) as u32);
            let mut exact = None;
            if let (Some(c), Some(d)) = (&clock, left.filter(|d| !d.is_zero() && *d < Duration::from_millis(50))) {
                if SetWaitableTimer(c.0, &-((d.as_nanos() / 100) as i64).max(1), 0, None, None, false).is_ok() { exact = Some(handles.len()); handles.push(c.0); wait = INFINITE; }
            }
            let program = o.program.as_ref().map(|p| { handles.push(p.0); handles.len() - 1 });
            let got = MsgWaitForMultipleObjectsEx(Some(&handles), wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE).0 as usize;
            testing::WAKES.fetch_add(1, Relaxed);
            if got == 0 { is_rung = true; }
            else if Some(got) == program { o.program = None; o.misses = 0; o.leave_at = Some(Instant::now().max(o.grace)); o.look_again(); }
            else if exact.is_some_and(|e| e != got) { if let Some(c) = &clock { _ = CancelWaitableTimer(c.0); } }
        }
        drop(o);
        SetThreadDpiAwarenessContext(was);
    }
    Ok(())
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.listen(false);
        unsafe {
            for h in self.hooks.drain(..).chain(self.front_hooks.drain(..)) { _ = UnhookWinEvent(h); }
            for h in self.parts.iter().map(|p| p.h).chain(self.menu.as_ref().map(|m| m.h)).chain(self.torn.iter().map(|t| t.h)).chain(self.tip) { _ = DestroyWindow(h); }
        }
        INBOX.with(|i| { i.raw.borrow_mut().clear(); i.changes.set(0); i.app.set(0); });
    }
}

impl Overlay {
    fn new(options: Options) -> ::windows::core::Result<Self> {
        let (now, part) = (Instant::now(), |title| create(Kind::Part, title).map(|h| PartWindow { h, is_stale: false, shown: None }));
        let parts = [part("Claude usage")?, part("Claude buttons")?, part("Claude sync")?];
        let hook = |event| unsafe { SetWinEventHook(event, event, None, Some(window::on_change), 0, 0, WINEVENT_OUTOFCONTEXT) };
        let front_hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND].map(hook).into();
        Ok(Overlay {
            taken: Taken::default(), target: options.target, app: none(), pid: 0, scale: 1.0, is_shown: false, wide: 0, told: None,
            parts, faces: Default::default(), layout: Layout::default(), tip: None,
            menu: None, torn: Vec::new(), opening: None, pending: None, clicks: HashMap::new(), is_quick: false, turned_at: None, front_at: None, hover: None, drag: Drag::default(),
            combos: Vec::new(), are_paused: false, are_on: false, keyboard: HKL::default(), keys_at: None, refused: None,
            timers: Timers::default(), out: VecDeque::new(), is_quitting: false, is_watching_copies: false,
            is_dirty: true, settled: None, looks: 2, check_at: now + LOOK_AGAIN, find_at: now, last_front: none(), front_hooks, hooks: Vec::new(),
            program: None, leave_at: Some(now + options.grace), misses: 0, grace: now + options.grace,
        })
    }

    /// Tells what happened, and puts the parts in place, until there is nothing left to do.
    fn settle(&mut self, handler: &mut dyn FnMut(Event, &mut dyn Desk)) {
        for _ in 0..10 {
            while let Some(e) = self.out.pop_front() {
                let is_opening = matches!(e, Event::MenuOpening { .. });
                handler(e, self);
                if is_opening { self.opening = None; }
                if self.is_quitting { return; }
            }
            if !std::mem::take(&mut self.is_dirty) { return; }
            self.place();
            self.settled = None; // Asked at the next look: in a drag that would only cost time.
        }
        self.look_again(); // One change makes the next: it goes on, but not at the cost of all else.
    }

    fn next(&self) -> Option<Instant> { [Some(self.check_at), self.timers.next(), self.front_at, self.leave_at, self.keys_at].into_iter().flatten().min() }

    fn run_clocks(&mut self) {
        let now = Instant::now();
        while let Some(t) = self.timers.take(now) { self.out.push_back(Event::Timer(t)); }
        if self.front_at.is_some_and(|t| t <= now) { self.take_keyboard(); }
        if self.leave_at.is_some_and(|t| t <= now) { self.look_whether_it_ended(now); }
        if self.keys_at.is_some_and(|t| t <= now) { self.listen_keys(); }
        if self.check_at <= now { self.check(now); }
    }

    fn look_again(&mut self) { self.looks = 2; self.check_at = self.check_at.min(Instant::now() + if self.drag.is_on() { IN_A_DRAG } else { LOOK_AGAIN }); }

    fn hear_changes(&mut self) {
        let what = INBOX.with(|i| i.changes.take());
        if what == 0 { return; }
        if what & change::FRONT != 0 {
            self.listen_keys(); // Before anything else can be typed in another app.
            if !self.is_in_front() && !unsafe { GetForegroundWindow() }.is_invalid() { self.close_open_menu(); }
        }
        if what & (change::FRONT | change::CHECK) != 0 { self.look_for_app(); }
        if what & change::LOOK != 0 { self.out.push_back(Event::LookSoon); }
        if what & !change::LOOK != 0 { self.is_dirty = true; self.look_again(); }
    }

    /// Finds the app's window only when it may be another one: that means going through all windows.
    fn look_for_app(&mut self) -> bool {
        let (now, front) = (Instant::now(), front());
        let is_due = now >= self.find_at || self.app.is_invalid() || front != self.last_front || self.is_shown && !sys::is_there(self.app);
        self.last_front = front;
        if is_due { self.find(); }
        is_due
    }

    fn check(&mut self, now: Instant) {
        self.look_for_app();
        // Never settled in a drag, or while a menu holds the overlay on top.
        let is_settled = self.menu.is_none() && !self.drag.is_on() && testing::SNAP.load(Relaxed) == 0 && !self.parts.iter().any(|p| is_topmost(p.h))
            && (self.app.is_invalid() || !sys::is_moving(self.app)) && self.settled.as_ref() == Some(&self.stand());
        if !is_settled { self.place(); self.settled = (!self.is_dirty).then(|| self.stand()); self.looks = 2; } else { self.looks = self.looks.saturating_sub(1); }
        self.check_at = now + if self.drag.is_on() { IN_A_DRAG } else if self.looks > 0 { LOOK_AGAIN } else { TO_BE_SURE };
        self.listen_keys();
    }

    fn stand(&self) -> Standing {
        Standing { frame: sys::frame(self.app), dpi: sys::dpi(self.app), above: above(self.app).0 as isize, is_there: sys::is_there(self.app),
            parts: std::array::from_fn(|i| (sys::window_rect(self.parts[i].h), unsafe { IsWindowVisible(self.parts[i].h).as_bool() })) }
    }

    fn find(&mut self) {
        self.find_at = Instant::now() + TO_BE_SURE - Duration::from_millis(50);
        let app = sys::find(&self.target);
        if app != self.app { self.is_dirty = true; }
        self.app = app;
        INBOX.with(|i| i.app.set(app.0 as isize));
        // Hears of moves and new names from the app alone: every move of the mouse, in any app, is told as a move too.
        let pid = if app.is_invalid() { 0 } else { thread_and_pid(app).1 };
        if pid == self.pid { return; }
        self.pid = pid;
        unsafe {
            for h in self.hooks.drain(..) { _ = UnhookWinEvent(h); }
            if pid == 0 { return; }
            self.hooks = [EVENT_SYSTEM_CAPTUREEND, EVENT_OBJECT_FOCUS, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_HIDE, EVENT_OBJECT_REORDER].into_iter()
                .map(|e| SetWinEventHook(e, e, None, Some(window::on_change), pid, 0, WINEVENT_OUTOFCONTEXT)).filter(|h| !h.is_invalid()).collect();
        }
        if self.hooks.len() < 8 { self.pid = 0; } // Refused: tried again at the next look, as clicks and new names are heard of only this way.
        if let Some(p) = sys::open(pid, PROCESS_SYNCHRONIZE) { self.program = Some(p); }
    }

    /// Two looks in a row, as it is away for a moment when it updates itself.
    fn look_whether_it_ended(&mut self, now: Instant) {
        if self.app.is_invalid() && self.program.is_none() { self.program = sys::find_program(&self.target); }
        if self.app.is_invalid() && self.program.is_none() {
            self.misses += 1;
            if self.misses >= 2 { self.out.push_back(Event::AppEnded); }
        } else { if self.misses >= 2 { self.out.push_back(Event::AppBack); } self.misses = 0; }
        // Windows tells when that program ends.
        self.leave_at = if self.program.is_some() { None } else { Some(now + if self.misses < 5 { LEAVE } else { IS_AWAY }) };
    }

    // Shortcuts.

    fn is_in_front(&self) -> bool { let f = unsafe { GetForegroundWindow() }; !f.is_invalid() && (f == self.app || is_mine(f)) }
    /// The keys are taken only while the app, or one of the menus, is in front.
    fn listen_keys(&mut self) { let on = self.is_shown && self.is_in_front(); self.listen(on); }
    fn listen(&mut self, on: bool) {
        let on = on && !self.are_paused && self.combos.iter().any(Option::is_some);
        // Windows does not tell of another keyboard language in another program. Whoever has only one can't change it.
        self.keys_at = (on && sys::has_layouts()).then(|| Instant::now() + LOOK_AGAIN);
        let keyboard = if on { sys::front_layout() } else { self.keyboard };
        if on == self.are_on && keyboard == self.keyboard { return; }
        let (h, me) = (self.parts[0].h, unsafe { GetCurrentThreadId() });
        if on && KEYS.compare_exchange(0, me, SeqCst, SeqCst).is_err_and(|has| has != me) { self.keys_at = Some(Instant::now() + KEYS_AGAIN); return; }
        if self.are_on { for i in 0..self.combos.len() { unsafe { _ = UnregisterHotKey(h, i as i32 + 1); } } }
        (self.are_on, self.keyboard) = (on, keyboard);
        if !on { _ = KEYS.compare_exchange(me, 0, SeqCst, SeqCst); return; }
        let (mut taken, mut typing) = (Vec::new(), Vec::new());
        for (i, c) in self.combos.iter().enumerate() {
            let Some(c) = c else { continue };
            let (held, code) = (c.held(), sys::code(c.key()));
            let mods = [(held.alt, MOD_ALT), (held.ctrl, MOD_CONTROL), (held.shift, MOD_SHIFT)].into_iter().filter(|m| m.0).fold(MOD_NOREPEAT, |a, m| a | m.1);
            if sys::is_typing(held, code, keyboard) { typing.push(i); } else if unsafe { RegisterHotKey(h, i as i32 + 1, mods, code) }.is_err() { taken.push(i); }
        }
        let refused = Some((taken.clone(), typing.clone()));
        if refused != self.refused { self.refused = refused; self.out.push_back(Event::ShortcutsRefused { taken, typing }); }
    }

    // The mouse and the keyboard.

    fn place_of(&self, h: isize) -> Option<Place> {
        if let Some(m) = self.menu.as_ref().filter(|m| m.h.0 as isize == h) { return Some(Place::Menu(m.id)); }
        if let Some(t) = self.torn.iter().find(|t| t.h.0 as isize == h) { return Some(Place::Menu(t.id)); }
        Part::ALL.into_iter().zip(&self.parts).find(|(_, p)| p.h.0 as isize == h).and_then(|(part, p)| Some(Place::Part(part, p.shown?)))
    }
    fn input(&mut self, raw: Raw) {
        let menu = |o: &Self, h: isize| o.menu.as_ref().filter(|m| m.h.0 as isize == h).map(|m| m.id);
        match raw {
            Raw::Mouse(h, Mouse::Leave) => if self.hover.is_some_and(|o| o.0 == h) { self.leave(); },
            Raw::Mouse(h, what) => {
                let Some(on) = self.place_of(h) else { return };
                if self.hover != Some((h, on)) { self.leave(); self.hover = Some((h, on)); }
                self.out.push_back(Event::Mouse { on, what });
            }
            Raw::Key(h, key, held) => if let Some(menu) = menu(self, h).or(self.torn_of(h)) { self.out.push_back(Event::Key { menu, key, held }); },
            Raw::Text(h, text) => if let Some(menu) = menu(self, h).or(self.torn_of(h)) { self.out.push_back(Event::Text { menu, text }); },
            Raw::Active(h, false) if self.torn_of(h).is_some() => if let Some(menu) = self.torn_of(h) { self.out.push_back(Event::TornLeft { menu }); },
            Raw::Active(h, is_active) => if menu(self, h).is_some() { if is_active { if let Some(m) = &mut self.menu { m.is_active = true; } } else { self.close_open_menu(); } },
            Raw::Close(h) => if menu(self, h).is_some() { self.close_open_menu(); },
            Raw::Shortcut(n) => if n < self.combos.len() { self.out.push_back(Event::Shortcut(n)); },
            Raw::Copied => self.out.push_back(Event::Copied),
            Raw::End => self.is_quitting = true,
        }
    }
    fn leave(&mut self) { if let Some((_, on)) = self.hover.take() { self.out.push_back(Event::Mouse { on, what: Mouse::Leave }); } }
    fn leave_window(&mut self, h: HWND) { if self.hover.is_some_and(|o| o.0 == h.0 as isize) { self.leave(); } }

    // Menus.

    fn turn(&mut self, id: MenuId, at: Anchor, by: By) {
        if self.is_open(id) { self.close_open_menu(); return; }
        // While there is no room for the button: it would open out of sight and take the keyboard.
        let Some((button, work)) = self.button(&at) else { return };
        self.opening = Some(Opening { id, at, by });
        self.out.push_front(Event::MenuOpening { menu: id, most: menu_room(button, work), is_quick: std::mem::take(&mut self.is_quick) });
    }
    /// Where a menu's button is on the screen, and the screen's own room.
    fn button(&self, at: &Anchor) -> Option<(Rect, Rect)> {
        let p = &self.parts[index(at.part)];
        if !self.is_shown || p.shown.is_none() || !unsafe { IsWindowVisible(p.h).as_bool() } { return None; }
        let (r, b) = (sys::window_rect(p.h), at.button);
        Some((Rect::new(r.l + b.l, r.t + b.t, r.l + b.r, r.t + b.b), sys::screen_of(p.h)?.1))
    }
    /// One that opens by itself leaves the keyboard where it is. One that is clicked open takes it a moment later: the app redraws itself each
    /// time it loses and gets the keyboard, so with quick clicks on the same button it would flicker.
    fn open(&mut self, o: Opening, picture: Pixels) {
        let Some((button, work)) = self.button(&o.at) else { return };
        let Ok(h) = create(Kind::Menu, "Overlay menu") else { return };
        let before = self.menu.take();
        let is_now = match o.by { By::Key => true, By::Click { .. } => before.as_ref().is_some_and(|b| b.is_active), By::Itself => false };
        sys::paint(h, &picture, Some(menu_place(button, o.at.edge, picture.size, work)));
        unsafe { _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, STAY | SWP_SHOWWINDOW); }
        self.menu = Some(Menu { id: o.id, h, at: o.at, picture, is_active: false });
        self.front_at = None;
        if is_now { self.to_front(h); } else if o.by != By::Itself { self.front_at = Some(Instant::now() + Duration::from_millis(300)); }
        if let Some(b) = before { self.end_menu(b); } // One that never had the keyboard does not hear that it lost it.
        self.turned();
    }
    fn torn_of(&self, h: isize) -> Option<MenuId> { self.torn.iter().find(|t| t.h.0 as isize == h).map(|t| t.id) }
    fn to_front(&self, h: HWND) { testing::FRONTS.fetch_add(1, Relaxed); unsafe { _ = SetForegroundWindow(h); } }
    fn take_keyboard(&mut self) {
        self.front_at = None;
        let Some(m) = self.menu.as_ref().filter(|m| !m.is_active) else { return };
        self.to_front(m.h);
        // Windows refuses it once something else was clicked: then the menu is no longer wanted.
        let now = unsafe { GetForegroundWindow() };
        if !now.is_invalid() && !is_mine(now) { self.close_open_menu(); }
    }
    fn close_open_menu(&mut self) { self.pending = None; if let Some(m) = self.menu.take() { self.front_at = None; self.end_menu(m); self.turned(); } }
    fn end_menu(&mut self, m: Menu) {
        self.leave_window(m.h);
        unsafe { _ = ShowWindow(m.h, SW_HIDE); _ = DestroyWindow(m.h); }
        self.out.push_back(Event::MenuClosed { menu: m.id });
    }
    fn follow_menu(&mut self) {
        let Some(m) = &self.menu else { return };
        match self.button(&m.at) {
            None => self.close_open_menu(),
            Some((button, work)) => {
                let (x, y) = menu_place(button, m.at.edge, m.picture.size, work);
                unsafe { _ = SetWindowPos(m.h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
            }
        }
    }
    fn turned(&mut self) { self.turned_at = Some(ticks()); self.raise(); self.is_dirty = true; self.look_again(); }

    /// While a menu is open the buttons are on top, right under it. Once it closes, Windows puts the app in front, and so over the buttons:
    /// they would be gone until the next look. `place` puts them back, directly over the app, when that is done.
    fn raise(&self) {
        let Some(m) = &self.menu else { return };
        for p in &self.parts { if !is_topmost(p.h) { unsafe { _ = SetWindowPos(p.h, m.h, 0, 0, 0, 0, STAY); } } }
    }
    fn lower(&mut self) {
        let mine: Vec<HWND> = self.parts.iter().map(|p| p.h).filter(|h| is_topmost(*h)).collect();
        if self.menu.is_some() || mine.is_empty() { return; }
        // The app may still be on its way to the front, and would then land over them. Another app never has to wait.
        let since = self.turned_at.map_or(u32::MAX, |t| ticks().wrapping_sub(t));
        if since < 200 && !self.is_other_in_front() { self.check_at = self.check_at.min(Instant::now() + Duration::from_millis(210 - since as u64)); return; }
        let mut over = above(self.app);
        while self.parts.iter().any(|p| p.h == over) { over = above(over); }
        if over.is_invalid() || is_topmost(over) { over = HWND_NOTOPMOST; }
        for h in mine { unsafe { _ = SetWindowPos(h, over, 0, 0, 0, 0, STAY); } }
    }
    fn is_other_in_front(&self) -> bool {
        let front = unsafe { GetForegroundWindow() };
        !front.is_invalid() && !is_mine(front) && thread_and_pid(front).1 != self.pid
    }

    // The parts.

    fn set_shown(&mut self, is_shown: bool) {
        if is_shown == self.is_shown { return; }
        self.is_shown = is_shown;
        self.out.push_back(Event::Shown(is_shown));
        if is_shown { return; }
        self.close_open_menu();
        for i in 0..3 { self.hide(i); }
        self.listen_keys();
    }
    fn hide(&mut self, i: usize) {
        let h = self.parts[i].h;
        if unsafe { IsWindowVisible(h).as_bool() } { self.leave_window(h); unsafe { _ = ShowWindow(h, SW_HIDE); } }
    }

    fn is_in_snap_bar(&mut self, frame: Rect) -> bool {
        match testing::SNAP.load(Relaxed) { 0 => {} s => return s == 2 }
        if !sys::is_moving(self.app) { self.drag.let_go(); return false; }
        // The bar is on the screen the pointer is on, which can be another one than most of the window is on.
        let Some(p) = sys::pointer() else { return false };
        let on = unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) };
        let Some((all, _)) = sys::screen(on) else { return false };
        self.drag.step((p.x, p.y), on.0 as isize, all.t, frame, self.scale, ticks()) && sys::is_snap_bar_shown()
    }

    fn place(&mut self) {
        let frame = if sys::is_there(self.app) { sys::frame(self.app) } else { None };
        let id = frame.map(|_| self.app.0 as WindowId);
        if id != self.told { self.told = id; self.out.push_back(Event::Window(id)); }
        let Some(frame) = frame else { self.set_shown(false); return };
        let scale = sys::dpi(self.app) as f64 / 96.0;
        if scale != self.scale { self.scale = scale; self.is_dirty = true; self.out.push_back(Event::Scale(scale)); return; } // Placed once it is drawn for it.
        if self.is_in_snap_bar(frame) { self.set_shown(false); return; }
        self.set_shown(true);
        self.lower();
        let wide = frame.wide();
        if wide != self.wide { self.wide = wide; self.out.push_back(Event::LookSoon); }
        let spots = self.layout.place(&self.target, scale, wide, &self.taken, &self.faces);
        // Each directly over the last one, the first directly over the app, and never over other apps.
        let mut under = self.app;
        for (i, spot) in spots.into_iter().enumerate() {
            let shape = spot.map(|s| s.shape);
            if shape != self.parts[i].shown {
                self.parts[i].shown = shape;
                self.parts[i].is_stale = true;
                self.out.push_back(Event::Shape { part: Part::ALL[i], shape });
            }
            let has_menu = self.menu.as_ref().is_some_and(|m| index(m.at.part) == i);
            let Some(s) = spot else { self.hide(i); if has_menu { self.close_open_menu(); } continue };
            if self.put(i, under, &s, frame) && has_menu { self.follow_menu(); }
            under = self.parts[i].h;
        }
    }

    /// Whether it moved.
    fn put(&mut self, i: usize, under: HWND, s: &Spot, frame: Rect) -> bool {
        let (x, y) = (frame.l + s.x, frame.t + s.y);
        let p = &mut self.parts[i];
        let (h, mine) = (p.h, sys::window_rect(p.h));
        let has_moved = (mine.l, mine.t) != (x, y);
        if std::mem::take(&mut p.is_stale) || (mine.wide(), mine.high()) != (s.size.w, s.size.h) {
            let face = &self.faces[i];
            if !sys::paint(h, if s.shape == Shape::Tight { face.tight.as_ref().unwrap_or(&face.full) } else { &face.full }, Some((x, y))) { p.is_stale = true; }
        }
        let is_over = above(under) == h || is_topmost(h); // On top while a menu is open: only its place counts then.
        let is_visible = unsafe { IsWindowVisible(h).as_bool() };
        if is_over && is_visible && !has_moved { return false; }
        if is_over && is_visible { sys::shift(h, x, y); return true; }
        let over = above(under);
        let after = if over.is_invalid() || is_topmost(over) { HWND_NOTOPMOST } else { over };
        let flags = SWP_NOSIZE | SWP_NOACTIVATE | if is_over { SWP_NOZORDER } else { SET_WINDOW_POS_FLAGS(0) } | if is_visible { SET_WINDOW_POS_FLAGS(0) } else { SWP_SHOWWINDOW };
        unsafe {
            _ = SetWindowPos(h, after, x, y, 0, 0, flags);
            // One that never was on top may stay where it is then.
            if !is_over && after == HWND_NOTOPMOST && above(under) != h { _ = SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, STAY); }
        }
        has_moved
    }
}

impl Desk for Overlay {
    fn scale(&self) -> f64 { self.scale }
    fn is_shown(&self) -> bool { self.is_shown }
    fn shape(&self, part: Part) -> Option<Shape> { self.parts[index(part)].shown }
    fn part_at(&self, part: Part) -> Option<Rect> { let p = &self.parts[index(part)]; p.shown.map(|_| sys::window_rect(p.h)) }
    fn set_part(&mut self, part: Part, face: Face) {
        let i = index(part);
        if self.faces[i] == face { return; }
        self.faces[i] = face;
        self.parts[i].is_stale = true;
        self.is_dirty = true;
    }
    fn set_taken(&mut self, taken: Taken) { if self.taken != taken { self.taken = taken; self.is_dirty = true; } }
    fn set_cursor(&mut self, cursor: Cursor) { INBOX.with(|i| i.cursor.set(cursor)); }

    /// Each click counts at once, also quick ones. Where opening takes longer than the time between clicks, they have to wait: those only turn
    /// what is wanted, and that is done once for all of them. Else they would go on long after the last click.
    fn toggle_menu(&mut self, id: MenuId, anchor: Anchor, by: By) {
        let By::Click { at } = by else { self.pending = None; self.is_quick = false; self.turn(id, anchor, by); return };
        self.is_quick = self.clicks.insert(id, at).is_some_and(|last| at.wrapping_sub(last) < 400);
        if let Some(p) = &mut self.pending { if p.id == id { p.is_wanted = !p.is_wanted; p.at = anchor; return; } }
        self.pending = None;
        if ticks().wrapping_sub(at) < 60 { self.turn(id, anchor, by); } else { self.pending = Some(Pending { id, at: anchor, by, is_wanted: !self.is_open(id) }); }
    }
    fn show_menu(&mut self, id: MenuId, picture: Pixels) {
        if let Some(t) = self.torn.iter_mut().find(|t| t.id == id) { if t.picture != picture { sys::paint(t.h, &picture, None); t.picture = picture; } return; }
        if self.opening.as_ref().is_some_and(|o| o.id == id) { if let Some(o) = self.opening.take() { self.open(o, picture); } return; }
        let Some(m) = self.menu.as_mut().filter(|m| m.id == id) else { return };
        if m.picture == picture { return; }
        m.picture = picture;
        let (h, at, picture) = (m.h, m.at, m.picture.clone());
        if let Some((button, work)) = self.button(&at) { sys::paint(h, &picture, Some(menu_place(button, at.edge, picture.size, work))); }
    }
    fn move_menu(&mut self, id: MenuId, at: Anchor) { if let Some(m) = self.menu.as_mut().filter(|m| m.id == id && m.at != at) { m.at = at; self.is_dirty = true; self.follow_menu(); } }
    fn tear_menu(&mut self, id: MenuId, torn: MenuId) -> bool {
        if !self.is_open(id) || self.torn.iter().any(|t| t.id == torn) { return false; }
        let Some(m) = self.menu.take() else { return false };
        (self.pending, self.front_at) = (None, None);
        // From now on a click in it leaves the keyboard where it is.
        unsafe { SetWindowLongW(m.h, GWL_EXSTYLE, GetWindowLongW(m.h, GWL_EXSTYLE) | WS_EX_NOACTIVATE.0 as i32); }
        if let Some(h) = &mut self.hover { if h.0 == m.h.0 as isize { h.1 = Place::Menu(torn); } }
        self.torn.push(Torn { id: torn, h: m.h, picture: m.picture });
        self.turned();
        true
    }
    fn move_torn(&mut self, torn: MenuId, dx: i32, dy: i32) {
        let Some(t) = self.torn.iter().find(|t| t.id == torn) else { return };
        let r = sys::window_rect(t.h);
        let (x, y) = (r.l + dx, r.t + dy);
        let Some((_, work)) = sys::screen(unsafe { MonitorFromPoint(POINT { x: x + r.wide() / 2, y }, MONITOR_DEFAULTTONEAREST) }) else { return };
        let some = r.wide() / 4;
        let (x, y) = (x.clamp(work.l - r.wide() + some, (work.r - some).max(work.l)), y.clamp(work.t, (work.b - 40).max(work.t)));
        unsafe { _ = SetWindowPos(t.h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    }
    fn type_torn(&mut self, torn: MenuId) { if let Some(t) = self.torn.iter().find(|t| t.id == torn && t.h != unsafe { GetForegroundWindow() }) { self.to_front(t.h); } }
    fn drop_torn(&mut self, torn: MenuId) {
        if self.torn.iter().any(|t| t.id == torn && t.h == unsafe { GetForegroundWindow() }) && !self.app.is_invalid() { self.to_front(self.app); }
    }
    fn close_menu(&mut self, id: MenuId) {
        if let Some(at) = self.torn.iter().position(|t| t.id == id) {
            let t = self.torn.remove(at);
            self.leave_window(t.h);
            unsafe { _ = ShowWindow(t.h, SW_HIDE); _ = DestroyWindow(t.h); }
            return;
        }
        if self.pending.as_ref().is_some_and(|p| p.id == id) { self.pending = None; }
        if self.is_open(id) { self.close_open_menu(); }
    }
    fn is_open(&self, id: MenuId) -> bool { self.menu.as_ref().is_some_and(|m| m.id == id) || self.torn.iter().any(|t| t.id == id) }
    fn set_caret(&mut self, id: MenuId, caret: Rect) {
        let Some(h) = self.menu.as_ref().filter(|m| m.id == id).map(|m| m.h).or(self.torn.iter().find(|t| t.id == id).map(|t| t.h)) else { return };
        unsafe {
            let c = ImmGetContext(h);
            if c.is_invalid() { return; }
            _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: caret.l, y: caret.t }, ..Default::default() });
            _ = ImmReleaseContext(h, c);
        }
    }
    fn set_tip(&mut self, picture: Option<Pixels>) {
        let Some(picture) = picture.filter(|p| !p.is_empty()) else { if let Some(h) = self.tip.take() { unsafe { _ = DestroyWindow(h); } } return };
        if self.tip.is_none() { self.tip = create(Kind::Tip, "Overlay tip").ok(); }
        let (Some(h), Some(p)) = (self.tip, sys::pointer()) else { return };
        let Some((_, work)) = sys::screen(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) }) else { return };
        let below = Rect::new(p.x, p.y, p.x, p.y + (18.0 * self.scale) as i32);
        sys::paint(h, &picture, Some(menu_place(below, Edge::Left, picture.size, work)));
        unsafe { _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, STAY | SWP_SHOWWINDOW); }
    }

    fn set_timer(&mut self, timer: TimerId, after: Duration) { self.timers.set(timer, Instant::now() + after); }
    fn stop_timer(&mut self, timer: TimerId) { self.timers.stop(timer); }
    fn set_shortcuts(&mut self, combos: Vec<Option<Combo>>, are_paused: bool) {
        self.listen(false);
        (self.combos, self.are_paused) = (combos, are_paused);
        self.listen_keys();
    }
    fn hold_log_off(&mut self, is_held: bool) { INBOX.with(|i| i.is_held.set(is_held)); }
    fn copy(&mut self, text: &str) -> Result<(), Trouble> { sys::copy(self.parts[0].h, text) }
    fn paste(&mut self) -> Option<String> { sys::paste(self.parts[0].h) }
    fn watch_copies(&mut self, is_on: bool) {
        if is_on == self.is_watching_copies { return; }
        // It counts as on only when Windows agreed, so the next call tries again.
        if sys::watch_copies(self.parts[0].h, is_on) { self.is_watching_copies = is_on; }
    }
    fn peek(&mut self, start: &str, most: usize) -> Option<String> { sys::peek(self.parts[0].h, start, most) }
    fn is_dark(&self) -> bool { sys::is_dark() }
    fn can_move(&self) -> bool { sys::can_move() }
    fn quit(&mut self) { self.is_quitting = true; }
}
