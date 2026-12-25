//! Drops a file on the app, as if it was dragged there from a folder: its form for a new project takes one in no other way, but for a window to choose it in.
//! Windows only drags for a mouse that is held down and moves. So the mouse goes to that place, is pressed on a tiny window of our own, moves, and goes back.
use crate::WindowId;
use std::{cell::Cell, ffi::c_void, mem::size_of, path::Path, rc::Rc, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, Arc}, thread::sleep, time::{Duration, Instant}};
use windows::{core::{implement, w, HRESULT, HSTRING}, Win32::{Foundation::*, System::{Com::IDataObject, LibraryLoader::GetModuleHandleW, Ole::*, SystemServices::MODIFIERKEYS_FLAGS},
    UI::{HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE}, Input::KeyboardAndMouse::*, Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName}, WindowsAndMessaging::*}}};

/// It lets go at the latest after this. The app says within some 50 ms that it takes the file.
const MOST: Duration = Duration::from_millis(1500);

/// Lets go as soon as the app says that it takes the file.
#[implement(IDropSource)]
struct Hand { is_taken: Rc<Cell<bool>>, start: Instant }
impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, is_escape: BOOL, _: MODIFIERKEYS_FLAGS) -> HRESULT {
        if is_escape.as_bool() || self.start.elapsed() > MOST { DRAGDROP_S_CANCEL } else if self.is_taken.get() { DRAGDROP_S_DROP } else { S_OK }
    }
    fn GiveFeedback(&self, effect: DROPEFFECT) -> HRESULT { self.is_taken.set(effect.0 & DROPEFFECT_COPY.0 != 0); DRAGDROP_S_USEDEFAULTCURSORS }
}

fn button(is_down: bool) {
    // For who has the buttons swapped, the other one is the main one.
    let kind = match (unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0, is_down) { (false, true) => MOUSEEVENTF_LEFTDOWN, (false, false) => MOUSEEVENTF_LEFTUP, (true, true) => MOUSEEVENTF_RIGHTDOWN, (true, false) => MOUSEEVENTF_RIGHTUP };
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: kind, ..Default::default() } } };
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32); }
}

/// The tiny window that the drag begins on. Hardly to be seen, and never in front for the keyboard.
struct Spot(HWND);
impl Spot {
    fn new(x: i32, y: i32) -> windows::core::Result<Spot> {
        unsafe extern "system" fn act(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { if m == WM_MOUSEACTIVATE { LRESULT(MA_NOACTIVATE as isize) } else { DefWindowProcW(h, m, w, l) } }
        unsafe {
            let app = GetModuleHandleW(None)?.into();
            // Fails the second time, as it is there already.
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(act), hInstance: app, lpszClassName: w!("OverlayDrag"), ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, w!("OverlayDrag"), None, WS_POPUP, x, y, 8, 8, None, None, app, None)?;
            let spot = Spot(h);
            SetLayeredWindowAttributes(h, COLORREF(0), 1, LWA_ALPHA)?;
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            Ok(spot)
        }
    }
    /// Until the press arrives.
    fn is_pressed(&self) -> bool {
        for _ in 0..300 {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() { if m.hwnd == self.0 && m.message == WM_LBUTTONDOWN { return true; } unsafe { DispatchMessageW(&m); } }
            sleep(Duration::from_millis(1));
        }
        false
    }
}
impl Drop for Spot { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.0); } } }

fn drop_it(path: &HSTRING, window: WindowId, (x, y): (i32, i32)) -> windows::core::Result<bool> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(path, None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        // Only when the app shows there, and the person is not pressing something.
        if GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) != HWND(window as *mut c_void) || [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) { return Ok(false); }
        let mut was = POINT::default();
        GetCursorPos(&mut was)?;
        let spot = Spot::new(x - 16, y - 4)?;
        SetCursorPos(x - 12, y)?;
        if GetAncestor(WindowFromPoint(POINT { x: x - 12, y }), GA_ROOT) != spot.0 { let _ = SetCursorPos(was.x, was.y); return Ok(false); }
        button(true);
        let is_over = Arc::new(AtomicBool::new(false));
        let mover = spot.is_pressed().then(|| { let is_over = is_over.clone(); std::thread::spawn(move || { let (mut n, start) = (0, Instant::now()); while !is_over.load(Relaxed) && start.elapsed() < MOST * 2 { n += 1; let _ = SetCursorPos(x + n % 2, y); sleep(Duration::from_millis(4)); } }) });
        let mut effect = DROPEFFECT_NONE;
        let mut is_dropped = false;
        if let Some(mover) = mover {
            let hand: IDropSource = Hand { is_taken: Rc::default(), start: Instant::now() }.into();
            is_dropped = DoDragDrop(&data, &hand, DROPEFFECT_COPY, &mut effect) == DRAGDROP_S_DROP && effect.0 & DROPEFFECT_COPY.0 != 0;
            is_over.store(true, Relaxed);
            let _ = mover.join();
        }
        // Let go on the tiny window too, so that the app sees no click.
        let _ = SetCursorPos(x - 12, y);
        button(false);
        for _ in 0..20 { if GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 { break; } sleep(Duration::from_millis(5)); }
        let _ = SetCursorPos(was.x, was.y);
        Ok(is_dropped)
    }
}

/// Drops it at this place of the screen, if this window shows there. Whether the app took it.
pub fn file(path: &Path, window: WindowId, at: (i32, i32)) -> bool {
    let path = HSTRING::from(path.as_os_str());
    let (tell, told) = mpsc::channel();
    // Dragging has to be done by a thread that has said so, which the one that asks may not be.
    std::thread::spawn(move || unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE);
        let is_dropped = OleInitialize(None).is_ok() && { let is_dropped = drop_it(&path, window, at).unwrap_or(false); OleUninitialize(); is_dropped };
        let _ = tell.send(is_dropped);
    });
    told.recv_timeout(MOST * 2).unwrap_or_else(|_| { button(false); false })
}
