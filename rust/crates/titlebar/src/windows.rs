//! Windows' own way to read a screen, UI Automation. Everything it gives is let go of when dropped.
use crate::{project::{Hands, Part}, Ask, Fail, Kid, Kind, Place, Screen, WindowId};
use std::{cell::{Cell, RefCell}, ffi::c_void, sync::OnceLock, time::Instant};
use windows::{core::{Error, BSTR, HRESULT, VARIANT}, Win32::{Foundation::{HWND, RECT}, Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
    System::{Com::{CoCreateInstance, CoIncrementMTAUsage, CLSCTX_INPROC_SERVER}, SystemInformation::GetTickCount},
    UI::{Accessibility::*, HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE},
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}, WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW}}}};

/// One thing on the screen. What is in it can already have come along with it.
pub struct Element { of: IUIAutomationElement, has_kids: Cell<bool> }

pub struct Uia { reader: IUIAutomation, any: IUIAutomationCondition, deep: IUIAutomationCacheRequest, places: IUIAutomationCacheRequest, names: IUIAutomationCacheRequest, start: Instant }

fn hwnd(h: WindowId) -> HWND { HWND(h as *mut c_void) }
fn fail(e: Error) -> Fail { if e.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32) { Fail::Gone } else { Fail::Busy } }

impl Uia {
    /// To be made by the thread that looks: from here on it gets the screen's real pixels, also on a monitor with other scaling.
    pub fn new() -> windows::core::Result<Uia> {
        // Once, for as long as the program runs: no thread has to be the last one that lets go.
        static COM: OnceLock<()> = OnceLock::new();
        COM.get_or_init(|| { let _ = unsafe { CoIncrementMTAUsage() }; });
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE);
            let reader: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let ask = |ids: &[UIA_PROPERTY_ID], mode| -> windows::core::Result<IUIAutomationCacheRequest> {
                let ask = reader.CreateCacheRequest()?;
                for id in [UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId].iter().chain(ids) { ask.AddProperty(*id)?; }
                ask.SetAutomationElementMode(mode)?;
                Ok(ask)
            };
            let all = ask(&[UIA_NamePropertyId, UIA_ScrollVerticallyScrollablePropertyId], AutomationElementMode_Full)?;
            // Two levels in one question, which halves the number of questions.
            let deep = all.Clone()?;
            deep.SetTreeScope(TreeScope(TreeScope_Element.0 | TreeScope_Children.0))?;
            // Only what was asked for, without a way back to the thing itself.
            let (places, names) = (ask(&[], AutomationElementMode_None)?, ask(&[UIA_NamePropertyId], AutomationElementMode_None)?);
            Ok(Uia { any: reader.CreateTrueCondition()?, deep, places, names, reader, start: Instant::now() })
        }
    }
}

#[allow(non_upper_case_globals)]
fn kind(id: UIA_CONTROLTYPE_ID) -> Kind {
    match id {
        UIA_ButtonControlTypeId => Kind::Button, UIA_SplitButtonControlTypeId => Kind::SplitButton, UIA_HyperlinkControlTypeId => Kind::Link, UIA_EditControlTypeId => Kind::Edit,
        UIA_ComboBoxControlTypeId => Kind::ComboBox, UIA_TabItemControlTypeId => Kind::Tab, UIA_CheckBoxControlTypeId => Kind::CheckBox, UIA_RadioButtonControlTypeId => Kind::RadioButton,
        UIA_MenuItemControlTypeId => Kind::MenuItem, UIA_TextControlTypeId => Kind::Text, UIA_ImageControlTypeId => Kind::Image, UIA_ToolBarControlTypeId => Kind::ToolBar,
        UIA_GroupControlTypeId => Kind::Group, UIA_DocumentControlTypeId => Kind::Document, other => Kind::Other(other.0),
    }
}

impl Screen for Uia {
    type Piece = Element;

    fn frame(&self, window: WindowId) -> Option<Place> {
        let mut r = RECT::default();
        unsafe { DwmGetWindowAttribute(hwnd(window), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut c_void, size_of::<RECT>() as u32) }.ok()?;
        Some(Place::new(r.left, r.top, r.right, r.bottom))
    }

    fn scale(&self, window: WindowId) -> f64 { match unsafe { GetDpiForWindow(hwnd(window)) } { 0 => 1.0, dpi => dpi as f64 / 96.0 } }

    /// Windows itself keeps that, so the other program is not asked.
    fn title(&self, window: WindowId) -> String {
        let mut words = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd(window), &mut words) }.max(0) as usize;
        String::from_utf16_lossy(&words[..n])
    }

    fn is_used(&self, window: WindowId) -> bool {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        unsafe { GetForegroundWindow() == hwnd(window) && (!GetLastInputInfo(&mut last).as_bool() || GetTickCount().wrapping_sub(last.dwTime) < 10_000) }
    }

    fn now(&self) -> u64 { self.start.elapsed().as_millis() as u64 }

    fn root(&self, window: WindowId) -> Result<Element, Fail> { unsafe { self.reader.ElementFromHandle(hwnd(window)) }.map(|of| Element { of, has_kids: Cell::new(false) }).map_err(fail) }

    fn kids(&self, of: &Element, ask: Ask) -> Result<Vec<Kid<Element>>, Fail> {
        let request = match ask { Ask::All => &self.deep, Ask::Places => &self.places, Ask::PlacesAndNames => &self.names };
        let read = || -> windows::core::Result<Vec<Kid<Element>>> {
            unsafe {
                // Only once: whoever asks again wants to know how it is by then.
                let came_along = ask == Ask::All && of.has_kids.take();
                let found = match if came_along { of.of.GetCachedChildren() } else { of.of.FindAllBuildCache(TreeScope_Children, &self.any, request) } {
                    Ok(f) => f,
                    Err(e) if e.code().is_ok() => return Ok(Vec::new()), // Windows gave nothing, and no error either.
                    Err(e) => return Err(e),
                };
                let n = found.Length()?;
                let mut kids = Vec::with_capacity(n.max(0) as usize);
                for i in 0..n {
                    let piece = found.GetElement(i)?;
                    let r = piece.CachedBoundingRectangle().unwrap_or_default();
                    kids.push(Kid {
                        place: Place::new(r.left, r.top, r.right, r.bottom), kind: piece.CachedControlType().map_or(Kind::Other(0), kind),
                        name: if ask == Ask::Places { String::new() } else { piece.CachedName().map_or(String::new(), |n: BSTR| n.to_string()) },
                        scrolls: ask == Ask::All && piece.GetCachedPropertyValue(UIA_ScrollVerticallyScrollablePropertyId).is_ok_and(|v| bool::try_from(&v).unwrap_or(false)),
                        piece: Element { of: piece, has_kids: Cell::new(ask == Ask::All && !came_along) },
                    });
                }
                Ok(kids)
            }
        };
        read().map_err(fail)
    }

    fn address(&self, of: &Element) -> Result<String, Fail> {
        let value = unsafe { of.of.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.map_err(fail)?;
        Ok(BSTR::try_from(&value).map_or(String::new(), |b| b.to_string()))
    }
}

/// The folder of a file that was given to the app. It goes again some time later, as the app reads the file only once it needs it.
/// It is always the same folder: should that fail, the next file takes the place of this one, so they never pile up.
struct Lent(std::path::PathBuf);
impl Drop for Lent {
    fn drop(&mut self) {
        let folder = std::mem::take(&mut self.0);
        std::thread::spawn(move || for _ in 0..10 { std::thread::sleep(std::time::Duration::from_secs(15)); if std::fs::remove_dir_all(&folder).is_ok() || !folder.exists() { break; } });
    }
}

/// The app's window, for `project::make`. To be made by the thread that uses it.
pub struct Buttons { reader: IUIAutomation, id: WindowId, lent: RefCell<Option<Lent>>, /** What was found last, as looking through the whole window takes some 30 ms. */ known: RefCell<Vec<(Part, IUIAutomationElement)>>, page: RefCell<Option<IUIAutomationElement>>, window: IUIAutomationElement, app: &'static crate::TargetApp }
impl Buttons {
    pub fn new(window: WindowId, app: &'static crate::TargetApp) -> windows::core::Result<Buttons> {
        let reader = Uia::new()?.reader;
        Ok(Buttons { id: window, lent: RefCell::default(), known: RefCell::default(), page: RefCell::default(), window: unsafe { reader.ElementFromHandle(hwnd(window)) }?, reader, app })
    }
    fn all(&self, kind: UIA_CONTROLTYPE_ID) -> windows::core::Result<Vec<IUIAutomationElement>> {
        unsafe {
            let ask = self.reader.CreateCacheRequest()?;
            ask.AddProperty(UIA_NamePropertyId)?;
            let found = self.window.FindAllBuildCache(TreeScope_Descendants, &self.reader.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))?, &ask)?;
            (0..found.Length()?).map(|i| found.GetElement(i)).collect()
        }
    }
    /// Whether it is on the app's own page. One of an artifact that shows beside it can have any name.
    fn is_own(&self, e: &IUIAutomationElement) -> bool {
        let up = || unsafe {
            let (walker, mut at) = (self.reader.ControlViewWalker()?, e.clone());
            for _ in 0..200 {
                at = walker.GetParentElement(&at)?;
                if at.CurrentControlType()? == UIA_DocumentControlTypeId { return Ok(value(&at).and_then(|v| v.CurrentValue().ok()).is_some_and(|a| self.is_app(&a.to_string()))); }
            }
            Ok::<bool, Error>(false)
        };
        up().unwrap_or(false)
    }
    fn is_app(&self, address: &str) -> bool { address.starts_with("https://") && self.app.is_own(address) }
    /// The first one that can be used now. Another thing with the same name, such as a button that opens a list, cannot be pressed.
    fn find(&self, part: Part) -> Option<IUIAutomationElement> {
        // One that is gone from the page gives an error, or another name.
        let known = self.known.borrow().iter().find(|k| k.0 == part).map(|k| k.1.clone());
        if let Some(e) = known.filter(|e| unsafe { e.CurrentName().is_ok_and(|n| part.is_called(&n.to_string())) && e.CurrentIsEnabled().is_ok_and(|b| b.as_bool()) && e.CurrentBoundingRectangle().is_ok_and(|r| r.right > r.left) }) { return Some(e); }
        let e = self.search(part);
        let mut known = self.known.borrow_mut();
        known.retain(|k| k.0 != part);
        known.extend(e.clone().map(|e| (part, e)));
        e
    }
    fn search(&self, part: Part) -> Option<IUIAutomationElement> {
        let is_right = |e: &IUIAutomationElement| unsafe {
            e.CurrentIsEnabled().is_ok_and(|b| b.as_bool()) && if part.is_box() { value(e).is_some() } else { invoke(e).is_some() } && self.is_own(e)
        };
        // Boxes are few, and some have more words behind their name. Of buttons there can be hundreds, so the app looks for the name itself.
        if part.is_box() { return self.all(UIA_EditControlTypeId).ok()?.into_iter().find(|e| unsafe { e.CachedName() }.is_ok_and(|n| part.is_called(&n.to_string())) && is_right(e)); }
        part.names().iter().find_map(|name| unsafe {
            let r = &self.reader;
            let kind = r.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
            let found = self.window.FindAll(TreeScope_Descendants, &r.CreateAndCondition(&kind, &r.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(*name))).ok()?).ok()?).ok()?;
            (0..found.Length().ok()?).filter_map(|i| found.GetElement(i).ok()).find(is_right)
        })
    }
    /// Makes the file, and drops it on what `on` gives.
    fn drop_file(&self, name: &str, words: &str, on: impl Fn() -> Option<IUIAutomationElement>) -> bool {
        let folder = Lent(std::env::temp_dir().join("overlay-new-project"));
        let file = folder.0.join(name);
        if std::fs::create_dir_all(&folder.0).and_then(|_| std::fs::write(&file, words)).is_err() { return false; }
        self.lent.replace(Some(folder));
        let shows = || unsafe {
            let ask = self.reader.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)), PropertyConditionFlags(PropertyConditionFlags_IgnoreCase.0 | PropertyConditionFlags_MatchSubstring.0))?;
            self.window.FindFirst(TreeScope_Descendants, &ask)
        };
        let Some(at) = on().and_then(|e| unsafe { e.CurrentBoundingRectangle() }.ok()).map(|r| ((r.left + r.right) / 2, (r.top + r.bottom) / 2)) else { return false };
        crate::drag::file(&file, self.id, at) && (0..100).any(|_| shows().is_ok() || { self.pause(20); false })
    }
}
impl crate::chat::Chats for Buttons {
    fn boxes(&self) -> usize { self.all(UIA_EditControlTypeId).map_or(0, |all| all.iter().filter(|e| unsafe { e.CachedName() }.is_ok_and(|n| Part::Prompt.is_called(&n.to_string())) && self.is_own(e)).count()) }
    fn add_file(&self, name: &str, words: &str) -> bool { self.drop_file(name, words, || self.find(Part::Prompt)) }
}
fn value(e: &IUIAutomationElement) -> Option<IUIAutomationValuePattern> { unsafe { e.GetCurrentPatternAs(UIA_ValuePatternId) }.ok() }
fn invoke(e: &IUIAutomationElement) -> Option<IUIAutomationInvokePattern> { unsafe { e.GetCurrentPatternAs(UIA_InvokePatternId) }.ok() }

impl Hands for Buttons {
    fn path(&self) -> Option<String> {
        let read = |d: &IUIAutomationElement| {
            let address = unsafe { value(d)?.CurrentValue() }.ok()?.to_string();
            if !self.is_app(&address) { return None; }
            let path = &address[address[8..].find('/')? + 8..];
            Some(path[..path.find(['?', '#']).unwrap_or(path.len())].to_string())
        };
        if let Some(path) = self.page.borrow().as_ref().and_then(read) { return Some(path); }
        let (page, path) = self.all(UIA_DocumentControlTypeId).ok()?.into_iter().find_map(|d| read(&d).map(|p| (d, p)))?;
        self.page.replace(Some(page));
        Some(path)
    }
    fn is_titled(&self, name: &str) -> bool {
        unsafe { self.reader.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(format!("{name}, rename project")))).and_then(|c| self.window.FindFirst(TreeScope_Descendants, &c)) }.is_ok_and(|e| self.is_own(&e))
    }
    fn has(&self, part: Part) -> bool { self.find(part).is_some() }
    fn press(&self, part: Part) -> bool { self.find(part).and_then(|e| invoke(&e)).is_some_and(|p| unsafe { p.Invoke() }.is_ok()) }
    fn write(&self, part: Part, words: &str) -> bool { self.find(part).and_then(|e| value(&e)).is_some_and(|p| unsafe { p.SetValue(&BSTR::from(words)) }.is_ok()) }
    fn words(&self, part: Part) -> Option<String> { self.find(part).and_then(|e| value(&e)).and_then(|p| unsafe { p.CurrentValue() }.ok()).map(|b| b.to_string()) }
    fn attach(&self, name: &str, words: &str) -> bool {
        self.drop_file(name, words, || unsafe {
            let named = self.reader.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from("Add context"))).ok()?;
            self.window.FindFirst(TreeScope_Descendants, &named).ok().or_else(|| self.find(Part::Name))
        })
    }
    fn pause(&self, ms: u64) { std::thread::sleep(std::time::Duration::from_millis(ms)); }
}
