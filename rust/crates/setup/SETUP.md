# overlay-setup

Puts the overlay on a PC, takes it off, and holds the rules for its start and end. A library and a small program.

## The program

| Command | Does |
|---|---|
| `overlay-setup install` | Installs for Claude, or updates by hand. Takes over the C# version |
| `overlay-setup uninstall` | Removes all but the save points |
| `overlay-setup go-back` | Puts the C# version from before back |
| `--dry-run` | With any of them: tells what it would do, changes nothing |
| `--ask` | Install: asks for the AI apps in a window first |
| `--apps claude,antigravity` | Install: for these AI apps, without the window |
| `--no-questions` | Install: starts nothing, adds no Windows task |
| `--from FOLDER` | Install: the folder with `app` and `mod`; else the one the program is in |

It ends with 0 when done, 1 when not, 2 for a wrong command. `Install.cmd`, `Uninstall.cmd` and `Go back.cmd` in `release/` run it.

## The AI apps

`choose.rs` holds the apps and `READY`, the ones that can be connected. `pick.rs` is the window. It only shows with `--ask`: nobody has done a real install through it yet, so `Install.cmd` leaves it out. An app that is not in `READY` is shown, but can't be ticked, and `--apps` does not get past that either.

- **Claude:** its mod, and the Windows task that starts the overlay with it.
- **Antigravity:** Install runs `ClaudeUsage.exe --connect Antigravity`, which does the same as **Connect Antigravity** in the Usage menu. It is ticked by itself only for who connected it before.
- **ChatGPT:** not in `READY`, as nothing reads it yet. Its Codex part has [hooks](https://learn.chatgpt.com/docs/hooks.md), which tell where a chat is saved, but OpenAI says that file's format can change, and each person has to approve the hooks in Codex.

Without a tick nothing is taken away: that is what Uninstall is for.

## Where things are

| Path | What |
|---|---|
| `%USERPROFILE%\UsageButton\app\ClaudeUsage.exe` | The program. The name of the C# version, so its task, link, `Sync` and one-at-a-time rule keep working |
| beside it | `choices.json`, `caps.json`, `sync.json`, `pcs.json`, `limits.json`, `history.json`, `walks.json`, `reports.json`, `todos.json`, `linking-off`, `last-error.txt`, `starts.txt` |
| `app\before-rust` | The C# version whole, with a copy of its settings (`pcs.json` holds the code of My PCs) |
| `%USERPROFILE%\UsageButton\mod` | The mod and its marketplace |

## Taking over the C# version

1. The one in use is the one the Windows task starts, or else the one in `UsageButton\app`. One made with .NET is the C# version.
2. It is ended, and copied to `before-rust`. Only then is anything replaced.
3. In `UsageButton\app` its settings stay where they are. From another folder they are copied; that folder is not touched, and the task then points to `UsageButton\app`.
4. Linking stays as it was. Only a PC with no overlay gets `linking-off`.
5. The new program must still run after 3 seconds. If not, the C# version is put back and started.

`go-back` keeps the settings of now, and takes one from the copy only when it is missing or broken.

## For the app

```rust
let s = overlay_setup::windows::Windows::new()?;      // or fake::Fake in tests
let start = life::Start::of(&args);                   // Usual, Picture, Sample, With, After, Try, Wait
if let Start::Wait(name) = &start { life::wait_for_app(&s, &app, name, || true); return }
if let Start::After(id) = &start { life::after(&s, id) }  // waits for the old one to end
let Some(_one) = life::only_one(&s) else { return };  // keep it until the end, on this thread
if life::begin(&s, &app) { drop(_one); life::start_new(&s, &app)?; return } // it kept falling over: the old one is back
// 20 seconds later: life::stands(&s, &app). At a normal end: life::ended(&s, &app).
```

| | |
|---|---|
| `install(&s, &Options) -> bool`, `uninstall(&s) -> bool`, `back::go_back(&s)` | What the program does |
| `life::hand_over(&s, app)` | After an update: starts the new one. Words to show when that failed; `None`: end now |
| `life::Mistakes::heard(..)` | For each caught panic: writes `last-error.txt`; false at the 20th within a minute, then end |
| `life::Seen::is_on(&s, "claude")` | Whether the app runs, not Claude Code's own program |
| `life::Leaving::is_alone(is_on)` | Every 3 seconds, from 20 seconds after the start: true at the second miss |
| `life::Doing` | `is_busy` (don't quit yet), `holds_up` (Windows shuts down), `restart(waited)` |
| `sample::sample()`, `sample_busy()`, `sample_reset()` | The made-up chats for `--sample` |
| `files::replace`, `files::put_back` | Swap the program safely |
| `find::installed`, `find::claude_code`, `find::antigravity` | |

`System` is the one door to the PC: `windows::Windows` is real, `dry::Dry` only tells, `fake::Fake` lives in a temporary folder and panics on a change outside it. Files are read directly.

**With the net crate:** `update::run` does the update. Use `life::after`, `life::hand_over` and `life::stands` rather than `update::after`, `start_new` and `put_back`: `update::after` deletes the old program before the new one has shown that it works, so `begin` would have nothing to go back to. After `begin` went back, Auto sync would fetch the same bad version again: the app should skip that version.

## Starting with Antigravity

Windows does not write down when Antigravity starts. Looked at on this PC (Windows 11, Antigravity 2.43.1):

- Claude is a Windows app package, and Windows logs each start of those (AppModel-Runtime, event 201). Antigravity has an ordinary installer in `%LOCALAPPDATA%\Programs`, so no such event.
- Security-Mitigations/KernelMode has events that name `Antigravity.exe` around its start, but as a side effect. At 1 of 6 logged starts of Claude the same event was missing, so it can't be relied on.
- "Process Creation" in the Security log is off, and turning it on needs an administrator. So does a lasting WMI subscription.

So, only for who ticks Antigravity in Install, or clicks "Connect Antigravity" in the Usage menu: a link in the Startup folder runs `ClaudeUsage.exe --wait Antigravity`. It shows nothing, looks at the list of programs every 5 seconds, and starts the overlay with `--with Antigravity`. This is one small program that always runs, which the overlay for Claude does not need. Its memory is not measured yet, as the app is not there yet. Whoever wants none of that can start the overlay from the Start menu.

## Releases

`release/release.ps1 -Version 25 -Out <new folder>` builds the programs and makes the folder to hand out, its zip, and `assets` with `overlay-release.json` for Sync. It expects the app crate as `overlay-app`; `-Program` and `-Setup` take finished programs. It signs and uploads nothing.

**Must change in the net crate first:** its `is_name` refuses names that start with a dot, so a release with `mod/.claude-plugin/marketplace.json` and `mod/usage-button-feed/.claude-plugin/plugin.json` in it counts as broken as a whole.

A finished program is not signed, and unlike the C# version it is not built on the PC itself. So Windows may warn about it (SmartScreen), and Smart App Control, where that is on, can block it. Only a code signing certificate solves that. Install writes the program as a new file, so the "from the internet" mark of the zip stays on the handed out copy and is not on the installed one, as with any installer.
