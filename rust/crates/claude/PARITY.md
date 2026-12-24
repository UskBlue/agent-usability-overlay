# Parity with `Reader` in `ClaudeUsage.cs`

| Behaviour | State |
|---|---|
| Tokens of a chat in 24 hours, in the 5-hour window and in all, and their cost | done |
| Repeated reply ids: the last usage counts, in the place of the first | done |
| Copied chats: each reply counts once, for the oldest file; totals stay whole | done |
| Helpers (`subagents`) count with their chat, also when only they are at work | done |
| Summaries: as much as the last reply before them, and 15,000 | done |
| Asides, `isMeta` lines and helpers' news do not begin a request; "Last request" line | done |
| Half-written lines, truncated and rewritten files, empty and odd rows, `\r\n` | done |
| Halves of surrogate pairs, invalid UTF-8, bare control characters, deep rows, a key told twice | done |
| Locked or unreadable files keep their last count | done |
| A file that looks unchanged is not opened, but every fifth read | done |
| Names: the app's, the person's, Claude's own; "Untitled chat", "New chat" | done |
| Claude projects, worktrees, folders with one name, chats with no folder | done |
| App folders: `Claude-Data`, roaming, `Packages\Claude_*`, looked up each minute | done |
| Live activity from the usage mod, chats at work before their first reply | done |
| Limits: newest reading, none from the future, kept in `limits.json` | done |
| Forecast and `history.json` | done |
| Percent by cost, half-even rounding, colours, order, chat on screen, known chats | done |
| Files made or changed in 24 hours | done |
| Lists of other PCs, old versions among them (`Pcs.Merge` is the net crate's) | done |
| `Answer` for other PCs | done, as `answer` |
| `IsShared` | not here: it is about `Link` and `Pcs`, so for the net or app crate |
| `Tidy`, `loose`, `Word` | not needed: they were for .NET's memory and lack of a byte search |
| Clearing the time zone's cache each minute | not needed: all times here are UTC. Whoever shows local time must see to it |

## On purpose not the same

- A line of 32 MB or more is passed over once, with its end. C# then read the whole file again each time, and looked at the line's end as a line of its own.
- A file in Temp or `.claude` stays off the list of files also when its path is written with `/`. C# only knew `\`, and showed it.
- Times are whole milliseconds; C# had ten-thousandths of one.
- `resetsAt` for other PCs is the same moment with the same number of decimals. With no limits known, `limitsAt` is 0, not the year 1.
- A background task in the mod's file that is no text is shown as JSON; C# showed .NET's name for it.
- On Linux paths keep their `/` and capitals count in them; `/tmp/` is left out of the files like Temp.

## Not tried

- Nothing was run or compiled on Linux.
- Dates in forms that .NET takes and `model::time::parse` does not, such as `12/24/2026`. Claude writes ISO dates only.
