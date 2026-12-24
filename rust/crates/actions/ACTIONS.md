# For the ui crate: which function does what

`paths = Paths::real()` once. `Choices::new(&paths.choices())`, `Courier::new(&paths)`. "Slow" ones belong on another thread; an `Err(Trouble)` has the words to show. Sync's menu and logic are in `crates/sync`.

## The open chat
The buttons act on the chat on screen: `chats` with `is_open` and no `pc`. None is better than a guess, as words are sent to it. `menu::OPEN_A_CHAT` is what a button says without one. The same check again after slow work: a menu may have been drawn for another chat.

## Buttons in the title bar
| Click or key | Do |
|---|---|
| GalleryWalk | Nothing while it says something or a prompt is being sent. `ask::walk(&choices)`; if `chat.can_take_prompts`: `courier.send(&chat.id, &text, Kind::Walk)`, say "Sending...", then a `Wait`: `look()` once a second until `Some(is_sent)`; "Sent to Claude". If it can't, `send` fails, or `Some(false)`: `menu::walk_in_new(chat, &text)` gives a link to open; "Press Enter there", or `DIDNT_WORK` |
| Continue with New | "Writing note...", slow `menu::continue_with_new(chat, &choices, &snapshot.files)` gives a link to open; "Press Enter there" or `DIDNT_WORK` (with `OPEN_A_CHAT` as it is) |
| New project | Nothing while it says something or a prompt is being sent. By `choices.start`: "New chat" opens `ask::project_chat(&choices)`, "Press Enter there"; when that is None the words are too long for a link, so copy `ask::project(&choices)` and open an empty chat, "Copied, paste it there". "Open chat" sends it as an own button does. "Copy" copies it. Then empty `choices.idea` and save |
| Save point | Not while something is saved, put back or synced. "Saving...", slow `SavePoint::save(&paths, folder, "", None)`, then `menu::saved(p.left.len())` |
| An own button | `courier.send(&chat.id, &own.text, Kind::Own)` if `chat.can_take_own`, then the `Wait`; "Sent to Claude". Otherwise, or if it fails: copy the text; "Copied, paste it in" or `DIDNT_WORK` |
| A key | `keys::action(n)`: n is the hot key's number less one, and a place in `keys::ACTIONS` |

Words stay 4 seconds, those of Save point 5. The first `OwnButton::ON_BAR` own buttons are on the bar. `choices.shows(part)` for each of `choices::PARTS`.

## GalleryWalk menu
`choices::{COUNTS, LEVELS, STYLES, MOST_IDEAS}`; after setting `count` or `level`: `choices.save()`. `menu::type_count` for the box of an own number (save on leaving it), `menu::pick_style`, `menu::style_tip`, `menu::level_hint`. Past ideas: `ask::past(folder)`, `menu::walks`; a click on a walk: `menu::page(&page, folder)`.

## Continue with New menu
`choices::{SIZES, ACTIONS}` for `detail`, `agents`, `action`; `menu::{detail_hint, agents_hint, action_hint}`; `menu::agents_there(folder)` stands in place of the AGENTS.md sizes when it is `Some`.

## Save points menu
`SavePoint::list`, `save.when()`, `save.label`. "Put back" needs a second click ("Sure? Click again"). Then, if `list` still has it: "Putting back...", slow `SavePoint::restore(&paths, folder, &save.file)`, `menu::put_back(n)`.

## My overlay buttons, and Keys
`menu::STARTERS` and `add_starter` while there are none, `GLYPHS`, `Draft::{new, change, is_begun, save}`, `move_up`, `delete_own`; "Make an overlay button" while there are fewer than `OwnButton::MOST`. `OwnButton::LONGEST_NAME` for the name's box, 1500 letters for a prompt.
Keys: `menu::{key_name, key_trouble, press_key}`, `keys::show(choices.keys.chosen(n))`. Set `keys.is_paused` while a box has the focus. The platform crate reads `keys.combo(n)` and fills `keys.taken` and `keys.typing`; only a combo with `may_type()` needs the look at the keyboard's layout.

## Settings and Logistics
`menu::{turn_part, show_all}`; `choices.is_auto_sync()`, `set_auto_sync`, then `save()`. `menu::{shared, file_when, file_name, more, grow}`: `more` is the line below a list, `grow` how many rows show after a click on it (shared: 4 first, 8 more; all: 8 first, 20 more). A click on a file shows it in its folder, and never opens it.
