# overlay-ui

The look of the overlay, without any window: a tree of elements is built from the state, laid out, drawn into a buffer, and turns input into actions.
`use overlay_ui::*;` brings everything below. **The element functions are stable**: more can come, none will change.

## Elements

`El<A>` is plain data, generic over the caller's action type `A` (needs `Clone + PartialEq`). A menu is a function of state that is called anew after every change:

```rust
#[derive(Debug, Clone, PartialEq)]
enum MenuAction { Tab(bool), Level(&'static str), Go, Typed(Id, String), Left(Id), KeyTurned(Id, KeyTold), KeyPressed(Id, String) }

fn walk(state: &MyState, theme: &Theme) -> El<MenuAction> {
    menu(column(vec![
        row(vec![tab("New walk", !state.past, theme, MenuAction::Tab(false)), tab("Past ideas", state.past, theme, MenuAction::Tab(true))]),
        pick("Level", ["Quick", "Normal", "Deep"].into_iter().map(|l| chip(l, state.level == l, theme, MenuAction::Level(l)).quick_tip("What it means")).collect(), theme),
        text("Looks at your project first.", theme.dim, 11.0).gap(4.0),
        text_box("extra", "Add to the prompt", &state.extra, 58.0, theme, Told::new(MenuAction::Typed).left(MenuAction::Left)),
        go("Start GalleryWalk", MenuAction::Go),
        text("Sends to: Holiday plan", theme.dim, 11.0).across(Align::Middle).gap(6.0),
    ]), 360.0, theme)
}
```

| C# | Here |
|---|---|
| `Draw.Text`, half bold, `Wrapped`, runs | `text(words, color, size)`, `strong(..)`, `wrapped(words, color)`, `.and(words, color, size)` for more words of another look on the line; `"\n"` in a text starts a line |
| `StackPanel`, `WrapPanel`, `Grid`, `Row` (dock right) | `column(vec)`, `row(vec)`, `wrap(vec)`, `layers(vec)`, `ends(left, right)`; `Kind::Dock`, `Kind::Shares` for others |
| `Gap`, `Margin`, sizes, alignment | `.gap(top)`, `.margin(l, t, r, b)` (may be negative; replaces the one before, also the one a ready-made part came with), `.wide(w)`, `.high(h)`, `.across(Align::Middle)`, `.down(..)`, `.right()` for text |
| `Border` | `boxed(child, Skin { back, over, down, line, edge, round, pad, .. })`, `.pad(l, t, r, b)` |
| `Frame` (a menu's panel), the thin line, empty room | `menu(child, width, theme)`, `line(theme)`, `room(height)` |
| `Clickable` | `clickable(child, theme, tip, action)`; any element: `.on(action)`, `.tip(words)`, `.quick_tip(words)` (200 ms), `.tip_width(300.0)`. The inner of two gets the click |
| `Scroll` | `scroll(id, child, most)`: how far it is scrolled is kept by id over redraws |
| `Go`, `Small`, `Tab`, `Switch`, `Pick`, chips | `go(words, action)`, `small(words, color, action)`, `tab(..)`, `switch(is_on, theme, action)`, `pick(label, chips, theme)`, `chip(words, is_on, theme, action)` |
| `CheckBox` | `check(id, is_on, words, theme, action)` |
| `Box`, `LineBox`, the "Custom" number | `text_box(id, label, words, height, theme, told)`, `line_box(id, label, words, most, theme, told)`, `field(..)` alone, `number_chip(id, digits, hint, most, theme, told)` |
| The key list's boxes | `key_box(id, shown, theme, Keyed { turned, pressed })` |
| Icons | `icon(Icon::Road / Frames / Baton / Disk / Arrows / Plus, color)`, `sign("\u{E82F}", color, 14.0)` for own buttons, `ring(percent, color, 14.0)`, `three_dots(color)`, `dotted(icon, has_red_dot)`, `shape(Shape::Path{..}, w, h)` |
| `MainPart`, `ArrowPart`, `Whole`, `Dots`, `Arrow` | `main_part`, `arrow_part`, `whole`, `dots`, `arrow` |
| Colors | `Theme { back, raised, line, text, dim }`, `AMBER RED BLUE GREEN PICKED`, `Color::rgb(0x..)`, `Color::hex("#..")`, `.with(opacity)` |

`go`, `pick`, `text_box` and `line_box` come with the C# room above them (13 and 11); `.gap(n)` changes it.

### Fields
`Input::Menu` (the right button let go) on a text field opens Cut, Copy and Paste there. The view does the rest by itself, through `Host`; `view.has_popup()` tells that they are open, as Esc and Enter then only close them.
A field is known by its `Id` (`"name".into()`, or `("key", 3).into()`), so a new tree takes away neither caret nor keyboard.
`Told::typed` gets each change. **Put it in your state and give it back in the next tree**: the field shows the tree's text whenever that is not what was last told or given.
So a refused "0" is answered by a tree with `""`, and a constant `""` would wipe what is typed. `left` is the time to save, `got` tells that the keyboard came.
`key_box`: `turned(id, KeyTold::Start / Stop)` when the overlay's own keys must pause or may go on; `pressed(id, "Ctrl+Alt+K")`, or `""` after Backspace. Which combinations are good is asked from `Host::combo`.

### Tests without a window
`el.all()` lists every element (`.words()`, `.on`, `.tip`), `el.click("Sync now")` gives the action of the element with those words, `picture(&text, &el, scale)` draws a tree and returns its pixels.

## A view: one tree in one window

```rust
let text = Text::new();                      // One for all views: fonts, and letters already drawn.
let mut view = View::new(scale);
view.open(&text, walk(&state, &theme), now, true); // Shows anew: scrolled to the top, and it slides down (false: at once).
view.set(&text, walk(&state, &theme), now);  // After any change. Draws nothing if the tree is the same.
let reply = view.input(&text, &mut host, Input::Up { x, y }, now);
for action in reply.actions { .. }           // Carry them out, then `set` the new tree. `reply.close`: Esc was pressed.
if let Some(changed) = view.draw(&text, pixels, is_new_buffer, now) { .. } // BGRA, premultiplied; only what changed is drawn, None if nothing did.
let wake = view.next(now);                   // In how many ms to come back (motion, caret, tip); None: only when something happens.
```
Also: `view.size()` in pixels, `view.max_height(px)` (the panel scrolls beyond it), `view.rect_of(id)` for hanging a menu under a button, `view.cursor()`, `view.tip(now)`, `view.caret()` for an input method's window, `view.leave_field()`, `view.motion = false` when Windows has animations off.

`view.open_keeping(.., &[USAGE_LIST])` keeps how far those lists were scrolled the last time. `tip_box(words, most, theme)` is the look of a tip, for a small window of its own; `ShownTip` says where and what.

## The bar

`Bar` holds all it shows; `bar.row(Row::Right | Middle | Left, is_tight, &theme)` gives each row as a tree, for a `View<BarAction>` each. For platform's `Face { full, tight }` draw the row twice, without and with `is_tight`.
`bar.order` tells which `Item` is in which row; `Order::of(names)` and `names()` are for the settings file. While one is dragged, `bar.drag` marks the `Gap` it would go to, and `order.moved(item, gap)` puts it there. Find a whole button with `rect_of(item.id())`.

| Field | What |
|---|---|
| `shot`, `here` | the snapshot, and the chat on screen in the app (None is better than a guess) |
| `shown: Shown { sync, walk, new, project, report, save, own, logistics, usage }` | false: hidden by the person, or the app has no such thing. This is where the capabilities of Antigravity go |
| `says: Says { walk, new, project, report, save, own, sync }` | words shown for a moment in place of a name. Those of a hidden button show at the three dots |
| `asks` | how often the open chat is asked for a report by itself, "" for not; a blue dot |
| `ideas`, `own`, `has_new`, `has_link`, `open` | number of ideas, own buttons (the first two show), red dot at Sync, the project has a link, the open menu |

`BarAction`: `Turn(Menu)` opens or closes a menu, `StartWalk`, `StartNew`, `StartSave`, `StartSync`, `PressOwn(n)`, `ShowPcs`, `Quit` (the last two come from `context_menu(theme, has_pcs)`, the right mouse button).
`Menu`: `Logistics, Usage, Walk, New, Saves, Mine, Sync, Settings`. `row_of(menu, shown)` gives the row and the id it hangs under; with its button hidden these are the dots.

## The two lists

`usage(&shot, &lists, &theme, &clock)` and `logistics(..)` give `El<ListAction>`. `Clock::system()` is now, and writes times as the person's system does.
`Lists` remembers what is folded out, for as long as the overlay runs. Call `lists.opened()` before Logistics opens, and `lists.act(action, &shot)` for each action: it does `Fold`, `MoreShared` and `MoreFiles` itself and hands back what the app must do:
- `OpenChat(id)`: open that chat. The id comes from a file: check it before it goes into a link.
- `Reveal(path)`: show the file in its folder. Never open it: it may be a program.

`el.map(&f)` changes the action type of a whole tree, to join trees of two enums (fields in it become a picture).

## Why text is drawn this way

swash (shaping and letters) with zeno (shapes), and a small drawer of our own; no tiny-skia, cosmic-text or DirectWrite.
- WPF draws the menus with `Segoe UI Variable Text`. swash reads the same file with the same axes, so every letter has the same width and lines break at the same place; with hinting the letters are nearly the same to the pixel, also at 100%.
- Only the needed fonts are opened, by file name, and mapped rather than read: about 1 ms. cosmic-text looks through all fonts at the start. Another alphabet or emoji opens its font when it first shows.
- One code for Windows and Linux. DirectWrite would need a second one, and brings its own memory.

## Programs
`cargo run -p overlay-ui --release --features sample --bin sample -- out.png [scale] [light] [more]` draws the made-up sample; `--bin measure -- [scale]` prints times and memory. Neither shows a window.
