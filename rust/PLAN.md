# The overlay in Rust

For Claude and Antigravity, on Windows. Linux is not there yet. The first overlay was written in C#: it is in the history of this project, up to commit `c0e0591`.

| Crate | Holds |
|---|---|
| `model` | Chats, limits, prices, times, the `Provider` trait |
| `claude` | Reads Claude's chats and limits |
| `antigravity` | The same for Google Antigravity |
| `sync` | Getting another GitHub project into a chat's folder, and choosing its parts |
| `actions` | Save points, settings, own buttons, keys as data, GalleryWalk, Continue with New, prompts to a chat |
| `net` | My PCs (Tailscale and by hand), the overlay's own updates |
| `titlebar` | Reading the icons and chat name in the title bar, and when to look again |
| `platform` | Finding and following the app's window, the overlay's own windows, keys, the snap bar |
| `ui` | The drawing engine, the bar, the Usage and Logistics lists, folding |
| `menus` | All other menus, built with `ui` |
| `setup` | Install, uninstall, starting with the app, the mod, making a release folder |
| `app` | Puts them together |

## Rules

Each of these has a reason that still holds. A remark that was made once is not a rule: don't add it here, or as a comment, unless the maker says it should last.

- A feature gets its own branch from main, with tests, and is merged when they pass.
- Tests never touch the installed overlay, real chats, real settings or the internet.
- Settings and lists of older versions still work: they lie on people's PCs, and version 25 and older were written in C#. Only the code that reads or replaces those needs to know of them.
- Few dependencies.
- A comment tells what the code can't: a limit from outside, or a reason. Not what an earlier version did.

`crates/model/tests/rules.rs` checks what can be checked of this. `GAPS.md` lists what is missing.
