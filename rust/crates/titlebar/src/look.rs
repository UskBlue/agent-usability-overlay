use crate::{Ask, Fail, Kid, Kind, NameFrom, Place, Screen, Span, Target, TargetApp, WindowId};
use overlay_model::one_line;
use std::fmt::Write;

/// What the title bar told. The default is a look that told nothing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Look {
    pub window: WindowId,
    /// What the window was called, as Windows keeps it.
    pub title: String,
    /// False while the app does not tell what is on screen. Then the names say nothing: use `chat_names`.
    pub is_read: bool,
    pub taken: Vec<Span>,
    /// The line at the right edge of the app's sidebar, which runs up through the title bar; None while there is no sidebar. Looks from
    /// `Watch` have it in `taken` too.
    pub line: Option<Span>,
    /// How wide the window was then.
    pub wide: i32,
    /// What may be the name of the chat on screen, the most certain first.
    pub names: Vec<String>,
    /// The project on screen, if the title bar tells: two projects can have a chat with one name.
    pub project: Option<String>,
}

impl Look {
    /// For `Snapshot::show`: None when the title bar could not be read, empty when no chat is on screen.
    pub fn chat_names(&self) -> Option<&[String]> { self.is_read.then_some(&self.names[..]) }

    /// Where the icons are once the window has another width: those in the right half go along with its right edge.
    pub fn taken_at(&self, wide: i32) -> Vec<Span> {
        let by = wide - self.wide;
        self.taken.iter().map(|s| if self.wide == 0 || s.l + s.r < self.wide { *s } else { Span::new(s.l + by, s.r + by) }).collect()
    }
}

/// What holds the title bar's icons, and how these lay in it: enough to tell cheaply that nothing changed.
struct Holder<P> { of: P, key: String, ask: Ask }

/// A look, with what is needed to ask later whether it still holds. Dropping it gives all memory back, also the app's.
pub struct Seen<P> { pub look: Look, holders: Vec<Holder<P>>, app: &'static TargetApp }

impl<P> Seen<P> {
    /// Whether there are icons to tell by that nothing changed.
    pub fn can_check(&self) -> bool { !self.holders.is_empty() && !self.look.taken.is_empty() }

    /// Whether the icons still lie as they did, and a button that names the chat still says the same. False if that can't be told: only a
    /// whole look does then.
    pub fn is_still<S: Screen<Piece = P>>(&self, screen: &S, frame: Place, scale: f64) -> bool {
        let bar = Bar { frame, scale, app: self.app };
        self.can_check() && self.holders.iter().all(|h| screen.kids(&h.of, h.ask).is_ok_and(|kids| bar.lay(&kids, h.ask) == h.key))
    }

    /// Gives the memory back but keeps the look. It can't be asked whether the icons are still there after this.
    pub fn let_go(&mut self) { self.holders.clear(); }
}

/// The title bar of one window.
#[derive(Clone, Copy)]
struct Bar { frame: Place, scale: f64, app: &'static TargetApp }

impl Bar {
    fn bottom(&self) -> f64 { self.frame.t as f64 + self.app.bar_height * self.scale }

    /// Whether something lies in the title bar like an icon or a few of them, and not under the window's own three buttons.
    fn holds(&self, r: &Place) -> bool { r.width() * 2 < self.frame.width() && self.reaches(r) }

    /// The same, however wide it is.
    fn reaches(&self, r: &Place) -> bool {
        r.is_sized() && ((r.t + r.b) as f64) / 2.0 < self.bottom() && r.height() as f64 <= (self.app.bar_height + 4.0) * self.scale
            && (r.l as f64) < self.frame.r as f64 - (self.app.caption + 2.0) * self.scale && r.r > self.frame.l
    }

    /// The name of the chat, from the button that tells it.
    fn chat_in<P>(&self, kid: &Kid<P>) -> Option<String> {
        let NameFrom::Button { chat, .. } = self.app.name else { return None };
        if !kid.kind.is_solid() || !self.reaches(&kid.place) { return None; }
        kid.name.strip_prefix(chat).map(one_line).filter(|n| !n.is_empty())
    }

    /// How everything in a holder lies that reaches into the title bar.
    fn lay<P>(&self, kids: &[Kid<P>], ask: Ask) -> String {
        let (mut key, mut unsized_ones) = (String::new(), 0);
        for kid in kids {
            let r = &kid.place;
            if !r.is_sized() { unsized_ones += 1; continue; }
            if (r.t as f64) < self.bottom() && r.b > self.frame.t {
                let _ = write!(key, "{:?}:{},{},{},{} ", kid.kind, r.l - self.frame.l, r.t - self.frame.t, r.width(), r.height());
                if ask == Ask::PlacesAndNames { let _ = write!(key, "{:?} ", kid.name); }
            }
        }
        let _ = write!(key, "{unsized_ones}");
        key
    }
}

fn clean(name: &str, tails: &[&str]) -> String {
    let name = one_line(name);
    match tails.iter().find_map(|t| name.strip_suffix(t)) { Some(n) => n.to_string(), None => name }
}

struct Walk<'a, S: Screen> { screen: &'a S, bar: Bar, look: Look, holders: Vec<Holder<S::Piece>>, left: u32 }

/// A whole look. `title` is what the window was called just before.
pub fn look<S: Screen>(screen: &S, at: Target, frame: Place, scale: f64, title: &str) -> Result<Seen<S::Piece>, Fail> {
    let look = Look { window: at.window, title: title.to_string(), wide: frame.width(), ..Look::default() };
    // Never a long walk, whatever the app shows.
    let mut walk = Walk { screen, bar: Bar { frame, scale, app: at.app }, look, holders: Vec::new(), left: 400 };
    walk.name(title);
    walk.go(screen.root(at.window)?, false)?;
    let Walk { mut look, holders, .. } = walk;
    look.taken.sort();
    // Two buttons that name different chats: neither can be trusted.
    if matches!(at.app.name, NameFrom::Button { .. }) && look.names.len() > 1 { look.names.clear(); }
    Ok(Seen { look, holders, app: at.app })
}

impl<S: Screen> Walk<'_, S> {
    /// Takes the name of the window or a pane, if those tell the chat.
    fn name(&mut self, name: &str) {
        if let NameFrom::Window { tails } = self.bar.app.name { self.add(clean(name, tails)); }
    }
    fn add(&mut self, name: String) { if !name.is_empty() && !self.look.names.contains(&name) { self.look.names.push(name); } }

    /// The app's own page is as wide as the window, and any other site is not the app's.
    fn is_app(&self, page: &Kid<S::Piece>) -> Result<bool, Fail> {
        let wide = page.place.width();
        if wide > 3 && (wide as f64) < self.bar.frame.width() as f64 - 60.0 * self.bar.scale { return Ok(false); }
        if self.bar.app.site.is_none() { return Ok(true); }
        match self.screen.address(&page.piece) { Ok(a) => Ok(self.bar.app.is_own(&a)), Err(Fail::Gone) => Ok(false), Err(e) => Err(e) }
    }

    fn go(&mut self, parent: S::Piece, is_icon: bool) -> Result<(), Fail> {
        if self.left == 0 { return Ok(()); }
        self.left -= 1;
        let kids = match self.screen.kids(&parent, Ask::All) { Ok(k) => k, Err(Fail::Gone) => return Ok(()), Err(e) => return Err(e) }; // Gone since it was found.
        let Bar { frame, scale, app } = self.bar;
        // A box as small as an icon changes its own size or place if something in it does: what holds the box is enough. But another name can
        // be just as wide, so what holds the button with the chat's name is always asked for that too.
        let is_named = kids.iter().any(|k| self.bar.chat_in(k).is_some());
        if is_named || !is_icon && kids.iter().any(|k| self.bar.holds(&k.place)) {
            let ask = if is_named { Ask::PlacesAndNames } else { Ask::Places };
            self.holders.push(Holder { key: self.bar.lay(&kids, ask), of: parent, ask });
        } else { drop(parent); }
        for kid in kids {
            let r = kid.place;
            // A holder without a size of its own can still hold things that have one.
            let (is_sized, is_in_bar) = (r.is_sized(), self.bar.holds(&r));
            if is_sized && (r.t as f64 >= frame.t as f64 + app.names_height * scale || r.b <= frame.t) { continue; }
            if kid.kind.is_solid() {
                let chat = self.bar.chat_in(&kid);
                if is_in_bar || chat.is_some() { self.look.taken.push(Span::new(r.l - frame.l, r.r - frame.l)); }
                if let Some(name) = chat { self.look.is_read = true; self.add(name); }
                else if let NameFrom::Button { project, .. } = app.name { if is_in_bar { if let Some(p) = kid.name.strip_prefix(project) { self.look.project = Some(one_line(p)); } } }
                continue;
            }
            // The sidebar: from the top left corner down, and not as wide as the window.
            if is_sized && kid.kind == Kind::Group && ((r.l - frame.l).abs() as f64) <= 2.0 * scale && ((r.t - frame.t).abs() as f64) <= 2.0 * scale
                && r.height() * 2 > frame.height() && (r.width() as f64) < frame.width() as f64 * 0.7 {
                self.look.line = Some(Span::new((r.r as f64 - scale).floor() as i32 - frame.l, r.r - frame.l));
            }
            // The built-in browser keeps its pages in the same window, at the top left also while it is closed.
            if kid.kind == Kind::Document {
                if !self.is_app(&kid)? { continue; }
                if !kid.name.is_empty() { self.look.is_read = true; }
            }
            if is_sized && matches!(kid.kind, Kind::Document | Kind::Group | Kind::ToolBar) { self.name(&kid.name); }
            // Messages scroll by underneath, also behind the title bar: their words and buttons are no part of it.
            if kid.kind != Kind::Document && kid.scrolls || kid.name == app.messages || is_sized && (r.t as f64) < frame.t as f64 - 12.0 * scale { continue; }
            self.go(kid.piece, is_icon || is_in_bar)?;
        }
        Ok(())
    }
}

impl<P> Seen<P> { pub(crate) fn empty(look: Look, app: &'static TargetApp) -> Self { Seen { look, holders: Vec::new(), app } } }

/// For just before words are sent to a chat: what is on screen at this moment, beside what `Watch` does. None if that can't be told for sure.
pub fn look_now<S: Screen>(screen: &S, at: Target) -> Option<Look> {
    let (frame, title) = (screen.frame(at.window)?, screen.title(at.window));
    let told = look(screen, at, frame, screen.scale(at.window), &title).ok()?.look;
    (told.is_read && screen.frame(at.window) == Some(frame) && screen.title(at.window) == title).then_some(told)
}
