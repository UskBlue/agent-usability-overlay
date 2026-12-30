//! What a click or a typed word in a menu means. `MenuState::act` does what only concerns the menus, and tells the app the rest as effects.
use crate::state::*;
use overlay_ui::Id;
pub use overlay_ui::Menu;

/// The boxes to type in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot { Count, WalkExtra, NewExtra, OwnName, OwnText, Link, Code, Address, Idea, ProjectName, ProjectPrompt, PastFind, ReportExtra, ReportOwn, Often, Fire }

impl Slot {
    const ALL: [Slot; 16] = [Slot::Count, Slot::WalkExtra, Slot::NewExtra, Slot::OwnName, Slot::OwnText, Slot::Link, Slot::Code, Slot::Address, Slot::Idea, Slot::ProjectName, Slot::ProjectPrompt, Slot::PastFind, Slot::ReportExtra, Slot::ReportOwn, Slot::Often, Slot::Fire];
    pub(crate) fn name(self) -> &'static str { ["count", "walk-extra", "new-extra", "own-name", "own-text", "link", "code", "address", "idea", "project-name", "project-prompt", "past-find", "report-extra", "report-own", "often", "fire"][self as usize] }
    pub(crate) fn of(id: Id) -> Slot { Slot::ALL.into_iter().find(|s| s.name() == id.0).unwrap_or(Slot::Address) }
    pub fn menu(self) -> Menu {
        match self {
            Slot::Count | Slot::WalkExtra | Slot::PastFind => Menu::Walk,
            Slot::NewExtra => Menu::New,
            Slot::Idea | Slot::ProjectName | Slot::ProjectPrompt => Menu::Project,
            Slot::ReportExtra | Slot::ReportOwn | Slot::Often => Menu::Report,
            Slot::OwnName | Slot::OwnText | Slot::Fire => Menu::Mine,
            Slot::Link | Slot::Code | Slot::Address => Menu::Sync,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick { Level, Style, Past, Look, Extra, Helpers, Model, Detail, Agents, Action, GitHub, Start, Report, Unit, WaitAt }

/// What an element of a menu says when it is used. Folders are those the menu was drawn for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    Typed(Slot, String),
    /// The box lost the keyboard.
    Left(Slot),
    WalkTab { is_past: bool },
    /// Opens an old idea in the list, or folds it.
    OpenIdea { number: i64, name: String },
    /// What the person thinks of it: the second word of one of MARKS, or "".
    MarkIdea { number: i64, name: String, mark: &'static str },
    /// Opens or folds the advanced settings of GalleryWalk.
    Advanced,
    Count(String),
    Pick(Pick, String),
    Remember,
    StartWalk,
    SendPicks,
    OpenPage { page: String, folder: String },
    StartNew,
    StartProject,
    /// The usual prompt for new projects again.
    ResetPrompt,
    AskReport,
    ReportTab { is_todo: bool },
    /// Asks the open chat what is done, or for the whole list when `is_whole`.
    AskTodo { is_whole: bool },
    /// The person ticks a task off, or takes the tick away: by the chat's id and the task's number.
    TurnTask(String, u32),
    DropTodo(String),
    NewOnly,
    /// Leave out a report when nothing is new, or not.
    Skipping,
    /// Asks the open chat again and again, as often as was picked.
    StartAsking,
    /// By the chat's id, or the project's.
    StopAsking(String),
    /// Takes the schedule of a project off the list, and does no more than that.
    HideAsking(String),
    PutBack(String),
    MakeSave,
    SyncTab { is_pcs: bool },
    OpenIssues,
    Update,
    AutoSync,
    ChooseParts(String),
    TakeAll(Option<String>),
    SyncNow(Option<String>),
    /// By the part's key.
    TurnPart(String),
    TakeParts { folder: String, url: String },
    CancelParts,
    Tailscale,
    CopyCode,
    NewCode,
    Connect,
    RemovePc(u64),
    TurnShown(String),
    ShowAll,
    /// The buttons go back to the order they had at first.
    FirstOrder,
    /// The names on the buttons in the title bar, off or on.
    IconsOnly,
    OwnTab { is_keys: bool },
    QuietTab,
    /// Begins to link the project on screen, for sending to it without typing.
    LinkProject,
    AskTask,
    OpenTasks,
    StopLinking,
    /// By the project's id.
    TryLink(String),
    Unlink(String),
    PressOwn(usize),
    Up(usize),
    Change(usize),
    AddStarter(usize),
    MakeOwn,
    OwnIcon(String),
    SaveOwn,
    BackOwn,
    DeleteOwn,
    /// The box for keys got the keyboard, or lost it.
    KeyTurned(usize, bool),
    /// A good combination, or "" for none.
    KeyPressed(usize, String),
    /// The cross of a menu that was dragged off its button: the app closes it.
    PutAway,
}
impl MenuAction {
    /// The menu it comes from. Several can be open at once, and one must leave what is typed in another alone.
    pub fn menu(&self) -> Option<Menu> {
        use MenuAction as A;
        Some(match self {
            A::Typed(slot, _) | A::Left(slot) => slot.menu(),
            A::Pick(Pick::Detail | Pick::Agents | Pick::Action, _) | A::StartNew => Menu::New,
            A::Pick(Pick::GitHub | Pick::Start, _) | A::StartProject | A::ResetPrompt => Menu::Project,
            A::Pick(Pick::Report | Pick::Unit | Pick::WaitAt, _) | A::AskReport | A::ReportTab { .. } | A::AskTodo { .. } | A::TurnTask(..) | A::DropTodo(_) | A::NewOnly | A::Skipping | A::StartAsking | A::StopAsking(_) | A::HideAsking(_) => Menu::Report,
            A::PutBack(_) | A::MakeSave => Menu::Saves,
            A::SyncTab { .. } | A::OpenIssues | A::Update | A::AutoSync | A::ChooseParts(_) | A::TakeAll(_) | A::SyncNow(_) | A::TurnPart(_) | A::TakeParts { .. } | A::CancelParts
                | A::Tailscale | A::CopyCode | A::NewCode | A::Connect | A::RemovePc(_) => Menu::Sync,
            A::TurnShown(_) | A::ShowAll | A::FirstOrder | A::IconsOnly => Menu::Settings,
            A::OwnTab { .. } | A::QuietTab | A::LinkProject | A::AskTask | A::OpenTasks | A::StopLinking | A::TryLink(_) | A::Unlink(_) | A::PressOwn(_) | A::Up(_) | A::Change(_) | A::AddStarter(_) | A::MakeOwn | A::OwnIcon(_) | A::SaveOwn | A::BackOwn | A::DeleteOwn | A::KeyTurned(..) | A::KeyPressed(..) => Menu::Mine,
            A::PutAway => return None,
            _ => Menu::Walk,
        })
    }
}

/// What the app has to do, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Keep `MenuState::choices`.
    Save,
    /// Draw the bar and the open menus again.
    Redraw,
    /// Other buttons show in the title bar: measure and place it anew, then draw the settings again.
    PartsChanged,
    /// Keep what the person thinks of an old idea of the open chat's folder, then draw the menu again.
    MarkIdea { number: i64, name: String, mark: &'static str, folder: String },
    /// Close the menu and send the walk.
    Walk,
    /// Close the menu and send the picks that are waiting.
    SendPicks,
    /// Close the menu and continue in a new chat.
    New,
    /// Close the menu and start a new project.
    Project,
    /// Close the menu and ask the open chat for a report.
    Report,
    /// Ask the open chat about its to-do list. The menu stays open, to show the answer.
    AskTodo { is_whole: bool },
    TurnTask(String, u32),
    DropTodo(String),
    /// Ask the open chat now, and then again each time this many milliseconds went by.
    StartAsking(overlay_model::time::Ms),
    StopAsking(String),
    HideAsking(String),
    MakeSave,
    /// The save point's file. Check that it still belongs to the open chat.
    PutBack(String),
    /// Install the latest version of the overlay.
    UpdateNow,
    SetLink { folder: String, url: String },
    RunSync { folder: Option<String>, takes_all: bool },
    /// Look what is in the project, then set `MenuState::choice`.
    PickParts(String),
    /// Keep these parts for the folder, then sync. Check that the folder and link are still the ones here.
    Chosen(Choice),
    /// Show it in the browser or its folder; never open a file.
    OpenPage { page: String, folder: String },
    /// The page for ideas and problems, in the browser.
    OpenIssues,
    SetTailscale(bool),
    SetCode(String),
    NewCode,
    /// Copy the code, then tell `MenuState::copied`.
    CopyCode,
    /// Then put the answer in `MenuState::pc_words`.
    AddPc(String),
    RemovePc(u64),
    /// Close the menu and send this button's prompt.
    Press(usize),
    /// Begin to link the project on screen, then set `Facts::linking`.
    LinkProject,
    /// Put the words that make the scheduled task in that project's chat.
    AskTask,
    /// The page with the scheduled tasks, in the browser.
    OpenTasks,
    StopLinking,
    /// This was typed or pasted for the project that is being linked. It can hold a token: don't keep or show it. When it has what is needed, call `MenuState::took_fire`.
    Pasted(String),
    TryLink(String),
    Unlink(String),
    /// Other keys: listen to them anew. While `MenuState::picking` is set, listen to none.
    KeysChanged,
}

/// What was clicked once and needs a second click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked { Save(String), Code, TakeAll, /** Taking the to-do list of this chat away. */ Todo(String), Unlink(String) }

/// A button being made or changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Editing {
    /// None for a new one.
    pub at: Option<usize>,
    pub draft: OwnButton,
    pub is_missing: bool,
}

/// What the menus remember while the overlay runs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuState {
    pub choices: Choices,
    /// Those that were dragged off their button, and stay open.
    pub torn: Vec<Menu>,
    /// Whose boxes are emptied when it is drawn anew.
    #[doc(hidden)]
    pub turning: Option<Menu>,
    pub is_on_past: bool,
    pub is_on_advanced: bool,
    /// The page of the progress menu with the to-do list.
    pub is_on_todo: bool,
    /// In the list of old ideas: what is looked for, the first word of the MARKS it shows ("" for all), and the one that is open.
    pub past_find: String,
    pub past_show: String,
    pub open_idea: Option<(i64, String)>,
    pub is_on_keys: bool,
    pub is_on_quiet: bool,
    /// How the last step of sending quietly went.
    pub quiet_words: String,
    /// Goes up when what was pasted is taken, so that its box is empty at once.
    pub fire_turn: usize,
    pub is_on_pcs: bool,
    pub editing: Option<Editing>,
    pub asked: Option<Asked>,
    pub synced: Synced,
    pub choice: Option<Choice>,
    pub pc_words: String,
    /// The key box that waits for keys: the overlay's own keys pause.
    pub picking: Option<usize>,
    /// What is in a box and not kept yet.
    pub count_box: Option<String>,
    pub often_box: Option<String>,
    pub link_box: Option<(Option<String>, String)>,
    pub code_box: Option<String>,
    pub address_box: String,
    /// Goes up when the boxes of the Sync menu are emptied: with another id they show what is kept.
    pub turn: usize,
    /// The box with the keyboard.
    pub typing: Option<Slot>,
}

pub(crate) const SHORT_FIRST: &str = "Short first";
pub(crate) const PLAIN: &str = "No big words";
pub(crate) const COLORS: &str = "Project colors";
const CONNECTING: &str = "Connecting...";

impl MenuState {
    pub fn has_choice(&self, folder: Option<&str>, url: &str) -> bool { self.choice.as_ref().is_some_and(|c| Some(c.folder.as_str()) == folder && c.url == url) }

    /// Takes what was chosen in the overlay of another app. A button that is being changed here stays with the same one, or becomes a new one when that is gone.
    pub fn take_choices(&mut self, new: Choices) {
        if let Some(e) = &mut self.editing { e.at = e.at.and_then(|i| self.choices.own.get(i)).and_then(|was| new.own.iter().position(|o| o == was)); }
        let keys = Keys { chosen: new.keys.chosen.clone(), ..self.choices.keys.clone() };
        self.choices = Choices { keys, ..new };
    }

    /// A button is half made. It stays when the menu closes, and nothing may restart the overlay then.
    pub fn has_draft(&self) -> bool {
        self.editing.as_ref().is_some_and(|e| {
            let was = e.at.and_then(|i| self.choices.own.get(i)).cloned().unwrap_or_default();
            was.name != e.draft.name || was.text != e.draft.text
        })
    }

    /// What is in the box for the link: what was typed, else the folder's own, else the overlay's.
    pub fn link<'a>(&'a self, facts: &'a Facts) -> &'a str {
        match &self.link_box {
            Some((f, typed)) if f.as_deref() == facts.folder() => typed,
            _ => Self::saved_link(facts),
        }
    }
    pub fn saved_link(facts: &Facts) -> &str { if facts.folder().is_some() && parse_link(&facts.link).is_some() { &facts.link } else { HOME } }

    /// Call it before a menu opens.
    pub fn opened(&mut self, menu: Menu) {
        self.turning = Some(menu);
        self.forget_boxes();
        match menu {
            Menu::Walk => { self.past_find.clear(); self.open_idea = None; }
            Menu::Saves | Menu::Report => self.asked = None,
            Menu::Sync => { self.asked = None; self.is_on_pcs = false; }
            Menu::Mine => { self.asked = None; if !self.has_draft() { self.editing = None; } }
            _ => {}
        }
    }

    /// Call it when a menu closes: what was typed is kept, as when the box loses the keyboard.
    pub fn closed(&mut self, menu: Menu, facts: &Facts) -> Vec<Effect> {
        let mut out = vec![];
        if let Some(f) = self.typing.filter(|f| f.menu() == menu) { out = self.act(MenuAction::Left(f), facts); out.retain(|e| *e != Effect::Redraw); }
        // A setup goes on while the person is at Claude's page, so its tab stays for them.
        if menu == Menu::Mine { self.stop_picking(&mut out); if facts.linking.is_none() { self.is_on_quiet = false; } }
        self.turning = Some(menu);
        self.forget_boxes();
        out
    }

    /// The address and code go to nothing when the menu is drawn anew, as do links that were not kept.
    /// Only those of the menu it is about: what is typed in another one that is open stays.
    fn forget_boxes(&mut self) {
        if self.typing.is_some_and(|f| Some(f.menu()) == self.turning) { self.typing = None; }
        match self.turning {
            Some(Menu::Walk) => self.count_box = None,
            Some(Menu::Report) => self.often_box = None,
            Some(Menu::Sync) => { self.turn = self.turn.wrapping_add(1); self.link_box = None; self.code_box = None; self.address_box.clear(); }
            _ => {}
        }
    }

    /// What was pasted is in good hands, and goes from the box.
    pub fn took_fire(&mut self) { self.fire_turn = self.fire_turn.wrapping_add(1); if self.typing == Some(Slot::Fire) { self.typing = None; } }

    pub fn copied(&mut self, is_fine: bool) {
        self.pc_words = if is_fine { "Copied. Paste it here on the other PC, under Sync, My PCs." } else { "Couldn't copy it. Try again" }.into();
    }

    fn keep_link(&self, facts: &Facts, out: &mut Vec<Effect>) {
        let Some((Some(folder), typed)) = &self.link_box else { return };
        if Some(folder.as_str()) == facts.folder() && (typed.trim().is_empty() || parse_link(typed).is_some()) {
            let url = if is_home(typed) { "" } else { typed.trim() };
            if url != facts.link { out.push(Effect::SetLink { folder: folder.clone(), url: url.into() }); }
        }
    }
    fn keep_code(&self, out: &mut Vec<Effect>) {
        if let Some(c) = &self.code_box { if c.trim().is_empty() || is_code(c) { out.push(Effect::SetCode(c.trim().into())); } }
    }
    fn say_sync(&mut self, folder: Option<String>, words: String) { self.synced = Synced { folder, words, ..Default::default() }; }

    pub fn act(&mut self, action: MenuAction, facts: &Facts) -> Vec<Effect> {
        use Effect as E;
        use MenuAction as A;
        let mut out = vec![];
        self.turning = action.menu();
        match &action { A::Typed(f, _) => self.typing = Some(*f), A::Left(f) if self.typing == Some(*f) => self.typing = None, _ => {} }
        // The Sync menu's boxes are emptied when it is drawn anew: a good link or code in them is kept first.
        if self.turning == Some(Menu::Sync) && !matches!(action, A::Typed(..) | A::Left(_) | A::SyncNow(_) | A::Connect | A::CopyCode | A::ChooseParts(_)) { self.keep_link(facts, &mut out); self.keep_code(&mut out); }
        let c = &mut self.choices;
        match action {
            A::Typed(field, text) => match field {
                Slot::Count => {
                    let text = if text.is_empty() || c.set_count(&text) { text } else { String::new() }; // Pasted words, or a zero.
                    if text.is_empty() && !c.has_usual_count() { c.count = "50".into(); }
                    self.count_box = Some(text);
                    out.push(E::Redraw);
                }
                Slot::WalkExtra => c.walk_extra = text,
                Slot::PastFind => { self.past_find = text; out.push(E::Redraw); }
                Slot::NewExtra => c.new_extra = text,
                Slot::Idea => c.idea = text,
                Slot::ProjectName => c.project_name = text,
                Slot::ProjectPrompt => c.project_prompt = if text.trim() == overlay_model::PROJECT_PROMPT { String::new() } else { text },
                Slot::ReportExtra => c.report_extra = text,
                Slot::ReportOwn => c.report_own = text,
                Slot::Often => { self.often_box = Some(if text.is_empty() || c.set_often(&text) { text } else { String::new() }); out.push(E::Redraw); }
                Slot::OwnName => if let Some(e) = &mut self.editing { e.draft.name = text },
                Slot::OwnText => if let Some(e) = &mut self.editing { e.draft.text = text },
                Slot::Link => self.link_box = Some((facts.folder().map(Into::into), text)),
                Slot::Code => self.code_box = Some(text),
                Slot::Address => self.address_box = text,
                Slot::Fire => out.push(E::Pasted(text)),
            },
            A::Left(field) => match field {
                Slot::Count => { self.count_box = None; out.extend([E::Save, E::Redraw]); }
                Slot::Often => { self.often_box = None; out.extend([E::Save, E::Redraw]); }
                Slot::WalkExtra | Slot::NewExtra | Slot::Idea | Slot::ProjectName | Slot::ProjectPrompt | Slot::ReportExtra | Slot::ReportOwn => out.push(E::Save),
                Slot::Link => self.keep_link(facts, &mut out),
                Slot::Code => self.keep_code(&mut out),
                Slot::Fire => { self.took_fire(); out.push(E::Redraw); }
                _ => {}
            },
            A::WalkTab { is_past } => { self.is_on_past = is_past; self.redraw(&mut out); }
            A::OpenIdea { number, name } => { let it = Some((number, name)); self.open_idea = if self.open_idea == it { None } else { it }; self.redraw(&mut out); }
            A::MarkIdea { number, name, mark } => if let Some(folder) = facts.folder() { out.push(E::MarkIdea { number, name, mark, folder: folder.into() }); self.redraw(&mut out); },
            A::Advanced => { self.is_on_advanced = !self.is_on_advanced; self.redraw(&mut out); }
            A::Count(v) => { c.count = v; self.done(&mut out); }
            A::Pick(what, v) => {
                match what {
                    Pick::Level => c.level = v,
                    Pick::Past => { self.past_show = if v == "All" { String::new() } else { v }; self.redraw(&mut out); return out; }
                    Pick::Look => c.look = v,
                    Pick::Extra => { let on = match v.as_str() { SHORT_FIRST => &mut c.is_short, PLAIN => &mut c.is_plain, _ => &mut c.has_colors }; *on = !*on; }
                    Pick::Helpers => c.help_mut().count = v,
                    Pick::Model => c.help_mut().model = v,
                    Pick::Detail => c.detail = v,
                    Pick::Agents => c.agents = v,
                    Pick::Action => c.action = v,
                    Pick::GitHub => c.github = if c.github == v { String::new() } else { v }, // A second click takes it away.
                    Pick::Start => c.start = v,
                    Pick::Report => c.report = v,
                    Pick::Unit => c.unit = v,
                    Pick::WaitAt => c.wait_at = v,
                    Pick::Style => if let Some(at) = c.picked.iter().position(|p| *p == v) { c.picked.remove(at); } else { c.picked.push(v); },
                }
                self.done(&mut out);
            }
            A::Remember => { c.is_remembering = !c.is_remembering; self.done(&mut out); }
            A::StartWalk => out.extend([E::Save, E::Walk]),
            A::SendPicks => out.push(E::SendPicks),
            A::StartNew => out.extend([E::Save, E::New]),
            A::StartProject => out.extend([E::Save, E::Project]),
            A::ResetPrompt => { c.project_prompt.clear(); self.done(&mut out); }
            A::AskReport => out.extend([E::Save, E::Report]),
            A::ReportTab { is_todo } => { self.is_on_todo = is_todo; self.asked = None; self.redraw(&mut out); }
            A::AskTodo { is_whole } => { self.asked = None; out.push(E::AskTodo { is_whole }); self.redraw(&mut out); }
            A::TurnTask(chat, number) => { out.push(E::TurnTask(chat, number)); self.redraw(&mut out); }
            A::DropTodo(chat) => {
                if self.asked == Some(Asked::Todo(chat.clone())) { self.asked = None; out.push(E::DropTodo(chat)); } else { self.asked = Some(Asked::Todo(chat)); }
                self.redraw(&mut out);
            }
            A::Skipping => { c.is_skipping = !c.is_skipping; self.done(&mut out); }
            A::NewOnly => { c.is_new_only = !c.is_new_only; self.done(&mut out); }
            A::StartAsking => { let every = c.every(); out.extend([E::Save, E::StartAsking(every)]); self.redraw(&mut out); }
            A::HideAsking(project) => { out.push(E::HideAsking(project)); self.redraw(&mut out); }
            A::StopAsking(chat) => { out.push(E::StopAsking(chat)); self.redraw(&mut out); }
            A::OpenPage { page, folder } => out.push(E::OpenPage { page, folder }),
            A::MakeSave => out.push(E::MakeSave),
            A::PutBack(file) => {
                if self.asked == Some(Asked::Save(file.clone())) { self.asked = None; out.push(E::PutBack(file)); } else { self.asked = Some(Asked::Save(file)); self.redraw(&mut out); }
            }
            A::SyncTab { is_pcs } => {
                self.is_on_pcs = is_pcs;
                self.asked = None;
                if is_pcs { self.pc_words.clear(); }
                self.redraw(&mut out);
            }
            A::OpenIssues => out.push(E::OpenIssues),
            A::Update => out.push(E::UpdateNow),
            A::AutoSync => {
                c.is_auto_sync = !c.is_auto_sync;
                c.touched_auto_sync = true;
                let updates = c.is_auto_sync && facts.has_new;
                out.push(E::Save);
                if updates { out.push(E::UpdateNow); } else { self.redraw(&mut out); }
            }
            A::ChooseParts(folder) => { self.keep_link(facts, &mut out); out.push(E::PickParts(folder)); }
            A::TakeAll(folder) => {
                if self.asked == Some(Asked::TakeAll) { self.asked = None; out.push(E::RunSync { folder, takes_all: true }); } else { self.asked = Some(Asked::TakeAll); self.redraw(&mut out); }
            }
            A::SyncNow(folder) => {
                let typed = self.link(facts).trim().to_string();
                if !typed.is_empty() && parse_link(&typed).is_none() {
                    self.say_sync(folder, "That isn't a GitHub project link. It looks like github.com/name/project".into());
                    self.redraw(&mut out);
                } else if folder.is_none() && !typed.is_empty() && !is_home(&typed) {
                    self.say_sync(folder, format!("Open {} first, so I know which folder it goes in.", facts.a_chat()));
                    self.redraw(&mut out);
                } else {
                    self.keep_link(facts, &mut out);
                    out.push(E::RunSync { folder, takes_all: false });
                }
            }
            A::TurnPart(key) => {
                if let Some(p) = self.choice.as_mut().and_then(|c| c.parts.iter_mut().find(|p| p.key == key)) { p.is_taken = !p.is_taken; }
                self.redraw(&mut out);
            }
            A::TakeParts { folder, url } => {
                if let Some(choice) = self.choice.as_ref().filter(|c| c.folder == folder && c.url == url && c.can_sync()) { out.push(E::Chosen(choice.clone())); }
            }
            A::CancelParts => { self.choice = None; self.redraw(&mut out); }
            A::Tailscale => { out.push(E::SetTailscale(!facts.pcs.is_tailscale_on)); self.redraw(&mut out); }
            A::CopyCode => { self.keep_code(&mut out); out.push(E::CopyCode); self.redraw(&mut out); }
            A::NewCode => {
                if !facts.pcs.code.is_empty() && self.asked != Some(Asked::Code) { self.asked = Some(Asked::Code); } else {
                    self.asked = None;
                    self.pc_words = "Windows may ask about your network. Press Allow for private networks.".into();
                    out.push(E::NewCode);
                }
                self.redraw(&mut out);
            }
            A::Connect => {
                if self.code_box.as_ref().is_some_and(|c| !c.trim().is_empty() && !is_code(c)) {
                    self.pc_words = "That code isn't complete. Copy it from your other PC.".into();
                    self.redraw(&mut out);
                } else {
                    self.keep_code(&mut out);
                    if self.pc_words == CONNECTING { return out; }
                    self.pc_words = CONNECTING.into();
                    out.push(E::AddPc(self.address_box.clone()));
                    self.redraw(&mut out);
                }
            }
            A::RemovePc(id) => {
                out.push(E::RemovePc(id));
                self.pc_words = "Removed. To cut that PC off for good, make a new code.".into();
                self.redraw(&mut out);
            }
            A::TurnShown(part) => {
                if let Some(at) = c.hidden.iter().position(|h| *h == part) { c.hidden.remove(at); } else { c.hidden.push(part); }
                out.extend([E::Save, E::PartsChanged]);
            }
            A::IconsOnly => { c.is_icons = !c.is_icons; out.extend([E::Save, E::PartsChanged]); }
            A::ShowAll => { c.hidden.clear(); out.extend([E::Save, E::PartsChanged]); }
            A::FirstOrder => { c.order.clear(); out.extend([E::Save, E::PartsChanged]); }
            A::QuietTab => { self.is_on_quiet = true; self.asked = None; self.stop_picking(&mut out); self.redraw(&mut out); }
            A::LinkProject => { self.quiet_words.clear(); out.push(E::LinkProject); }
            A::AskTask => out.push(E::AskTask),
            A::OpenTasks => out.push(E::OpenTasks),
            A::StopLinking => { self.quiet_words.clear(); out.push(E::StopLinking); self.redraw(&mut out); }
            A::TryLink(project) => out.push(E::TryLink(project)),
            A::Unlink(project) => {
                if self.asked == Some(Asked::Unlink(project.clone())) { self.asked = None; out.push(E::Unlink(project)); } else { self.asked = Some(Asked::Unlink(project)); }
                self.redraw(&mut out);
            }
            A::OwnTab { is_keys } => { self.is_on_keys = is_keys; self.is_on_quiet = false; self.stop_picking(&mut out); self.redraw(&mut out); }
            A::PressOwn(at) => out.push(E::Press(at)),
            A::Up(at) => { if at > 0 && at < c.own.len() { c.own.swap(at - 1, at); } self.done(&mut out); }
            A::Change(at) => {
                if let Some(own) = c.own.get(at) { self.editing = Some(Editing { at: Some(at), draft: own.clone(), is_missing: false }); }
                self.redraw(&mut out);
            }
            A::AddStarter(at) => {
                if let Some((name, icon, text)) = STARTERS.get(at) { c.own.push(OwnButton { name: (*name).into(), icon: (*icon).into(), text: (*text).into() }); }
                self.done(&mut out);
            }
            A::MakeOwn => { self.editing = Some(Editing { draft: OwnButton { icon: GLYPHS[0].into(), ..Default::default() }, ..Default::default() }); self.redraw(&mut out); }
            A::OwnIcon(sign) => { if let Some(e) = &mut self.editing { e.draft.icon = sign; e.is_missing = false; } self.redraw(&mut out); }
            A::SaveOwn => {
                let Some(e) = &mut self.editing else { return out };
                let (name, text) = (e.draft.name.trim(), e.draft.text.trim());
                if name.is_empty() || text.is_empty() { e.is_missing = true; out.push(E::Redraw); return out; }
                let own = OwnButton { name: name.into(), icon: e.draft.icon.clone(), text: text.into() };
                match e.at.and_then(|i| c.own.get_mut(i)) { Some(old) => *old = own, None => c.own.push(own) }
                self.editing = None;
                self.done(&mut out);
            }
            A::BackOwn => { self.editing = None; self.redraw(&mut out); }
            A::DeleteOwn => {
                if let Some(at) = self.editing.take().and_then(|e| e.at).filter(|at| *at < c.own.len()) { c.own.remove(at); }
                self.done(&mut out);
            }
            A::PutAway => {}
            A::KeyTurned(at, true) => { self.picking = Some(at); out.push(E::KeysChanged); }
            A::KeyTurned(at, false) => if self.picking == Some(at) { self.stop_picking(&mut out); },
            A::KeyPressed(at, combo) => {
                c.keys.set(at, &combo);
                self.picking = None;
                out.extend([E::Save, E::KeysChanged]); // Tried at once, so the list tells if another app has it.
                self.redraw(&mut out);
            }
        }
        out
    }

    fn stop_picking(&mut self, out: &mut Vec<Effect>) { if self.picking.take().is_some() { out.push(Effect::KeysChanged); } }
    fn redraw(&mut self, out: &mut Vec<Effect>) { self.forget_boxes(); out.push(Effect::Redraw); }
    fn done(&mut self, out: &mut Vec<Effect>) { out.push(Effect::Save); self.redraw(out); }
}

impl Choice {
    /// False while GitHub doesn't tell what is in the project.
    pub fn is_known(&self) -> bool { self.parts.iter().any(|p| p.files > 0) }
    pub fn can_sync(&self) -> bool { !self.is_known() || self.parts.iter().any(|p| p.is_taken) }
}
