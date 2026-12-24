//! Windows' own way to read a screen, UI Automation. Everything it gives is let go of when dropped.
use crate::{Ask, Fail, Kid, Kind, Place, Screen, WindowId};
use std::{cell::Cell, ffi::c_void, sync::OnceLock, time::Instant};
use windows::{core::{Error, BSTR, HRESULT}, Win32::{Foundation::{HWND, RECT}, Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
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
