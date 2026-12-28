# Parity with the C# menus

Words, sizes and order are taken from `Buttons.cs`, `Extras.cs` and `Pcs.cs`. "Effect" means that the menu tells the app what to do; the app itself is not written yet.

| Menu | What | Done |
|---|---|---|
| GalleryWalk | Tabs New walk / Past ideas (n); 10 to 100 or a number of your own up to 200; level and its note; styles with tips, none means a surprise; words to add; Remember; Start; where it goes | yes. New here: gallery look, extras, and advanced settings with the helpers of each level |
| Past ideas | Last walk first, count, numbers, "open gallery" or "show file" (effect), tip with the idea, scrolls at 330 | yes. New here: search, a filter by mark, and a click opens an idea to mark it as picked, built or not for me |
| Continue with New | HANDOFF.md, AGENTS.md (or that it is there, with "Adds CLAUDE.md"), how much to do, their notes, focus, button, hint | yes |
| To-do list, a page of the progress report | New, not in the C# version | yes |
| Progress report | New, not in the C# version: structures, extra words, schedule, list of schedules | yes |
| New project | New, not in the C# version: name, what to make, GitHub, the prompt with Reset, where it goes, their notes, button | yes |
| Save points | List with "Today 14:05" or "3 Dec 09:12" and label, Put back asks twice, none yet, rules, Make a save point (effects) | yes |
| Sync | Tabs, new version and Update, Auto sync and its words, link, Leaves out and Choose parts, how it went, Use GitHub's asks twice, left out for safety, Sync now with its two complaints | yes |
| Choice of parts | Two groups, files, New, names, tips, switches, scroll kept, unknown project, never taken, nothing on, cancel | yes |
| My PCs | Words, Tailscale and what it found, code: copy, make, new asks twice; address, Connect, answer, list with remove, this PC | yes |
| My overlay buttons | List with up and change, tip with the prompt, starters, 12 at most, editor with name, 10 icons, prompt, missing words, Save, Back, Delete | yes |
| Keys | Names of own buttons, taken or typing, new keys, off, one key one job | yes |
| Settings | Rows with icon and switch, line between, Show all, the note on keys | yes |
| Half-made button | Kept when the menu closes, else forgotten (`opened`, `has_draft`) | yes |
| Closing a menu | Keeps what stands in a box, as losing the keyboard did (`closed`) | yes |

## Different on purpose

- An app that lacks something (`Caps`) does not show it. Where the C# says "Claude" and means the app, the name of the app shows; "a Code chat" is "a chat" outside Claude.
- A number typed in "Custom" that is one of the usual ones shows as its chip once the box is left; the C# version did that at the next drawing.

## Elsewhere

- Logistics and Usage, and the hover, fold and scroll behaviour: `overlay-ui`.
- "Show more" from `ExtraTests.cs` is about Logistics. The save points, sync, choices and keys files in `ExtraTests.cs` and `KeysTest.cs`: `overlay-actions` and `overlay-sync`. `PcsTest.cs` beyond its menu part: `overlay-net`. `LifeTest.cs` and `FoldTest.cs` check updating and windows, nothing in these menus.
