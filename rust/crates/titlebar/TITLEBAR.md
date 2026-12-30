# overlay-titlebar

Where an app's own icons are in its title bar, and which chat is on screen.

```rust
let watch = Watch::start(|| Uia::new().ok(), move |look| post_to_ui(look))?;   // both run on the thread that looks
watch.set_target(Some(Target { window: hwnd as isize, app: TargetApp::of(App::Claude) })); // None while it cannot be seen
watch.soon();                                                                   // something may have changed
```

| Item | For |
|---|---|
| `Span { l, r }`, `Span::fit`, `Span::fit_sync` | Pixels from the window's left edge, and finding a free place |
| `Look` | One look: `taken`, `line`, `wide`, `names`, `project`, `is_read`, `title`, `window`. `taken_at(wide)` for another width |
| `Look::chat_names()` | What `Snapshot::show` takes: None = could not be read, empty = no chat |
| `Recent` | `take(look, now)` for each look, then `names(app, title_now, now)`. **Use this, not `look.names`, for the chat that prompts go to** |
| `look_now(&screen, target)` | A whole look at this moment, for just before a prompt is sent. None if it is not sure. Takes some 50 to 100 ms: not on the drawing thread. Needs a `Uia` made on the same thread |
| `Watch` | The thread. `set_target`, `soon`, `looks`. Ends when dropped |
| `TargetApp`, `CLAUDE`, `ANTIGRAVITY`, `NameFrom` | An app as data: class, program, heights, what its three window buttons take (`caption`), where the overlay may begin (`from`, `sync_from`), where the chat's name is. Lengths at 96 dpi |
| `look`, `Seen`, `Rounds`, `Next`, `most`, `pause` | The parts of `Watch`, for tests |
| `project::make`, `Buttons` | Makes a new project in the Claude app: fills in its own form and presses its buttons, by the names in `Part::names`. When the app calls them something else, or the person goes elsewhere, it stops and tells how far it got (`Made`). Takes some 2 seconds: on a thread of its own. The file is dropped with the mouse (`drag.rs`), as the form takes one in no other way; not in a window that something covers |
| `chat::ask` | Sends words, or over `MOST_TYPED` a file that is dropped with the mouse and a line about it, to the main chat of the project on screen: only in an empty box, only with one chat on screen, and it takes its line out again when it can't be sent (`Asked`) |
| `Screen` | What a system must tell. `Uia` is that for Windows; Linux needs one with AT-SPI |

The `Bar` uses `to = wide - px(caption + 6)`, `from = px(from)` and Sync from `px(sync_from)`, in place of the fixed 138, 300 and 286.

Call `soon()` when the window's name changes (0x800C), another window comes to the front (0x0003), a click in the app ends (0x0009), the keyboard goes elsewhere in it (0x8005), or its width is another.

`Uia::new()` sets its thread to real pixels. The program itself should be per-monitor aware too (manifest).

Tests: `cargo test -p overlay-titlebar`. `tests/hidden.rs` shows its pretend windows on a desktop of its own that nobody sees.
`cargo run -p overlay-titlebar --example new_project -- look` tells which parts of the new project form it finds in the real app; `drop` puts a file in it, and `make` makes a project in the person's account.
Timing on the real window, only reading, without names: `cargo run --release -p overlay-titlebar --example measure -- claude` (or `antigravity`; `tree` adds the places of all pieces, with names as numbers).
