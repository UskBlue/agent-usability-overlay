# overlay-platform

Puts the overlay's small windows on another app's title bar and keeps them there. It draws nothing itself: it shows pictures and tells what happens.
`src/api.rs` holds every type below, with a comment on each. No type of Windows or Linux is in it.

```rust
use overlay_platform::*;

let (news, inbox) = std::sync::mpsc::channel();
run(Options::new(Target::claude()), move |waker| {
    // Called once, before Event::Start. Give clones of the waker to other threads: they send to the channel, then wake.
    std::thread::spawn(move || { news.send(read_something()).ok(); waker.wake(); });
    move |event: Event, desk: &mut dyn Desk| match event {
        Event::Start | Event::Scale(_) => desk.set_part(Part::Right, Face { full: draw(desk.scale()), ..Default::default() }),
        Event::Mouse { on: Place::Part(part, shape), what: Mouse::Up { x, y, button: Button::Left, at } } =>
            desk.toggle_menu(1, Anchor { part, button: button_at(x, y), edge: Edge::Right }, By::Click { at }),
        Event::MenuOpening { menu, most, .. } => desk.show_menu(menu, draw_menu(menu, most)),
        Event::Woken => while let Ok(n) = inbox.try_recv() { /* ... */ },
        Event::AppEnded => desk.quit(),
        _ => {}
    }
})?;
```

`run` blocks its thread and tells all events there, one at a time; `Desk` is only for that thread. `Desk` is a trait, so the `ui` crate can test against a pretend one.

## Pictures

`Pixels`: rows from the top down without gaps, 4 bytes a pixel in the order **B, G, R, A, premultiplied**. All sizes are real pixels: multiply by `desk.scale()`.
Clicks and the pointer go through pixels with alpha 0. Rounded corners and shadows are just alpha.

## Parts

There are three: `Right`, `Middle`, `Left`. For each, give a `Face` with the picture **with words** (`full`) and, if it can be smaller, **without** (`tight`).
The platform picks the one that fits and the place, also in the middle of a resize, and tells of a change with `Event::Shape`. `None` there: out of sight.

- All of a part hidden by the person: an empty `full`.
- A button says something for a moment: put the words in `full`, and in `usual_width` how wide `full` is without them.
- `desk.part_at(part)` tells where a part is on the screen. While the left button is held, moves and the release are told from outside of the part too, so a button can be dragged to another one; a `Leave` before the release means that the drag was broken off.
- Mouse events tell the shape, as buttons lie at other places in each.

## The app's title bar

This crate does not look into the app's window; `overlay-titlebar` does. The app joins the two:

- `Event::Window(id)`: the window to look at, or None while it cannot be seen. The id is a window handle in Windows.
- `Event::LookSoon`: something may have changed there (a click, another name, width or focus).
- `desk.set_taken(Taken { spans, wide, middle })`: what lies there, in pixels from the window's left edge, and the width it was seen at. Put the sidebar's line among the spans.
  When the window gets another width, spans in its right half go along with its right edge at once.
- `middle`: how far below the window's top the middle of the app's icons is; None for the `Target`'s own.

From a `Look` of that crate: `spans` are its `taken` and its `line`, `wide` is its `wide`. The window id is its `window`. Its limits (`from`, `sync_from`, `caption + 6`) are those of the `Target` here.

Until the first `set_taken` the parts are placed as if nothing were in the way, between the target's own limits.

## The clipboard

`desk.copy` and `desk.paste` are for what the person does in a menu. `desk.watch_copies(true)` tells `Event::Copied` when any program copied something; keep it off
while there is nothing to wait for. Then `desk.peek(start, most)` reads only a text that begins with those letters, and none that was marked as not for others.

## Menus

`toggle_menu(id, anchor, by)` opens or closes. To open, `Event::MenuOpening` asks for the picture: answer with `show_menu` before you return. `most` is the largest size there is room for; the ui scrolls a longer menu itself, with `Mouse::Wheel`.
For a new look call `show_menu` again; it may have another size. If its button moved in its part, call `move_menu` too.

- Only one is open at a time. It hangs 4 px under its button and stays on the button's screen and with its part.
- It closes, with `Event::MenuClosed`, when it loses the keyboard, another app comes to the front, its part goes out of sight, or by `close_menu`. **Escape comes as a key: close it yourself**, so that a field can use it first.
- Keyboard: `Event::Key` for keys that do something, `Event::Text` for what is typed. Ctrl+C and such come as `Key::Letter('C')` with `held`. Call `set_caret` when the cursor in a field moves.
- A right-click menu is a menu as well: use a small rectangle at the pointer as the button.
- `By::Click` needs the `at` of the mouse event. A menu gets the keyboard 300 ms after a click, as the app under it redraws each time it loses it.

`set_tip` shows a picture by the pointer. When to show it, and to take it away again on `Mouse::Leave`, is up to the ui.

## Other

- Timers fire once: set them again for motion. Below 50 ms they are exact to about a millisecond.
- `Waker::wake` can be called from anywhere; several calls before the thread gets to it are told as one `Woken`.
- `set_shortcuts` takes a list; `Event::Shortcut(i)` tells the place in it. `Combo::parse("Ctrl+Alt+G")`.
- A handler that panics ends `run`: catch it in the app if one mistake may not end all.

## Another app

A `Target` is only data: programs, window class and measures. Add a function like `Target::antigravity` in `src/target.rs`, and give it to `Options::new`. Each app has its own `run`, on a thread of its own in the same program: the windows, menus and shortcuts of one do not count as those of another. The shortcuts are the same everywhere, so they go to the overlay whose app is in front once the one before has let go of them. An app that is not there costs a look every few seconds.

`cargo test -p overlay-platform` runs everything on a desktop that is never shown. Nothing was written here for `Look`, so there is no handover folder.
