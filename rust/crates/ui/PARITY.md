# overlay-ui next to C#

Done unless it says otherwise. The other menus (GalleryWalk, Continue with New, Save point, Sync, own buttons, keys, settings, My PCs) are in crate `menus`.

| C# | State |
|---|---|
| `Theme`, colors, light and dark | done |
| Usage button: "Usage", "~22%", "n waiting", "Fresh 5 hours" with the ring that unwinds once, still light while a chat works | done |
| Logistics button, red dot, tips | done |
| Middle row, own buttons, plus; Sync and dots; tips; words at the dots when a button is hidden; without words when tight | done |
| Usage list: limits, even pace, when full, "Limits read .. ago", projects that fold out, chats, other PCs, old version, notes, keeps its place | done |
| Logistics: shared files, all files, "Show more (n)" / "Show less" | done |
| Folding: slides down 14 in 170 ms, fades in 150 ms, usage bars grow in 380 ms, at once when Windows has animations off | done |
| Folding: where the menu goes, quick clicks, click outside, keyboard | in crate `platform`; here only that every click gives one action |
| Scrolling, scroll bar, menus higher than the screen | done |
| Text fields, number field, key boxes, check box, switch, chips, tabs | done |
| Menu of the right mouse button | done, in the overlay's own look instead of Windows' |
| Right mouse button in a text box: Cut, Copy, Paste | done, in the overlay's own look; drawn inside the menu's own window (`popup.rs`) |

## Other than C#, on purpose
- Emoji have colors; WPF drew them in one color.
- Tips and the right mouse button's menu follow the light or dark theme.
- A button looks pressed while held. A click counts when it is let go on the same action.
- A list at its end hands the wheel on to the panel around it.
- A field is left on a click anywhere else.
- For Antigravity "Code" is left out of three sentences, up to 8 limits show, and the note at the end is that they are chats used since Antigravity was connected. Its Usage menu begins with the app's name, and has "Connect Antigravity" and "Disconnect Antigravity"

## Not done
- No access for screen readers (UI Automation): the tree has the words and actions, but nobody tells them to Windows. WPF gave some of it by itself.
- Some family emoji show only a part of their picture: their newer color format (COLR v1) is not read.
- Input methods: the caret's place is given and finished words are taken; half-typed words are not shown in the field.

## Tests
FoldTest, GlowTest, ProjectTest (list), FlickerTest and ExtraTests ("Show more"): the parts about drawing are in `src/tests.rs`. LifeTest has no part about drawing. The placing, focus and window parts of FoldTest and FlickerTest need windows and belong to `platform`.
