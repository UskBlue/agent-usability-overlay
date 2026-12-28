# Compared with the C# version

Done means: ported, with a test. "Same bytes" was checked against the C# code itself, run on the same input.

| Behaviour | State |
|---|---|
| Save points: names, places, left-out list, last 8, half-made ones cleared, 100 MB and 1 GB limits, skipped folders | Done. Each version put back what the other saved. Since then older ones are smaller (`shrink`): versions before this only see the whole zips |
| Putting back: saves first, undo, read-only files, times, swapped files and folders, damaged bytes, files in use, links, odd and long names, cloud files | Done |
| Never a drive, home, system folder or the save points | Done |
| Paths that leave the folder, short names (`CLAUDE~1`), devices, streams | Done |
| Settings files: `.old`, waiting for a locked one, cut-off ones | Done. Each version read the other's choices.json |
| Choices, own buttons, hidden parts, Auto sync kept only when touched | Done |
| Keys: names, first ones, rules, names of the first version | Done. Taking them from the system is the platform crate's |
| GalleryWalk | New here: the page is ready-made, see `gallery`. `ask::walk` is only for when it can't be put in place |
| AGENTS.md/CLAUDE.md, "Continue from" words, HANDOFF.md | Done. Same bytes |
| Past ideas | Done |
| Courier and the wait for the mod | Done. The mod itself was not run |
| The link of a new chat | Done. `!*'()` are escaped too; it reads the same. Opening it is the ui's |
| Whether the version on GitHub is newer (CheckTest) | Done in `newer`. The reading, and CheckTest's two looks at the real GitHub, are the net crate's |
| Rules of the menus | Done in `menu`, see ACTIONS.md |
| Sync, with PartsTest and its part of the other tests; `Update.IsHome`, `IsOurs` | Not here: `crates/sync` |
| MineTest's cut-off sync.json and pcs.json, `IsTyping`, usage list and pictures | Not here: sync, net, platform, ui |
| `Ask.Whole` (half an emoji in a link) | Not needed: Rust text can't hold one. In JSON files, a mark stands for it |
| `GC.Collect` and GuardTest's memory limits | Not needed; memory was not measured |

## Done differently, on purpose
- A zip whose file is longer than it says is damaged. The C# version unpacked it all, whatever its size.
- `/\pc\share` as the page of an idea is refused: the C# version turned it into the name of another PC and asked that PC.
- Settings are swapped in by one rename, so there is no moment without the file.
- One key, one job also when the file is read: a first choice gives way to one the person picked for something else.
- A prompt longer than the mod takes (6000 letters) fails at once, not after 12 seconds.
- "Adds CLAUDE.md" is not said when `.claude/CLAUDE.md` is there, as nothing is added then.
- A folder that is a link to the whole home or a system folder is no project either.
- A path over 260 letters is saved, not refused. A settings folder that is not there is not waited for (3 seconds in C#).
- `Ctrl+Alt+44` in a settings file is no key.

## Linux
Written, but not compiled or run there. Big and small letters tell files apart, names like `a:b` are fine, a file's mode is kept, pipes are left out. The folder's sum is of the path as it is.
The mod reads `USERPROFILE` and a path with `\`, so on Linux it never sees a prompt: it needs a small change first.
