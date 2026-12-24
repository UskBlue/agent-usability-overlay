# The overlay on Linux

`src/linux.rs` is only a stub that says so. It must offer the same `run` and `Desk`. `place.rs`, `keys.rs` and `target.rs` are used as they are. From memory of these systems; nothing here was tried.

**X11 first** (`x11rb`, pure Rust; also under Wayland if the app itself runs in XWayland):

- Find: `_NET_CLIENT_LIST_STACKING`, then `WM_CLASS` or `_NET_WM_PID` and `/proc/<pid>/exe`. A `Target` needs a class name per system.
- Follow: `ConfigureNotify`, `PropertyNotify` (`_NET_WM_STATE` for minimized, `_NET_WM_DESKTOP`, `WM_NAME`, `_NET_ACTIVE_WINDOW` on the root). `_GTK_FRAME_EXTENTS` for the invisible border. These events miss little, so the slow check may stay at 4 s.
- Windows: override-redirect, 32-bit visual for per-pixel alpha (needs a compositor), put just above the app's frame with `ConfigureWindow` sibling. Alpha 0 does not let clicks through by itself: set an input shape (XFixes).
- Menus: focus with `SetInputFocus`; a click elsewhere closes them. Input methods need XIM or IBus; the clipboard needs a window that answers `SelectionRequest`.
- Shortcuts: `XGrabKey` while the app is in front. AltGr is a modifier of its own there, so nothing has to be left alone.
- No snap bar to hide for. Scaling: `Xft.dpi`, or RandR per screen.

**The title bar** is up to `overlay-titlebar`: AT-SPI over D-Bus (`atspi`, `zbus`). Chromium and Electron only fill it when accessibility is on (`org.a11y.Status.IsEnabled`), or with `--force-renderer-accessibility`.

**Wayland** lets no program see or place itself beside another's window. It takes a GNOME Shell extension or a KWin script that tells the place, plus layer-shell (`zwlr_layer_shell_v1`; KDE and wlroots, not GNOME) to show the parts. Shortcuts go through the GlobalShortcuts portal. Do this last.
