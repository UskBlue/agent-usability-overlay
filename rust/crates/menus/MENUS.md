# overlay-menus

Every menu but Usage and Logistics (those are in `overlay-ui`). No files, network or windows here.

- `Facts`: what the app knows, filled in anew for every drawing: the app and what it can do (`Caps`), the open chat, earlier ideas, save points, the folder's link, My PCs, whether there is a newer version.
- `MenuState`: what the menus remember: `Choices`, the open tab, a half-made button, what was asked, the last Sync, the parts to choose from. Keep one while the overlay runs.
- `draw(menu, &state, &facts, &theme)`: the tree of a menu. Its elements say `MenuAction`s.
- `state.act(action, &facts)`: does what concerns only the menus and returns `Effect`s, which the app carries out in order.
- Call `state.opened(menu)` before a menu opens. When it closes, `act` on what `View::close()` returns, then carry out the effects of `state.closed(menu, &facts)`.

## What the app does for an effect

| Effect | |
|---|---|
| `Save` | Keep `state.choices` (`touched_auto_sync` false: leave autoSync out of the file) |
| `Redraw` | Read `Facts` again, draw the bar and the open menus |
| `PartsChanged` | Measure and place the bar anew, draw the settings |
| `Walk`, `New`, `Project`, `Press(n)` | Close that menu, then send the walk, continue in a new chat, start a new project, or send own button `n` |
| `Report`, `StartAsking(ms)`, `StopAsking(chat)` | Close that menu and ask the open chat for a report; ask it on a schedule, or no longer. For the last two the menu stays open |
| `MakeSave`, `PutBack(file)` | A save point; check first that the file still belongs to the open chat |
| `UpdateNow` | Install the latest overlay |
| `SetLink`, `SetCode`, `SetTailscale`, `NewCode`, `RemovePc` | Keep it |
| `RunSync`, `PickParts`, `Chosen` | Only if the folder (and link) is still the open chat's, else close the menu |
| `CopyCode` | Copy it, then `state.copied(worked)` and redraw |
| `AddPc(address)` | Connect in the background, then put the answer in `state.pc_words` and redraw |
| `LinkProject`, `StopLinking` | Begin or end a setup for the project on screen (`Facts::linking`) |
| `AskTask`, `OpenTasks` | Type `quiet::setup()` in that project's main chat; open `quiet::PAGE` |
| `Pasted(text)` | Look for a Fire URL and a token in it. Never keep it, log it or show it |
| `TryLink(project)`, `Unlink(project)` | Send `quiet::TRY` there; forget its token |
| `OpenPage` | A claude.ai page in the browser, a file shown in its folder, never opened |
| `OpenIssues` | The page for ideas and problems (`overlay_model::ISSUES`) in the browser |
| `KeysChanged` | Listen to the keys anew; to none while `state.picking` is set |

The `ui` field for keys takes the presses itself and asks `Host::combo` which are good.
`SavePoint::local` and `Facts::local_now` are wall-clock times: UTC milliseconds plus the offset of that day.

## Where it comes from and goes to

| Here | Other crates |
|---|---|
| `Choices`, `OwnButton`, `Keys` | `actions::Choices` has the same names. `is_auto_sync` / `touched_auto_sync`: `is_auto_sync()`, `set_auto_sync`. `keys.taken`, `keys.typing` come from `platform` |
| `Facts::guess` | `claude::walks`: what walks like it took, for the number, level and helpers chosen now |
| `Effect::MarkIdea`, `Facts::has_picks` | `actions`: `gallery::mark`; whether picks wait for a chat, see "Send my picks" in ACTIONS.md |
| `Linked`, `Linking` | `actions::quiet`: the projects that are linked, and the setup that is open |
| `Facts::past`, `saves`, `Here::has_agents`, `has_claude` | `actions`: `ask::past`, `SavePoint::list`, the two files in the folder |
| `link`, `left_out`, `Part`, `Choice` | `sync`: `url_for`, `left_out`, `Part`, `menu::Choice`. `parse_link`, `is_home` here do what theirs do |
| `Synced` | `folder` as pressed, `menu::menu_words`, and `kept` and `unsafe` of the outcome |
| `Pcs` | `net`: `Pcs`, `Link`; `is_near` when `at` is under 2 minutes ago. `is_code` here is `clean_code` there. `net::Menu` does the same as `act`, use one of the two |

`cargo run -p overlay-menus --features sample --bin menus_sample -- file.png [light] [more]` draws all menus.
