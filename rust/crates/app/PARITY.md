# The joined overlay next to the C# one

What `Bar` and `Program` in `ClaudeUsage.cs`, and the README, promise, and where it is now. Each other crate has its own `PARITY.md` for its part.
This list was made by reading both versions side by side. What it found was put right after, with tests in `src/tests.rs`.

| Status | Means |
|---|---|
| same | Does what the C# version does, by reading the code |
| on purpose | Different, and meant to be |
| **missing**, **different** | Lost or changed in the rewrite, and not meant to be |
| not on a real window | The code is there, but nobody has tried it with the real app |

"same" says nothing about the real app: **nothing here has run on the real Claude window yet**. `src/tests.rs` presses the buttons on a pretend desk; `tests/whole.rs` uses real windows over a pretend app, on a desktop that is not shown.
Files without a folder are in `src`.

## Still to do

| What | Status | Where |
|---|---|---|
| `--picture`, `--sample`: in the person's light or dark theme; `--picture` with their own choices and past ideas; also keys, a button being made, the choice of parts and My PCs | **different**: always dark, empty settings, six menus. Only for checking | `main.rs`, `page.rs` |
| `--with NAME`: sits on Claude, and only closes with that program | **different**: looks for a window of that program | `main.rs` |
| Reading aloud: Windows' own text boxes tell a screen reader what they are | **missing** | see `ui/PARITY.md` |
| Half-typed words of an input method show in the box | **missing** | see `ui/PARITY.md` |
| Words typed in an open menu when the person logs off | **not checked**: they may be lost | `core.rs` `end` is not called then |
| Linux | **missing**: only a line that it does not work yet | `main.rs` |

## Better than the C# version

- A button pressed right after another chat was opened never works on the chat before: the window's name is compared first, and without a match there is no open chat (`core.rs` `check_open`).
- "Adds CLAUDE.md" is not said when `.claude/CLAUDE.md` is there.

## The buttons

| Feature | Status | Where |
|---|---|---|
| Three rows: Sync and dots, the middle ones, Logistics and usage | same, not on a real window | `core.rs` `build_bar`, `show`; `ui/src/bar.rs` |
| Usage button: %, "n waiting", "Fresh 5 hours", light while a chat works, tip with the chat | same | `ui/src/bar.rs` `pill` |
| Logistics button with its red dot and tips | same | `ui/src/bar.rs` `logistics_pill` |
| Tips of all buttons, also "Sends to: ..." | same; they follow the theme, on purpose | `ui/src/bar.rs` `row`; `core.rs` `show` |
| Words go first when there is no room, then the buttons | same, not on a real window | `sheet.rs` `Strip`; `platform/src/place.rs` |
| Longer words for a moment do not push the buttons away | same | `core.rs` `build_bar` (`usual`) |
| Hidden buttons work by key, and speak and hang at the dots | same | `core.rs` `shown`, `anchor`; `ui/src/bar.rs` `dots_say`, `row_of` |
| First two own buttons in the title bar | same | `core.rs` `bar` |
| Right mouse button at the left and right row: My PCs, Close the overlay | same; in the overlay's own look, on purpose | `core.rs` `mouse`, `bar_action` |
| Light and dark, and a change while it runs | same: seen at the next read | `core.rs` `has_read`, `opening` |
| Another scaling of the screen | same: drawn anew, an open menu closes. Not on a real window | `core.rs` `rescale` |

## What the buttons do

| Feature | Status | Where |
|---|---|---|
| Acts only on the chat on screen on this PC | same | `core.rs` `here` |
| GalleryWalk: "Sending...", "Sent to Claude"; else `next-walk.md` and "Press Enter there" | same, but the words are `walk.md` beside the walk's page; the mod was not run | `core.rs` `start_walk`, `walk_in_new` |
| What a walk will take, under its button | New here. Only from earlier walks with the ready-made page; without one it says nothing | `core.rs` `guess`, `claude/src/walks.rs` |
| Send my picks | New here. The Claude app and its mod were not run | `core.rs` `copied`, `send_picks` |
| Not a second walk while the first is on its way | same | `core.rs` `start_walk` |
| Continue with New: "Writing note...", `HANDOFF.md`, "Press Enter there" | same | `core.rs` `start_new` |
| New project | new, not in the C# version | `core.rs` `start_project` |
| To-do list of a chat, kept by the overlay | new, not in the C# version | `core.rs` `ask_todo`, `has_read` |
| Progress report, once and on a schedule | new, not in the C# version | `core.rs` `start_report`, `ask_by_schedule` |
| Save point: "Saving...", "Saved", "Saved, n files left out" | same | `core.rs` `start_save` |
| Put back: asks twice, checks the chat again, "Put back" or "n files not put back" | same | `core.rs` `put_back` |
| Own buttons: sent, or "Copied, paste it in", or "Didn't work" | same; over 6000 letters it is copied at once, on purpose | `core.rs` `send_own` |
| The wait for the mod: each second, 12 at most, one more look for a refusal | same | `core.rs` `wait_taken`; `actions/src/courier.rs` |
| Words stay 4 seconds, those of Save point and Sync 5 | same; newer words are never cut short, on purpose | `core.rs` `say` |
| Nothing is saved during a sync, and the other way round | same | `core.rs` `is_busy` |
| Open a chat from the list, its id checked | same | `core.rs` `list_action` |
| A file is shown in its folder, never opened | same | `outside.rs` `open` |
| Only links of claude.ai and the Claude app are opened | same | `outside.rs` `open` |

## Sync

| Feature | Status | Where |
|---|---|---|
| No link of its own: updates the overlay | same | `core.rs` `start_sync` |
| "Looking...", "Syncing...", "n updated", "n not updated", "Up to date", "Didn't work" | same | `core.rs` `start_sync`; `sync/src/menu.rs` |
| Choice of parts opens once the app and that chat are in front and no menu is open, for two minutes | same | `core.rs` `show_parts` |
| Choose parts, Use GitHub's, Sync now: only if the chat is still the same | same | `core.rs` `carry_out`, `chosen` |
| Save point first | same | `core.rs` `start_sync` |
| Folder with Git: asks Claude, or copies the words | same | `core.rs` `tell_claude` |
| Trouble, or files left alone: the menu opens by itself, only while the app is in front | same | `core.rs` `show_sync` |
| It opens on the Sync tab, also when My PCs was open last | on purpose | `menus/src/state.rs` `opened` |

## The overlay's own updates

| Feature | Status | Where |
|---|---|---|
| Looks 8 seconds after the start, five more times a minute apart without a network, then each hour | same | `core.rs` `look_for_new` |
| Red dot at Sync, or at the dots | same. It stays, as nothing can take it away yet | `core.rs` `look_for_new` |
| Press Sync to update | on purpose off until there is a signing key. A press says "Latest version", or that there is a newer one which it can't install yet | `core.rs` `start_update`; `outside.rs` `real` |
| Auto sync at the start | on purpose off, for the same reason. The switch still shows as on, and turning it on while there is a dot tries at once | `outside.rs` `can_update` |
| Builds itself on the PC | on purpose: takes finished, signed files | `net/src/update.rs` |
| Waits for saving, sending, open menus and a half made button (ten minutes at most), then starts the new one | same | `core.rs` `restart`; `setup/src/life.rs` `Doing` |
| New one can't start: the old one is put back, "Didn't work" or "Close and open me" | same | `setup/src/life.rs` `hand_over` |
| "Updated" after it | same | `core.rs` `start` |
| Old program goes away | on purpose after 20 good seconds, not at once | `setup/src/life.rs` `stands` |
| Skips a version that failed here | new; only by itself, a press still tries | `core.rs` `look_for_new`; `main.rs` |

## Menus

| Feature | Status | Where |
|---|---|---|
| All eight open and close with a click; one at a time | same, not on a real window | `core.rs` `toggle`, `opening` |
| Quick clicks each count; no motion then | same | `platform`; `core.rs` `opening` |
| Keyboard 300 ms after a click, at once by key, not when it opens by itself | same | `platform/src/windows/mod.rs` `open` |
| Escape, a click elsewhere or another app closes it | same, not on a real window | `core.rs` `type_in`; `platform` |
| No room for the button: the menu does not open, or closes | same | `core.rs` `anchor`; `platform` `follow_menu` |
| Only the usage list is drawn anew at each read; others keep their place and caret | same | `core.rs` `find_open` |
| What was typed is kept when a menu closes | same | `core.rs` `closed` |
| A half made own button is still there later | same | `menus/src/state.rs` |
| Logistics starts short, projects stay folded out | same | `core.rs` `opening`; `ui/src/lists.rs` |
| Hiding and showing buttons places all anew | same | `core.rs` `carry_out` |
| What each menu shows | see `menus/PARITY.md` and `ui/PARITY.md` | |

## Shortcuts

| Feature | Status | Where |
|---|---|---|
| All nine, the first ones as in the README | same | `core.rs` `press`; `actions/src/keys.rs` |
| Only while the app or a menu is in front | same; no real key was tried | `platform/src/windows/mod.rs` `listen_keys` |
| Pause while new keys are picked, tried at once after | same | `core.rs` `set_shortcuts` |
| "used by another app", "types a sign on your keyboard" | same | `core.rs` `on` |

## My PCs

| Feature | Status | Where |
|---|---|---|
| Both ways start with the overlay; Tailscale off after install | same; not tried between two PCs | `core.rs` `start`; `outside.rs` `real` |
| Lists come in before each read, and go out after it | same | `core.rs` `new` |
| Connect, code, copy, remove, switch | same | `core.rs` `carry_out` |
| Reads every 4 seconds when shared, also while hidden | same | `core.rs` `refresh` |

## Start, end and mistakes

| Feature | Status | Where |
|---|---|---|
| Reads every 4 seconds, every 30 while hidden, never two at once | same | `core.rs` `refresh` |
| Coming back into sight reads at once | on purpose; the C# version waited for its next turn. Within 4 seconds of the last read, it waits until those are over | `core.rs` `on` |
| Hidden with the app: minimized, other desktop, snap bar | same, not on a real window | `platform/src/windows/mod.rs` `place` |
| Closes with the app: two looks, not before 20 seconds, not while files are written | same, not on a real window | `platform` `look_whether_it_ended`; `core.rs` `on` |
| Close the overlay waits for work | same | `core.rs` `quit` |
| Logging off waits only while files are written | same, not on a real window | `core.rs` `show`; `setup/src/life.rs` `holds_up` |
| Only one overlay runs, a second waits 5 seconds | same, also next to the C# version. That one goes to whichever app is in front: `platform` `Event::App`, `core.rs` `go_to` | `main.rs`; `setup/src/life.rs` `only_one` |
| A mistake is written to `last-error.txt`; the 20th in a minute ends it | same; the file has the words and the place, not the whole way there | `main.rs` |
| A mistake in slow work: "Didn't work" | same | `core.rs` `work` |
| `--try`: all menus one after the other | same | `core.rs` `try_menu` |
| `--after` | same | `main.rs` |
| `--wait NAME` | new, for Antigravity | `main.rs` |
| Settings, limits and history beside the program, same files | same | `actions/src/paths.rs` |
| Tells Windows in its manifest that it knows scaling and Windows 10 | the C# program had one, this one has none. Its threads say it themselves; if that is enough was not tried | `Cargo.toml` |

## New, not in the C# version

| Feature | Status | Where |
|---|---|---|
| A max for a chat or a project, in percent of the 5-hour limit or in tokens | in the Usage menu, "Set a max": a slider that counts once it is let go, and a field that counts with Enter or "Set". Antigravity: of the weekly limit when there is no 5-hour one | `ui/src/maxes.rs`; `model/src/cap.rs`; `actions/src/caps.rs` |
| Stops the chat at its max: its turn, helpers, tools, new prompts | the mod does it, from version 1.2.0. Passes with made-up chats; **never tried in a real chat**. Chats have to be opened again after the mod is updated | `files/mod/usage-button-feed/hooks/stop.ts` |
| Goes on by itself after the reset, or once the max is raised | Claude only, when a turn was cut off, up to 6 hours late. Same | `stop.ts` |
| The same in Antigravity | a hook of its plugin system ends the turn before the next call of the model. The command answers in about 30 ms; **never tried in the app**. A max can be set once there are limits, and one in percent counts from the first reset after connecting. It does not go on by itself | `main.rs` `--antigravity-hook`; `antigravity/src/lib.rs` `hook_files` |
| Only while the overlay runs is the use looked at | a chat that is stopped stays so until the reset, also without the overlay | `core.rs` `look_caps` |
| Typing in a menu that was torn off | it takes the keyboard while its field is used, and gives it back with Esc; on a real window only the asking for it was tried | `platform/src/windows/mod.rs` `type_torn` |
| Chats of other PCs | are not stopped, and a max does not count them | `model/src/cap.rs` |
| Every button's menu can be dragged off it | they stay on top, also while the app is minimized, until the cross or the button. Where they stood is forgotten when the overlay closes. The menus that are about the open chat follow it. An update only waits for one while something is typed in it. The menu of the right mouse button stays where it is | `core.rs` `pull`; `platform/src/windows/mod.rs` `tear_menu` |

## Antigravity

New. Hidden there on purpose: GalleryWalk, Continue with New, New project, My PCs, and also Save point and a project's Sync, as the open chat is not known. Own buttons copy their words. The Usage menu connects it with a plugin, and disconnects it. Claude's reports, picks and maxes go on while the overlay sits on Antigravity. See `antigravity/PARITY.md`.

## The README

All its features are in the tables above. It has to be written anew where it says that the overlay is built on the PC, that Sync updates it and that Auto sync does so by itself.

## What other crates ask of the app

| Asked | Done |
|---|---|
| `ui`: `lists.opened()`, `lists.act`, `open_keeping`, `row_of`, a `tight` face for Sync only with words | yes |
| `menus`: `opened`, `closed`, all effects in order | yes |
| `platform`: catch panics, close on Escape, move the menu with its button, caret, tips | yes |
| `titlebar`: `Recent`, `soon`, no target while out of sight | yes. `look_now` right before sending is not used; the C# version had nothing like it |
| `titlebar`: the program itself aware of each monitor's scaling | no manifest, see above |
| `net`: Tailscale's lists first, `set_answer`, five tries | yes |
| `setup`: `begin`, `stands`, `hand_over`, skip a bad version | yes |
| `setup`: `ended` only at a normal end | yes |
| `sync`: big folders, save point, `holds` | yes |
| `actions`: check again after slow work | yes |
