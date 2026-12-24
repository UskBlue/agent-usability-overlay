# Setup on Linux: a design

Nothing of this is built. `System`, `install`, `uninstall`, `back` and `life` have no Windows code in them; they need a `linux.rs` and other `Places`.

| Windows | Linux |
|---|---|
| `%USERPROFILE%\UsageButton\app\ClaudeUsage.exe` | `~/.local/lib/claude-usability-overlay/app/claude-usage` (the name the net crate uses) and a link `~/.local/bin/claude-usability-overlay` |
| Settings beside the program | The same, in `app`. The net crate updates that folder, and it is the person's own |
| `UsageButton\mod` | `~/.local/lib/claude-usability-overlay/mod`, through the same `claude plugin` commands |
| Start menu link | `${XDG_DATA_HOME:-~/.local/share}/applications/claude-usability-overlay.desktop` |
| Windows task | `${XDG_CONFIG_HOME:-~/.config}/autostart/claude-usability-overlay.desktop` with `--wait` |
| Event log | Nothing like it that works everywhere. The helper looks at `/proc` every 5 seconds |
| Mutex `ClaudeUsageBar` | `File::try_lock` on `$XDG_RUNTIME_DIR/claude-usability-overlay.lock`; it goes when the program ends, also after a crash |
| `claude.exe` in the app's folders | `claude` in `PATH`, then `~/.local/bin/claude` |
| `%USERPROFILE%\.claude` | `~/.claude` |
| `overlay-setup.exe`, `Install.cmd` | `overlay-setup` and `install.sh`; no root |

## The two .desktop files

```ini
[Desktop Entry]
Type=Application
Name=Claude Usability Overlay
Comment=Your usage and buttons in the title bar of Claude and Antigravity
Exec="/home/me/.local/lib/claude-usability-overlay/app/claude-usage"
Icon=claude-usability-overlay
Terminal=false
Categories=Utility;
```

The one for autostart has `--wait Antigravity` behind `Exec`, and `NoDisplay=true` and `X-GNOME-Autostart-enabled=true`. In `Exec`, a path goes in double quotes, with `\`, `"`, `` ` `` and `$` escaped and `%` doubled.

## Steps of install

1. Check the files, the kind of PC and `claude`, with the same messages.
2. End the running overlay by its path in `/proc/<id>/exe` (after a rename that ends in ` (deleted)`): first SIGTERM, after 5 seconds SIGKILL.
3. Copy the mod, then the program: written beside it, mode 755, `fsync`, renamed. Linux lets a running program be replaced.
4. The `claude plugin` commands.
5. Both `.desktop` files; `update-desktop-database` when it is there.
6. Start it with `setsid` and no open files passed on. Still there after 3 seconds: done. Else the old one goes back.

There is no C# version to take over. Uninstall is the same list backwards, and save points stay.

## Not sure yet

- Whether an overlay can sit on another program's window at all under Wayland: that is for the platform crate. Under X11 it can.
- Which name the Claude app and Antigravity have in `/proc` on Linux: not looked at. Electron programs show many processes with one name, which is fine here.
- Flatpak and Snap: inside those, neither `/proc` of others nor `~/.claude` can be counted on.
