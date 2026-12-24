# Look.cs in Rust

| Behaviour | State |
|---|---|
| `Span.Fit`, `FitSync`, `TakenAt` | Done |
| Whole look: solid kinds, 44 high bar, names down to 90, own three buttons left out, at most 400 holders | Done |
| Sidebar's line, and taken with the icons by `Watch` | Done |
| Only the app's own pages (claude.ai), not the built-in browser's | Done. A web address without a host counts as another site; in C# it counted as the app's |
| Messages that scroll under the title bar are left out | Done |
| Names without " - Claude" and such; the window first | Done. The window's name is what Windows keeps, the same one the title check uses |
| Small check, `CanCheck`, `LetGo` | Done. `LetGo` is also what dropping does |
| `Watch`: 1 s / 4 s, `Most`, `Pause`, two looks when asked, title check, no looks while the window moves | Done |
| Remembered icons per width | Done, now per app too |
| Given back at once: Windows' and the app's memory | Done. Also while the window is out of sight |
| `Bar.Seen`: last chat for 10 s while unreadable | Done as `Recent`, see below |
| `EdgeTest.cs`, Look part of `RamTest.cs`, looks per quiet time, small check and "icon that comes by itself" of `WindowTest.cs` | Done |
| Antigravity | Done from the measured places. Not tried on the real window |
| Linux (AT-SPI) | Not done: only the trait. Without the Windows part the crate builds and its tests pass, tried on Windows |

Different on purpose:
- A whole look asks for two levels at once: fewer questions to the app.
- The window's name is compared again after a look. If it changed, the look is not told; if it never holds, the look tells no chat.
- A look at a window that is no longer the target, or was closed meanwhile, tells no chat.
- Where a button names the chat, the small check compares the names too: another name can be just as wide.
- Two different "Conversation:" buttons in the title bar: no chat.
- `Recent` keeps the last chat only while the window has the same name, and counts 10 s from the first look that could not be read. C# counted from the last look that told something new. For Antigravity it keeps nothing, as its window's name does not tell the chat.

The same as in C#, and good to know: for Claude the names of panes ("Sidebar") follow the window's name. A chat the overlay has no record of, while another chat is called like a pane, would be taken for that one.
