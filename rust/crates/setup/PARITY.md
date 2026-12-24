# What of the C# setup is here

"Tested" is on the made-up PC of `fake.rs`. Nothing was really installed. `--dry-run` of all three commands ran on a real PC with the C# version in another folder: it found that one through the Windows task, found Claude Code, and changed nothing. So the reading half of `windows.rs` has run. The other half has only been compiled: ending and starting programs, `claude plugin`, adding the task, the links, and the mutex.

## Install

| Behaviour | State |
|---|---|
| Missing files, 64-bit Windows 10 or 11, no Claude Code: same messages | done, tested. The .NET check is gone: it is not needed |
| Finds Claude Code's newest program in the app's folders, or in PATH | done, tested; also `claude.cmd` |
| Ends the running overlay | done, tested; also one in another folder |
| Builds the program | changed: puts a finished one in place. The line says "Putting the overlay in place..." |
| Fresh copy of the mod; validate, marketplace add or update, install, update, list | done, tested |
| Linking off on a new install | done, tested |
| Start menu link, old links removed, no start with Windows | done, tested |
| Windows task from the event log, same definition | done, tested |
| `-NoQuestions` | done as `--no-questions`, tested |
| All closing messages | done, tested |
| No administrator rights | done; the real task and link were not made here |

## Uninstall

| Behaviour | State |
|---|---|
| Ends it, only its own task, plugin and marketplace, links | done, tested |
| Only its own files, `request.json`, `usage-button-feed_*.json`, empty folders | done, tested |
| Save points stay, and it says so | done, tested |

## Program

| Behaviour | State |
|---|---|
| `--sample`: the made-up chats | done, tested. Drawing them is for the app |
| `--picture`, `--with`, `--try` | read from the command line; the rest is for the app |
| `--after`: waits 15 seconds for the old one | done, tested. The old program now goes after 20 good seconds, not at once |
| One at a time, waits 5 seconds, also after a crash | done, tested with the fake; same name as the C# version |
| Mistakes are written down, the 20th in a minute ends it | done, tested. In C# mistakes on other threads end it at once; the app decides that |
| Log off waits only while files are written | done, tested |
| Closes with its app after two misses; Claude Code does not count | done, tested |
| Restart after an update waits for work, menus, a half made button | done, tested |
| Old program back when a new one can't start | done, tested; new: also when it starts and falls over three times |

## New

Taking over a C# install, `go-back`, `--dry-run`, `--antigravity`, `Go back.cmd`: done, tested. Linux: a design only.

## LifeTest.cs

| Check | Here |
|---|---|
| A new version does not hold the old one's open port | not ported: it needs a real program to start. `windows.rs` starts through the shell for this |
| The test itself opens no window | not needed: no program is started |
| Odd letters in the user name; short form of the folder | `all tests run in such a folder`, `short_names` |
| A locked file, and the next try | `a_locked_file`, `a_file_windows_holds` |
| A second try while the old one still runs; nothing left beside it | `a_file_windows_holds` |
| A new one that can't start: the old one is put back | `an_update_that_cannot_start`, `a_file_windows_holds` |
| No answer or nothing new; cleaned up | in the net crate, which does the update |
| Counts as the Claude app only when it is; asked again; ended | `counts_as_the_app_only_when_it_is` |
