# The overlay in Rust

The first overlay was written in C#: it is in the history of this project, up to commit `c0e0591`. This one keeps **every feature** of it, for Windows and Linux, and for Claude and Antigravity.

| Crate | Holds | From |
|---|---|---|
| `model` | Chats, limits, prices, times, the `Provider` trait | `ClaudeUsage.cs` 31-200 |
| `claude` | Reads Claude's chats and limits | `Reader` |
| `antigravity` | The same for Google Antigravity | new |
| `sync` | Getting another GitHub project into a chat's folder, and choosing its parts | `Extras.cs` `Sync` |
| `actions` | Save points, settings, own buttons, keys as data, GalleryWalk, Continue with New, prompts to a chat | `Extras.cs`, `Buttons.cs` |
| `net` | My PCs (Tailscale and by hand), the overlay's own updates | `Link`, `Pcs.cs`, `Update.cs` |
| `titlebar` | Reading the icons and chat name in the title bar, and when to look again | `Look.cs` |
| `platform` | Finding and following the app's window, the overlay's own windows, keys, the snap bar | `Win`, `Snap`, `Bar`, `Keys` |
| `ui` | The drawing engine, the bar, the Usage and Logistics lists, folding | `Theme`, `Draw`, `Fold`, `Bar` |
| `menus` | All other menus, built with `ui` | the `Menus` classes |
| `setup` | Install, uninstall, starting with the app, the mod, making a release folder | `files/*.ps1`, `Program` |
| `app` | Puts them together | `Bar`, `Program` |

Rules: only edit your own crate; `model` changes go through the lead. Files the C# version wrote keep their names and formats, so settings carry over.
Tests never touch the installed overlay, real chats, real settings or the internet. Few dependencies. Nothing is dropped silently: list it in the crate's `PARITY.md`.
