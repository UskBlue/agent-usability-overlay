//! The window in which the person ticks their AI apps, made of Windows' own parts, so the keyboard and screen readers work in it.
use crate::choose::{Ai, Row};
use std::cell::RefCell;
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{CreateFontW, DeleteObject, GetStockObject, SetBkMode, SetTextColor, HBRUSH, HDC, HFONT, TRANSPARENT, WHITE_BRUSH},
    System::{ApplicationInstallationAndServicing::{ActivateActCtx, CreateActCtxW, DeactivateActCtx, ReleaseActCtx, ACTCTXW}, LibraryLoader::GetModuleHandleW, SystemInformation::GetSystemDirectoryW},
    UI::{
        Controls::{CheckDlgButton, IsDlgButtonChecked, BST_CHECKED},
        HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE},
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        WindowsAndMessaging::*,
    },
};

pub const CLASS: PCWSTR = w!("OverlaySetupApps");
/// The first tick box; the next apps follow it.
pub const FIRST: i32 = 100;
const WIDE: i32 = 480;
/// ACTCTX_FLAG_RESOURCE_NAME_VALID and ACTCTX_FLAG_ASSEMBLY_DIRECTORY_VALID, which the windows crate leaves out.
const HAS_NAME: u32 = 8;
const HAS_FOLDER: u32 = 4;

#[derive(Default)]
struct Now { rows: Vec<Row>, chosen: Option<Vec<Ai>> }
thread_local! { static NOW: RefCell<Now> = RefCell::default(); }

/// The look of Windows' own newer buttons, which a program gets only when it asks. Shell32 has the words to ask it with.
struct Look(Option<(windows::Win32::Foundation::HANDLE, usize)>);
impl Look {
    fn new() -> Look {
        let mut folder = [0u16; 260];
        let n = unsafe { GetSystemDirectoryW(Some(&mut folder)) } as usize;
        let folder = HSTRING::from_wide(&folder[..n.min(260)]).unwrap_or_default();
        let how = ACTCTXW { cbSize: size_of::<ACTCTXW>() as u32, dwFlags: HAS_NAME | HAS_FOLDER, lpSource: w!("shell32.dll"),
            lpAssemblyDirectory: PCWSTR(folder.as_ptr()), lpResourceName: PCWSTR(124 as *const u16), ..Default::default() };
        let mut key = 0;
        Look(unsafe { CreateActCtxW(&how).ok().and_then(|h| match ActivateActCtx(h, &mut key) { Ok(()) => Some((h, key)), Err(_) => { ReleaseActCtx(h); None } }) })
    }
}
impl Drop for Look { fn drop(&mut self) { if let Some((h, key)) = self.0 { unsafe { let _ = DeactivateActCtx(0, key); ReleaseActCtx(h); } } } }

struct Font(HFONT);
impl Font {
    fn new(size: i32, weight: i32) -> Font { Font(unsafe { CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI")) }) }
}
impl Drop for Font { fn drop(&mut self) { unsafe { let _ = DeleteObject(self.0); } } }

/// The apps that are ticked now.
fn ticked(window: HWND) -> Vec<Ai> {
    NOW.with_borrow(|n| n.rows.iter().enumerate().filter(|(i, r)| r.can && unsafe { IsDlgButtonChecked(window, FIRST + *i as i32) } == BST_CHECKED.0).map(|(_, r)| r.ai).collect())
}

extern "system" fn on(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_COMMAND => {
                let id = (w.0 & 0xFFFF) as i32;
                if id == IDOK.0 {
                    let all = ticked(window);
                    if !all.is_empty() { NOW.with_borrow_mut(|n| n.chosen = Some(all)); let _ = DestroyWindow(window); }
                } else if id == IDCANCEL.0 { let _ = DestroyWindow(window); }
                else if id >= FIRST { if let Ok(b) = GetDlgItem(window, IDOK.0) { let _ = EnableWindow(b, !ticked(window).is_empty()); } }
                LRESULT(0)
            }
            WM_CTLCOLORSTATIC => {
                let dc = HDC(w.0 as *mut _);
                SetBkMode(dc, TRANSPARENT);
                // The words below each app are a little lighter.
                if GetDlgCtrlID(HWND(l.0 as *mut _)) == -2 { SetTextColor(dc, COLORREF(0x5A5A5A)); } else { SetTextColor(dc, COLORREF(0x1A1A1A)); }
                LRESULT(GetStockObject(WHITE_BRUSH).0 as isize)
            }
            WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}

/// Shows the window and waits. Some: these apps, at least one. None: the person closed it. An error: it could not be shown.
pub fn pick(rows: Vec<Row>) -> Result<Option<Vec<Ai>>> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let _look = Look::new();
        let dpi = GetDpiForSystem().max(96);
        let px = |n: i32| n * dpi as i32 / 96;
        let (title, strong, plain) = (Font::new(px(20), 600), Font::new(px(15), 600), Font::new(px(13), 400));
        let me = GetModuleHandleW(None)?;
        let class = WNDCLASSW { lpfnWndProc: Some(on), hInstance: me.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0), hIcon: LoadIconW(None, IDI_APPLICATION)?, ..Default::default() };
        RegisterClassW(&class); // Fails when it is there already, which is fine.

        let high = 96 + 64 * rows.len() as i32 + 72;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT { left: 0, top: 0, right: px(WIDE), bottom: px(high) };
        AdjustWindowRectExForDpi(&mut r, style, false, WINDOW_EX_STYLE(0), dpi)?;
        let (wide, high_all) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - wide) / 2, (GetSystemMetrics(SM_CYSCREEN) - high_all) / 2);
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, &HSTRING::from(overlay_model::NAME), style, x.max(0), y.max(0), wide, high_all, None, None, me, None)?;

        let part = |class: PCWSTR, words: &str, style: u32, [x, y, w, h]: [i32; 4], id: i32, font: &Font| -> Result<HWND> {
            let made = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(words), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style), px(x), px(y), px(w), px(h), window, HMENU(id as isize as *mut _), me, None)?;
            SendMessageW(made, WM_SETFONT, WPARAM(font.0 .0 as usize), LPARAM(1));
            Ok(made)
        };
        let build = || -> Result<()> {
            part(w!("STATIC"), "Which AI apps do you use?", 0, [24, 20, WIDE - 48, 30], -1, &title)?;
            part(w!("STATIC"), "The overlay is set up for the ones you tick.", 0, [24, 54, WIDE - 48, 22], -2, &plain)?;
            let mut first = None;
            for (i, row) in rows.iter().enumerate() {
                let (y, id) = (92 + 64 * i as i32, FIRST + i as i32);
                let tick = part(w!("BUTTON"), row.ai.name(), WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, [24, y, WIDE - 48, 24], id, &strong)?;
                if row.is_on && row.can { CheckDlgButton(window, id, BST_CHECKED)?; }
                if row.can { first = first.or(Some(tick)); } else { let _ = EnableWindow(tick, false); }
                part(w!("STATIC"), row.words, 0, [44, y + 25, WIDE - 68, 34], -2, &plain)?;
            }
            let y = high - 52;
            let install = part(w!("BUTTON"), "Install", WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, [WIDE - 24 - 100 - 8 - 100, y, 100, 32], IDOK.0, &plain)?;
            let cancel = part(w!("BUTTON"), "Cancel", WS_TABSTOP.0, [WIDE - 24 - 100, y, 100, 32], IDCANCEL.0, &plain)?;
            let can = rows.iter().any(|r| r.can && r.is_on);
            let _ = EnableWindow(install, can);
            let _ = ShowWindow(window, SW_SHOW);
            let _ = SetForegroundWindow(window);
            let _ = SetFocus(if can { install } else { first.unwrap_or(cancel) });
            Ok(())
        };
        NOW.set(Now { rows: rows.clone(), chosen: None });
        let built = build();
        if built.is_err() { let _ = DestroyWindow(window); }
        // Also after a failed one, so its end is not left for a next window.
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(window, &m).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        }
        built.map(|()| NOW.take().chosen)
    }
}
