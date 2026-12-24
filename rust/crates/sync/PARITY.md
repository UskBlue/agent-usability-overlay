# Sync: the C# version and this one

"Done" has a test here, unless it says otherwise.

| Behaviour | |
|---|---|
| Links: with or without https, www, .git, a branch, ?, #; escaped signs in a branch; others refused | done; 26 odd ones compared with the C# version |
| `sync.json`: same names, order and signs; `.old` read when the file is not whole; waits while it is in use; written beside, then swapped in | done, compared byte for byte (waiting has no test) |
| Records without parts, from earlier versions: asks once | done |
| Same project written another way keeps its record; another project starts afresh; an empty link takes it away | done (the last has no test) |
| Files sorted into parts; skills, agents and commands start off; asked before anything is written; asked again for new parts | done |
| What is left out stays as it is, also when removed on GitHub; wanted again: all of it comes | done |
| Never taken: `.claude/settings*.json`, `.claude/hooks`, `.mcp.json`, `.git` | done |
| Files the person changed or deleted stay; "Use GitHub's" takes them, but only when the save point has them | done |
| Removed on GitHub: goes when unchanged, with folders that are empty then | done |
| Save point first, only when something will be written; none, then nothing changes | done, as a function from outside |
| Looked at again after the save point, right before writing | done |
| Paths outside, other names for a file (dots, spaces, `CLAUDE~1`, `:`, `\`, `nul`), links and junctions | done; 29 names compared with the C# version |
| Never in a drive, the home, Windows, Program Files or the save points | done |
| Over 1 GB unpacked, broken, damaged or empty archives; names Windows can't use | done |
| Files in use, read-only ones: counted, the rest goes on | done |
| Room on the disk taken first; a new file that fails halfway goes away | done, no test |
| Folders that use Git: a prompt for Claude, with what to leave out and what to ask about; private projects | done, the prompt compared with the C# version |
| Words and choices of the menu | done, see SYNC.md; drawing is for the menus crate |
| The download itself, with its 300 MB, 20 seconds and troubles | not here: net crate |
| `GC.Collect` after a sync | not needed |

## Different on purpose
- A drive link or junction to the home counts as the home. C# only looked at the name.
- A link put in while the save point is made is seen: links are looked for again before each write and delete.
- What is unpacked is counted, not only what the zip says of itself.
- A removed file whose folder can't be removed, as when it is open in a terminal, is no longer counted as failed.
- A project folder's long name is cut between letters in the prompt, never inside an emoji.
- A link changed while a sync runs: that sync's record is dropped, as in C#. No link at all gives words, where C# failed with an exception in `Look`, `Words` and `Choose`.
- A missing `sync.json` in a missing folder is not waited for (3 seconds in C#).
- When a zip holds the very same name twice the last one counts, in C# the first.

## On Linux
Two names that differ in capitals are two files, and names only Windows can't use are fine. This part compiles, but was never run.
