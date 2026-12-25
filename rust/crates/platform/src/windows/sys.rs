//! Small questions to Windows.
use crate::{api::*, target::Target};
use overlay_model::Trouble;
use std::{thread::sleep, time::Duration};
use ::windows::{core::{w, PCWSTR, PWSTR}, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{DataExchange::*, Diagnostics::ToolHelp::*, Memory::*, Registry::*, SystemInformation::GetTickCount, Threading::*}, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

pub fn ticks() -> u32 { unsafe { GetTickCount() } }
pub fn none() -> HWND { HWND(std::ptr::null_mut()) }
pub fn rect(r: RECT) -> Rect { Rect::new(r.left, r.top, r.right, r.bottom) }
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Where a window can be seen to be, without the invisible border.
pub fn frame(h: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, 16) }.ok().map(|_| rect(r))
}
pub fn window_rect(h: HWND) -> Rect { let mut r = RECT::default(); unsafe { _ = GetWindowRect(h, &mut r); } rect(r) }
pub fn is_cloaked(h: HWND) -> bool { let mut v = 0i32; unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4).is_ok() && v != 0 } }
/// Whether a window can be seen: open, not minimized, and on this desktop.
pub fn is_there(h: HWND) -> bool { let is_open = unsafe { !h.is_invalid() && IsWindow(h).as_bool() && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }; is_open && !is_cloaked(h) }
pub fn is_topmost(h: HWND) -> bool { unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 } }
/// The window directly above, or none.
pub fn above(h: HWND) -> HWND { unsafe { GetWindow(h, GW_HWNDPREV) }.unwrap_or(none()) }
pub fn thread_and_pid(h: HWND) -> (u32, u32) { let mut pid = 0; let t = unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) }; (t, pid) }
pub fn dpi(h: HWND) -> u32 { match unsafe { GetDpiForWindow(h) } { 0 => 96, d => d } }

/// A handle that is closed when it is no longer needed.
pub struct Owned(pub HANDLE);
impl Drop for Owned { fn drop(&mut self) { unsafe { _ = CloseHandle(self.0); } } }
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}

pub fn open(pid: u32, and: PROCESS_ACCESS_RIGHTS) -> Option<Owned> { unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | and, false, pid) }.ok().map(Owned) }
pub fn path_of(p: &Owned) -> String {
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    if unsafe { QueryFullProcessImageNameW(p.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n) }.is_err() { return String::new(); }
    String::from_utf16_lossy(&buf[..n as usize])
}
fn is_app(target: &Target, pid: u32) -> bool { open(pid, PROCESS_ACCESS_RIGHTS(0)).is_some_and(|p| target.is(&path_of(&p))) }

/// The frontmost main window of the app, or none.
pub fn find(target: &Target) -> HWND {
    struct Search<'a> { target: &'a Target, found: HWND }
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> BOOL {
        let s = &mut *(p.0 as *mut Search);
        if !IsWindowVisible(h).as_bool() || GetWindowLongW(h, GWL_STYLE) as u32 & WS_MINIMIZEBOX.0 == 0 { return true.into(); }
        let mut name = [0u16; 128];
        let n = GetClassNameW(h, &mut name) as usize;
        if String::from_utf16_lossy(&name[..n]) != s.target.window_class || !is_app(s.target, thread_and_pid(h).1) { return true.into(); }
        // One that is minimized or on another desktop only counts if there is no other.
        let is_away = IsIconic(h).as_bool() || is_cloaked(h);
        if !is_away || s.found.is_invalid() { s.found = h; }
        is_away.into()
    }
    let mut s = Search { target, found: none() };
    unsafe { _ = EnumWindows(Some(each), LPARAM(&mut s as *mut _ as isize)); }
    s.found
}

/// The app's program, also without a window. Going through all programs takes long: only for when the one that was seen has ended.
pub fn find_program(target: &Target) -> Option<Owned> {
    unsafe {
        let all = Owned(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all.0, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(&target.program) {
                if let Some(p) = open(e.th32ProcessID, PROCESS_SYNCHRONIZE) { if target.is(&path_of(&p)) { return Some(p); } }
            }
            more = Process32NextW(all.0, &mut e).is_ok();
        }
        None
    }
}

/// The whole screen a place is on, and the part without the taskbar.
pub fn screen(monitor: HMONITOR) -> Option<(Rect, Rect)> {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut m) }.as_bool().then(|| (rect(m.rcMonitor), rect(m.rcWork)))
}
pub fn screen_of(h: HWND) -> Option<(Rect, Rect)> { screen(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }) }
pub fn pointer() -> Option<POINT> { let mut p = POINT::default(); unsafe { GetCursorPos(&mut p) }.ok().map(|_| p) }

/// Whether the person is moving or resizing the window.
pub fn is_moving(h: HWND) -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(thread_and_pid(h).0, &mut g) }.is_ok() && g.flags.0 & GUI_INMOVESIZE.0 != 0
}
/// Windows has the snap bar's window open during every drag, so this alone says nothing. It is never there if the bar is turned off.
pub fn is_snap_bar_shown() -> bool {
    let mut h = none();
    while let Ok(next) = unsafe { FindWindowExW(none(), h, w!("XamlExplorerHostIslandWindow"), PCWSTR::null()) } {
        if next.is_invalid() { return false; }
        h = next;
        if unsafe { IsWindowVisible(h).as_bool() } && !is_cloaked(h) { return true; }
    }
    false
}

/// Shows a picture in a layered window, and puts it in its place with it, in one go.
pub fn paint(h: HWND, picture: &Pixels, at: Option<(i32, i32)>) -> bool {
    let Size { w, h: high } = picture.size;
    if picture.is_empty() || picture.data.len() != w as usize * high as usize * 4 { return false; }
    unsafe {
        let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -high, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let Ok(map) = CreateDIBSection(HDC::default(), &info, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0) else { return false };
        std::ptr::copy_nonoverlapping(picture.data.as_ptr(), bits as *mut u8, picture.data.len());
        let dc = CreateCompatibleDC(HDC::default());
        let was = SelectObject(dc, map);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let (place, size, from) = (at.map(|(x, y)| POINT { x, y }), SIZE { cx: w, cy: high }, POINT::default());
        let ok = UpdateLayeredWindow(h, HDC::default(), place.as_ref().map(|p| p as *const _), Some(&size), dc, Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
        SelectObject(dc, was);
        _ = DeleteDC(dc);
        _ = DeleteObject(map);
        ok
    }
}

/// Only to another place. This way it costs a third less than `SetWindowPos`, which counts in a drag.
pub fn shift(h: HWND, x: i32, y: i32) { unsafe { _ = UpdateLayeredWindow(h, None, Some(&POINT { x, y }), None, None, None, COLORREF(0), None, UPDATE_LAYERED_WINDOW_FLAGS(0)); } }

pub fn front_layout() -> HKL { unsafe { GetKeyboardLayout(thread_and_pid(GetForegroundWindow()).0) } }
/// Whether there is another keyboard language to change to.
pub fn has_layouts() -> bool { unsafe { GetKeyboardLayoutList(None) > 1 } }
pub fn code(key: Key) -> u32 { match key { Key::Letter(c) => c as u32, Key::Digit(d) => 0x30 + d as u32, Key::F(n) => 0x6F + n as u32, _ => 0 } }
/// Windows sends AltGr as Ctrl+Alt, so such a key would be taken away from someone who is writing.
pub fn is_typing(held: Held, key: u32, layout: HKL) -> bool {
    if !held.ctrl || !held.alt { return false; }
    let mut down = [0u8; 256];
    down[0x11] = 0x80; down[0x12] = 0x80;
    if held.shift { down[0x10] = 0x80; }
    unsafe { ToUnicodeEx(key, 0, &down, &mut [0u16; 8], 4, layout) != 0 } // 4: leaves a half-typed accent as it is.
}

/// Another program may hold the clipboard for a moment.
fn clipboard<T>(owner: HWND, act: impl FnOnce() -> Option<T>) -> Option<T> {
    for i in 0..10 {
        if unsafe { OpenClipboard(owner) }.is_ok() { let got = act(); unsafe { _ = CloseClipboard(); } return got; }
        if i < 9 { sleep(Duration::from_millis(20)); }
    }
    None
}
const UNICODE_TEXT: u32 = 13;
pub fn copy(owner: HWND, text: &str) -> Result<(), Trouble> {
    let text = wide(&text.replace('\0', ""));
    clipboard(owner, || unsafe {
        EmptyClipboard().ok()?;
        let m = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2).ok()?;
        let to = GlobalLock(m) as *mut u16;
        if !to.is_null() { std::ptr::copy_nonoverlapping(text.as_ptr(), to, text.len()); _ = GlobalUnlock(m); }
        if to.is_null() || SetClipboardData(UNICODE_TEXT, HANDLE(m.0)).is_err() { _ = GlobalFree(m); return None; }
        Some(())
    }).ok_or_else(|| Trouble::new("The clipboard is in use by another program"))
}
pub fn paste(owner: HWND) -> Option<String> {
    clipboard(owner, || unsafe {
        let m = HGLOBAL(GetClipboardData(UNICODE_TEXT).ok()?.0);
        let from = GlobalLock(m) as *const u16;
        if from.is_null() { return None; }
        let all = std::slice::from_raw_parts(from, GlobalSize(m) / 2);
        let text = String::from_utf16_lossy(&all[..all.iter().position(|c| *c == 0).unwrap_or(all.len())]);
        _ = GlobalUnlock(m);
        Some(text)
    })
}

pub fn watch_copies(h: HWND, is_on: bool) -> bool { unsafe { if is_on { AddClipboardFormatListener(h) } else { RemoveClipboardFormatListener(h) }.is_ok() } }
pub fn peek(owner: HWND, start: &str, most: usize) -> Option<String> {
    let start: Vec<u16> = start.encode_utf16().collect();
    unsafe {
        if IsClipboardFormatAvailable(UNICODE_TEXT).is_err() { return None; }
        // Programs that keep a history leave these alone, and so does this.
        for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] {
            let format = RegisterClipboardFormatW(name);
            if format != 0 && IsClipboardFormatAvailable(format).is_ok() { return None; }
        }
    }
    clipboard(owner, || unsafe {
        let m = HGLOBAL(GetClipboardData(UNICODE_TEXT).ok()?.0);
        let size = GlobalSize(m) / 2;
        if size < start.len() { return None; }
        let from = GlobalLock(m) as *const u16;
        if from.is_null() { return None; }
        let text = (std::slice::from_raw_parts(from, start.len()) == start.as_slice()).then(|| std::slice::from_raw_parts(from, size)).and_then(|all| {
            let end = all.iter().take(most + 1).position(|c| *c == 0).unwrap_or(all.len());
            (end <= most).then(|| String::from_utf16_lossy(&all[..end]))
        });
        _ = GlobalUnlock(m);
        text
    })
}

pub fn is_dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut _ as _), Some(&mut size)) }.is_ok();
    ok && light == 0
}
pub fn can_move() -> bool {
    let mut on = BOOL(1);
    unsafe { _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    on.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_of_altgr() {
        let held = Held { ctrl: true, alt: true, shift: false };
        // Without another layout installed there is only this one to ask; F keys never type.
        let layout = unsafe { GetKeyboardLayout(0) };
        assert!(!is_typing(held, code(Key::F(5)), layout) && !is_typing(Held { alt: false, ..held }, code(Key::Letter('S')), layout));
        assert_eq!([code(Key::Letter('G')), code(Key::Digit(1)), code(Key::F(1)), code(Key::F(12))], [0x47, 0x31, 0x70, 0x7B]);
    }
    #[test]
    fn own_program() {
        let me = std::env::current_exe().unwrap();
        let t = Target { program: me.file_name().unwrap().to_string_lossy().into(), not_in: vec![], ..Target::claude() };
        assert!(find_program(&t).is_some());
        assert!(find_program(&Target { program: "no such program.exe".into(), ..t }).is_none());
    }
}
