# For the ui crate: which function does what

`paths = Paths::real()` once. `Choices::new(&paths.choices())`, `Courier::new(&paths)`. "Slow" ones belong on another thread; an `Err(Trouble)` has the words to show. Sync's menu and logic are in `crates/sync`.

## The open chat
The buttons act on the chat on screen: `chats` with `is_open` and no `pc`. None is better than a guess, as words are sent to it. `menu::OPEN_A_CHAT` is what a button says without one. The same check again after slow work: a menu may have been drawn for another chat.

## Buttons in the title bar
| Click or key | Do |
|---|---|
| GalleryWalk | Nothing while it says something or a prompt is being sent. `gallery::prepare(folder, &choices, code)` puts the page in the project's folder, and `gallery::walk(&choices, &ready)` gives the words; if it fails, `ask::walk(&choices)`, for a page that Claude makes itself. If `chat.can_take_prompts`: `courier.send(&chat.id, &text, Kind::Walk)`, say "Sending...", then a `Wait`: `look()` once a second until `Some(is_sent)`; "Sent to Claude". If it can't, `send` fails, or `Some(false)`: `menu::walk_in_new(chat, &text, id)` gives a link to open; "Press Enter there", or `DIDNT_WORK` |
| Continue with New | "Writing note...", slow `menu::continue_with_new(chat, &choices, &snapshot.files)` gives a link to open; "Press Enter there" or `DIDNT_WORK` (with `OPEN_A_CHAT` as it is) |
| New project | Nothing while it says something or a prompt is being sent. The prompt is `ask::project_start(&choices)`: the person's own or `overlay_model::PROJECT_PROMPT`, and always what was picked and to save it all as the project's instructions. By `choices.start`: "New project" opens `project::PROJECTS_PAGE` and lets `project::make` of the titlebar crate fill in the app's form, with the rules (`ask::project`) as a file in its Context and `ask::project_line` as the first message. Could the file not be added, the whole prompt is the first message. "Making it...", then "Project started"; when it did not get that far the prompt is copied, "Copied, paste it there" (there is a project) or "Copied, make it there" (none was seen). "Open chat" sends it as an own button does. "Copy" copies it. Once there is a project, or it was handed over, empty `choices.idea` and `choices.project_name` and save |
| To-do list | `todo::first` asks for the whole list once, `todo::check` for what changed. Claude answers in lines that `overlay_model::todo::said` reads; the claude crate finds them in the chat's file (`Chat::said`), and `Lists::look` takes them in after each read. A whole list counts only after `Lists::asked`. A schedule with `is_new_only` sends `Lists::words`, and passes over a chat for which `is_up_to_date` holds. |
| Progress report | Sends `reports::Wish::words`, made of what the person set up, as an own button does. With no chat of this PC on screen, `chat::ask` of the titlebar crate types `Wish::line` in the main chat of the project that shows. A schedule: `Schedules::start`, `look` after each read, then `due` gives the chat to ask, one at a time, and `asked` tells how it went. It never copies. For the main chat of a project (`is_in_project`) the overlay types `Wish::line` each time, and `Schedules::hold` tells why it can't yet. `Schedules::projects` are the scheduled tasks that version 29 had Claude make: `reports::turn_off` ends one, and it leaves the list once that was sent |
| Save point | Not while something is saved, put back or synced. "Saving...", slow `SavePoint::save(&paths, folder, "", None)`, then `menu::saved(p.left.len())` |
| An own button | `courier.send(&chat.id, &own.text, Kind::Own)` if `chat.can_take_own`, then the `Wait`; "Sent to Claude". First `long::fit(&paths, folder, &text)`: over 6000 letters it writes the text to `overlay-prompts` in the project's folder and gives one line that has Claude read it; None when there is no such folder. Otherwise, or if it fails: copy the text; "Copied, paste it in" or `DIDNT_WORK` |
| A key | `keys::action(n)`: n is the hot key's number less one, and a place in `keys::ACTIONS` |

Words stay 4 seconds, those of Save point 5. The first `OwnButton::ON_BAR` own buttons are on the bar. `choices.shows(part)` for each of `choices::PARTS`; `choices.order` has their names in the order the person dragged them to.

## GalleryWalk menu
`choices::{COUNTS, LEVELS, STYLES, MOST_IDEAS}`; after setting `count` or `level`: `choices.save()`. `menu::type_count` for the box of an own number (save on leaving it), `menu::pick_style`, `menu::style_tip`, `menu::level_hint`. `LOOKS`, `is_short`, `is_plain`, `has_colors`; `HELPERS` and `MODELS` for `help_mut()`, which is that of the chosen level. When the menu opens: `gallery::collect(folder)`. Past ideas: `ask::past(folder)`, `menu::walks`; a click on a walk: `menu::page(&page, folder)`.

## The files of a walk
In the project's `gallery-walk` folder:

| File | By | What |
|---|---|---|
| `<date>-<4 signs>/index.html` | overlay | `gallery::page` of the look that was picked, made from `files/gallery/source.html`, with its settings filled in. It has nothing of the other looks, and Minimal has no drawings, mixes or rounds of this or that, so it takes the fewest tokens. The other files in `files/gallery` are the same pages for a Claude project, which gets them from GitHub: make them anew after each change to the source, with `UPDATE_GALLERY=1 cargo test -p overlay-actions each_look`. Claude reads it, as it must before it publishes it, and leaves it as it is |
| `<same>/ideas.json` | Claude | The ideas, best first. Its form is told at the top of the page. A page alone also works, with the ideas in its empty script |
| `<same>/link.txt`, `built.txt` | Claude | The artifact's link; the numbers of ideas that are built |
| `<same>/walk.md` | overlay | The words, when the walk starts in a new chat |
| `<same>/picks.md` | overlay | The last picks that came from the page |
| `ideas.jsonl` | both | Every idea there ever was, one a line. `collect` adds those of new walks and never changes a line |
| `old-ideas.txt` | overlay | Only the names of the newest 600, with + or -: what Claude reads in place of the full list |
| `marks.json` | overlay | What the person thought of old ideas: picked, built, not for me |

All of it can come with someone else's project: it is read with limits, and links out of the folder are not followed.

## Send my picks
A page can't reach the overlay, only the clipboard. So its button copies `GalleryWalk picks <code>`, a line end and JSON, and `picks` is what may come of that:

- When a walk began: `Walks::add(code, id, folder, chat)`, with the code that `prepare` put in the page. It comes from `net::Pcs::new_code()`.
- `desk.watch_copies(walks.is_open(now))`: only then is `Event::Copied` told. `desk.peek(START, MOST)` gives nothing that doesn't begin so.
- `Walks::take(text, now)`: `Nothing` stays untouched and untold. `Picks` only with the code of a walk of the last 7 days, once for each press, in exactly the form of the page, with numbers that are in the walk.
- `picks.keep(&walk)` makes the words anew from what was read, keeps them as `picks.md` and sets the marks. Copy them, so the code is off the clipboard and they can be pasted. Then send them to `walk.chat` as `Kind::Walk`; when that is "", to the chat that `began` with it.
- A walk in a project: its main chat is written in only while it is on screen, alone and with an empty box, and the person is mostly still at the gallery. So the picks are tried again every 2 seconds for half an hour, and the button says what they wait for.
- No chat took them: "Paste your picks", and `Facts::has_picks` shows "Send my picks" in the menu.

## A project's main chat, quietly
`Quiet::new(&paths.quiet())` keeps which projects are linked: the id and name, the task, and the token as Windows sealed it. The file is in the local app data, so not in Sync or save points. `keep` refuses a task that another project has.

- Setup: `quiet::setup()` is typed in the project's main chat and has Claude make the task there. The person copies the Fire URL and makes the token on `quiet::PAGE`. While the setup is open, for 30 minutes at most, the overlay takes both from the clipboard and empties it.
- Walks, reports, own buttons and picks go this way first, when their project is linked. When they surely did not go, they are typed as before. When that is not sure, they are not sent again.
- Claude passes the words on, so they do not count as the person's own message or as their yes to something. Each send is one more start of Claude, so `quiet::TASK` is short.

## Continue with New menu
`choices::{SIZES, ACTIONS}` for `detail`, `agents`, `action`; `menu::{detail_hint, agents_hint, action_hint}`; `menu::agents_there(folder)` stands in place of the AGENTS.md sizes when it is `Some`.

## Save points menu
On the disk only the newest is a whole zip. An older one is a `.changes` file with what was different and a list of the rest, which is in the next newer one (`shrink`). `save.file` is always the name with `.zip`, also when only the `.changes` file is there: don't look for it on the disk yourself. Whole zips of versions before this stay as they are.
`SavePoint::list`, `save.when()`, `save.label`. "Put back" needs a second click ("Sure? Click again"). Then, if `list` still has it: "Putting back...", slow `SavePoint::restore(&paths, folder, &save.file)`, `menu::put_back(n)`.

## My overlay buttons, and Keys
`menu::STARTERS` and `add_starter` while there are none, `GLYPHS`, `Draft::{new, change, is_begun, save}`, `move_up`, `delete_own`; "Make an overlay button" while there are fewer than `OwnButton::MOST`. `OwnButton::LONGEST_NAME` for the name's box, `LONGEST_TEXT` of the menus crate for a prompt.
Keys: `menu::{key_name, key_trouble, press_key}`, `keys::show(choices.keys.chosen(n))`. Set `keys.is_paused` while a box has the focus. The platform crate reads `keys.combo(n)` and fills `keys.taken` and `keys.typing`; only a combo with `may_type()` needs the look at the keyboard's layout.

## Settings and Logistics
`menu::{turn_part, show_all}`; `choices.is_auto_sync()`, `set_auto_sync`, then `save()`. `menu::{shared, file_when, file_name, more, grow}`: `more` is the line below a list, `grow` how many rows show after a click on it (shared: 4 first, 8 more; all: 8 first, 20 more). A click on a file shows it in its folder, and never opens it.
