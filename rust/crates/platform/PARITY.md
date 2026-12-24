# What the C# version does, and whether it is here

Lines are from `ClaudeUsage.cs` unless named. "Tested" is by `cargo test -p overlay-platform`, on a desktop that is never shown.

| Behaviour | Here |
|---|---|
| Find the app's frontmost main window; one that is minimized or on another desktop only if there is no other (`FindClaude`) | Done, tested with one window |
| Claude Code's own program does not count (`IsOn`, `FindClaude`) | Done, tested |
| Real pixels on every monitor (`RealPixels`) | Done; no test with other scaling than 100% |
| Three windows that never take the keyboard and stay out of Alt+Tab (`Quiet`) | Done |
| Directly over the app, never over other apps (`Put`) | Done, tested |
| Follow moves and resizes; icons at the right go along (`TakenAt`) | Done, tested |
| Out of sight when minimized, hidden or on another desktop (`IsThere`) | Done, tested |
| Which part goes where; words go first; no room: out of sight (`Place`, `Fit`, `FitSync`) | Done, tested |
| Longer words for a moment don't push the buttons away; own buttons taken away: words come back | Done, tested |
| All of a part hidden by the person | Done, tested. A menu then hangs at the dots if the ui gives it that anchor |
| Snap bar (`Snap`, `SnapBar`): hidden on it, resize told from drag, screens above each other | Done; the recorded drag is tested, no real one |
| Buttons on top while a menu is open, back over the app 200 ms after (`Raise`, `Lower`) | Done, tested |
| Looks only when something changed, and every 4 s (`IsSettled`) | Done by events; again after 400 ms until still, then every 4 s |
| Hooks refused: tried again (`HearClaude`) | Done, not tested |
| Told of a click, name, focus or width, so that the title bar is looked at (`watch.Soon`) | Done as `LookSoon` |
| `Look`, `Watch`, UI Automation | In `overlay-titlebar` |
| Menu under its button, on its screen, follows, scroll height (`Fold.Place`) | Done, tested; the scrolling itself is the ui's |
| Keyboard 300 ms after a click, at once by key or from another menu (`TakeKeyboard`) | Done, tested by counting |
| Closes when it loses the keyboard or another app comes to the front | Done; the first is tested, the second needs a real desktop |
| Escape closes a menu | The ui does it, on `Key::Escape` |
| Quick clicks each count, slow ones are taken together (`Fold.Click`) | Done, tested |
| No menu while its button is out of sight | Done, tested |
| Shortcuts only while the app or a menu is in front; AltGr letters left alone; other keyboard language (`Keys`) | Done; taking a real key is not tested, as nothing is in front there |
| Names of shortcuts from the first version | Done, tested (`keys::chosen`) |
| Closes with the app, two looks 3 s apart, not before 20 s (`leave`) | Done as `AppEnded`, tested. Windows tells when the program ends |
| Holds up a log off while files are written | Done, tested |
| Clipboard | Done, tested on a clipboard of its own |
| Tooltips | A window for them; when they show is the ui's |
| Dark or light, motion on or off | Done, asked anew each time |
| One overlay at a time, `last-error.txt`, timers for reading, `--with`, `--try` | For the `app` crate. `--with` is `Target::program` |
| Linux | Not done: LINUX.md |

## Measured

Release build, on a desktop that is never shown, with this crate alone (no title bar reading, no drawing):

- Idle for 25 s: 0.0075% of one core, awake 0.3 times a second.
- Dragged at 100 moves a second: 5.4% of one core; resized: 3.8%. Nearly all of it is Windows moving the three windows.
- 1.5 MB of private memory, 2.3 MB after all menus were open.
- The right part is 0.2 to 1 px off on average while the window moves or changes its size.
