# Compared with the C# version

Done means: here, and with a test. "C#" after it: was also tested against the C# version itself, while that was still here.

## Link (Tailscale)

| Behaviour | |
|---|---|
| Port 47823; the list as plain UTF-8, then the line is closed; nothing is read from who connects | Done, C# |
| Listens on this PC's Tailscale address alone, and no other program can share the port | Done |
| Answers only PCs of the same Tailscale user, with Windows, without tags; twins and nameless ones told apart | Done, C# |
| Off switch as a file; switched off: no answers, lists gone, none comes in | Done |
| 3 s to take the list, 2 s to connect, 8 s for a whole exchange, 1 MB at most | Done |
| Asks Tailscale each minute, each 5 minutes once nothing changes, and at once on another network | Done; the notice from Windows itself was not tried |
| Tailscale's answer makes no sense: nobody is let in | Done |
| A broken listener starts again; resets in line do not end it | Done |
| `tailscale status --json` without a window, ended after 10 s | Done with a stand-in; the real one was not run |

## Pcs (by hand)

| Behaviour | |
|---|---|
| Port 47824, framing, both sets of random bytes, keys, AES-256-CBC, HMAC-SHA256 | Done, C# |
| Constant-time comparison, replay protection, 1 MB at most, 8 s at most, 3 lines per address and 8 in all | Done |
| Whoever has no code gets 32 random bytes and nothing else | Done |
| Codes: made, cleaned, shown in fives; another code cuts everybody off | Done, C# |
| Addresses cleaned; ten PCs at most; not itself; names without hidden signs, at most 40 long | Done, C# |
| All asked at once; one that is off keeps its list for a day; at most 20 lists from who asks | Done |
| Renamed and removed PCs | Done |
| `pcs.json`, with `.old` beside it, safe when held or cut off | Done, C# reads it and the other way round |
| `Clean`, `Merge`, the list this PC sends | Done, C# |
| This PC's addresses | Done; only looked at whether it fails |
| The menu | What clicks do: done. Drawing: ui crate |

## Update and downloads

| Behaviour | |
|---|---|
| `IsHome`, `IsOurs`, `Sync.Parse`, `Number` | Done, C# |
| `IsNewer`, `HasAnswer`, `ReadPublished` | Done; GitHub itself was not asked |
| Download of a project's zip: 300 MB at most, 20 s, the same words when it fails | Done, against a stand-in |
| Build on the PC | Replaced by release files with a signed manifest. **Nothing can be updated until there is a key: see NET.md** |
| Replace, with the old one stepping aside; put back; start of the new one; clear away | Done |
| The mod moves along when it is installed | Done |
| A temporary folder to build in | Not needed: all is checked in memory |

## On purpose not the same

- The code is looked at once more just before the answer goes out. In C#, one changed at that very moment still gets the old list sent.
- A PC renamed only in capitals keeps its list. In C# it is gone until the next turn.
- A PC in Tailscale whose tags are not a list counts as tagged. In C#, an empty object there does not.
- Redirects are followed only to GitHub's own addresses, over https, five at most. C# follows any.
- A download shorter than announced counts as cut off.
- An object where a list belongs counts as empty. In C# it makes chats without a name.
- Hidden signs in names are a set list, not all of Unicode's `\p{C}`: signs that Unicode has not given out stay.
- JSON: numbers like `1-` are not taken, and `/Date(5)/` stays text.

## Tests that belong elsewhere

- LinkTest: the switch in the drawn menu, and drawing with odd lists (ui). That odd lists become harmless ones is tested here.
- PcsTest: the same lists through the Reader, also after a restart, and an older version's share of the cost (claude); the drawn menu (ui).
- UpdateTest: the link and Auto sync in the Sync menu, and their settings (ui, actions). "Real GitHub: nothing newer there" was left out: tests stay off the internet.
