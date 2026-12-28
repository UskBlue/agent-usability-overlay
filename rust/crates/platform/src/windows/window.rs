//! The overlay's own windows. Windows calls `on_message` and `on_change` in the middle of other things, so these only write down what
//! happened; the loop does the rest.
use super::sys;
use crate::api::*;
use std::{cell::{Cell, RefCell}, collections::VecDeque};
use ::windows::{core::w, Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

#[derive(Debug, Clone, PartialEq)]
pub enum Raw { Mouse(isize, Mouse), Key(isize, Key, Held), Text(isize, String), Active(isize, bool), Close(isize), Shortcut(usize), Copied, End }

/// What changed around the overlay, as bits.
pub mod change { pub const FRONT: u32 = 1; pub const MOVED: u32 = 2; pub const LOOK: u32 = 4; pub const CHECK: u32 = 8; }

#[derive(Default)]
pub struct Inbox { pub raw: RefCell<VecDeque<Raw>>, pub changes: Cell<u32>, pub app: Cell<isize>, pub is_held: Cell<bool>, pub cursor: Cell<Cursor>, half: Cell<u16>, /** The left button is held on a part. */ holds: Cell<bool>, over: Cell<(isize, i32, i32)> }
const WM_MOUSELEAVE: u32 = 0x02A3;
thread_local! { pub static INBOX: Inbox = Inbox::default(); }

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Part = 1, Menu = 2, Tip = 3 }

pub fn create(kind: Kind, title: &str) -> ::windows::core::Result<HWND> {
    unsafe {
        let me = GetModuleHandleW(None)?.into();
        // Another run in this program has made it already: that error says nothing.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: me, lpszClassName: w!("OverlayWindow"), ..Default::default() });
        // Never takes the keyboard, and stays out of Alt+Tab. A menu may take it.
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | match kind { Kind::Part => WS_EX_NOACTIVATE, Kind::Menu => WS_EX_TOPMOST, Kind::Tip => WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT };
        let title = sys::wide(title);
        let h = CreateWindowExW(ex, w!("OverlayWindow"), ::windows::core::PCWSTR(title.as_ptr()), WS_POPUP, -4000, -4000, 1, 1, None, None, me, None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, kind as isize);
        Ok(h)
    }
}

/// Windows tells this of other programs: who is in front, and what happens to the app's window.
pub unsafe extern "system" fn on_change(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    use change::*;
    INBOX.with(|i| {
        let is_app = h.0 as isize == i.app.get();
        let what = match event {
            EVENT_OBJECT_FOCUS => LOOK, // Something else in the app has the keyboard.
            // The app raised one of its windows by itself, perhaps over the parts: told of the desktop, which holds them all.
            EVENT_OBJECT_REORDER if h == GetDesktopWindow() => MOVED,
            _ if object != 0 => 0,
            EVENT_SYSTEM_FOREGROUND => FRONT | LOOK,
            EVENT_SYSTEM_CAPTUREEND => LOOK, // A click in the app ended.
            EVENT_OBJECT_NAMECHANGE if is_app => LOOK, // As when another chat is opened.
            EVENT_OBJECT_LOCATIONCHANGE if is_app => MOVED,
            // A drag starts, and ends. Heard at the start, it is told from a resize before the pointer gets ahead of the window.
            EVENT_SYSTEM_MOVESIZESTART | EVENT_SYSTEM_MOVESIZEEND if is_app => MOVED,
            EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => CHECK,
            EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED | EVENT_OBJECT_HIDE if is_app => CHECK,
            _ => 0,
        };
        i.changes.set(i.changes.get() | what);
    });
}

/// Windows then tells once that the pointer has left, or at once if it is elsewhere already.
unsafe fn tell_leave(h: HWND) { _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
fn held() -> Held { let is = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0; Held { ctrl: is(VK_CONTROL), alt: is(VK_MENU), shift: is(VK_SHIFT) } }
fn key(code: u32) -> Option<Key> {
    Some(match VIRTUAL_KEY(code as u16) {
        VK_ESCAPE => Key::Escape, VK_RETURN => Key::Enter, VK_TAB => Key::Tab, VK_BACK => Key::Backspace, VK_DELETE => Key::Delete, VK_LEFT => Key::Left, VK_RIGHT => Key::Right,
        VK_UP => Key::Up, VK_DOWN => Key::Down, VK_HOME => Key::Home, VK_END => Key::End, VK_PRIOR => Key::PageUp, VK_NEXT => Key::PageDown,
        VIRTUAL_KEY(c @ 0x41..=0x5A) => Key::Letter(c as u8 as char), VIRTUAL_KEY(c @ 0x30..=0x39) => Key::Digit(c as u8 - 0x30), VIRTUAL_KEY(c @ 0x70..=0x7B) => Key::F(c as u8 - 0x6F),
        _ => return None,
    })
}

unsafe extern "system" fn on_message(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let id = h.0 as isize;
    let kind = GetWindowLongPtrW(h, GWLP_USERDATA);
    let is_menu = kind == Kind::Menu as isize;
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    let at = GetMessageTime() as u32;
    let button = match message { WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK => Button::Left, WM_RBUTTONDOWN | WM_RBUTTONUP => Button::Right, _ => Button::Middle };
    INBOX.with(|i| {
        let put = |raw| i.raw.borrow_mut().push_back(raw);
        match message {
            WM_MOUSEMOVE => {
                // Windows tells of moves that are none, as when a window changes under the pointer.
                if i.over.replace((id, x, y)) == (id, x, y) { return LRESULT(0); }
                tell_leave(h);
                let mut all = i.raw.borrow_mut();
                let now = Raw::Mouse(id, Mouse::Move { x, y });
                if matches!(all.back(), Some(Raw::Mouse(last, Mouse::Move { .. })) if *last == id) { all.pop_back(); }
                all.push_back(now);
            }
            WM_MOUSELEAVE if GetCapture() == h => {} // A button is held: it is told once that is let go.
            WM_MOUSELEAVE => { i.over.set((0, 0, 0)); put(Raw::Mouse(id, Mouse::Leave)); }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => { if is_menu { SetCapture(h); } else if message == WM_LBUTTONDOWN { SetCapture(h); i.holds.set(true); } put(Raw::Mouse(id, Mouse::Down { x, y, button, at })); }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => { put(Raw::Mouse(id, Mouse::Up { x, y, button, at })); if is_menu || message == WM_LBUTTONUP && i.holds.take() { _ = ReleaseCapture(); tell_leave(h); } }
            // Something else took the mouse, or the part went out of sight: the button is not told to be let go then.
            WM_CAPTURECHANGED => if !is_menu && i.holds.take() { i.over.set((0, 0, 0)); put(Raw::Mouse(id, Mouse::Leave)); },
            WM_MOUSEWHEEL => {
                let r = sys::window_rect(h);
                put(Raw::Mouse(id, Mouse::Wheel { x: x - r.l, y: y - r.t, notches: (w.0 >> 16) as i16 as f64 / 120.0 }));
            }
            WM_MOUSEACTIVATE if !is_menu => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR if l.0 & 0xFFFF == HTCLIENT as isize => {
                let name = match i.cursor.get() { Cursor::Arrow => IDC_ARROW, Cursor::Hand => IDC_HAND, Cursor::Text => IDC_IBEAM };
                if let Ok(c) = LoadCursorW(None, name) { SetCursor(c); }
                return LRESULT(1);
            }
            WM_ACTIVATE => { put(Raw::Active(id, w.0 & 0xFFFF != 0)); return DefWindowProcW(h, message, w, l); }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let held = held();
                if held.alt && w.0 == VK_F4.0 as usize { return DefWindowProcW(h, message, w, l); }
                // A letter alone comes as text.
                match key(w.0 as u32) { Some(k) if !matches!(k, Key::Letter(_) | Key::Digit(_)) || held.ctrl || held.alt => put(Raw::Key(id, k, held)), _ => {} }
            }
            WM_SYSCHAR => {} // Else Windows beeps.
            WM_CHAR => {
                // A sign beyond the first 65536 comes in two halves.
                let c = w.0 as u16;
                let units = if (0xD800..0xDC00).contains(&c) { i.half.set(c); return LRESULT(0); } else if (0xDC00..0xE000).contains(&c) { vec![i.half.take(), c] } else { vec![c] };
                let text = String::from_utf16_lossy(&units);
                if !text.chars().any(char::is_control) { put(Raw::Text(id, text)); }
            }
            WM_HOTKEY => if w.0 >= 1 { put(Raw::Shortcut(w.0 - 1)); },
            WM_CLIPBOARDUPDATE => put(Raw::Copied),
            WM_CLOSE => put(Raw::Close(id)), // Never by itself: a part that is gone would not come back.
            WM_QUERYENDSESSION => return LRESULT(!i.is_held.get() as isize),
            WM_ENDSESSION => if w.0 != 0 { put(Raw::End); },
            WM_DPICHANGED => {} // The app's own scaling counts, and the ui draws anew for it.
            _ => return DefWindowProcW(h, message, w, l),
        }
        LRESULT(0)
    })
}
