# What the overlay can show for Antigravity

**The server is off**, as it needs the app's key: see [docs/ANTIGRAVITY.md](../../../docs/ANTIGRAVITY.md). Without it, hooks tell of each chat, its folder and its helpers, and whether it works (`src/notes.rs`); no limits, percents or titles, and only chats used since the plugin is there. The table tells what `with_key` gives. The hooks were **never tried in the real app** yet.

Seen on version 2.43.1. "Server" is the app's local one, which only answers while the app runs.

| Feature of the Claude overlay | Antigravity | How, or why not |
|---|---|---|
| 5-hour and weekly limit, when they reset | Yes, from the server | `RetrieveUserQuotaSummary` is not documented. An odd answer means no limits. Only the weekly one was seen; how a paid plan names its 5-hour one is guessed widely |
| Limits per group of models | New | The fullest group stands for each kind; the others follow as "Weekly, Gemini Models". `groups()` has them all |
| Limits after a restart | Yes, with `remember_in(file)` | Without it they are only in memory |
| "Full around" | Yes | Only with a 5-hour limit |
| Tokens: 24 hours, window, total | Yes | From the transcripts, also without the server |
| Percent for each chat | Yes, an estimate | Only with a 5-hour limit. Weights for fresh, cached and written tokens are assumed: 1 : 0.1 : 6, the same for all models |
| Title | Yes, from the server | Without it, the first words of the first request |
| Project and its folder | Yes, from the server | Without it the chat goes under "Chats" |
| Helpers count for their chat | Yes, from the server | Without it an agent's chat is a row of its own |
| Copied chats count once | Yes | If the copy keeps its rows as they were; not seen |
| Working | Yes, from the server | A chat whose helpers alone still run shows as idle |
| Waiting for you | **No** | The server only tells idle, running or cancelling. A hook in Antigravity might tell |
| What it is doing | Partly | The last tool call's own words. No list of agents and background tasks |
| "Last request" and its cost | Yes | |
| Tokens of a summary when a chat gets too long | **No** | Not known if the transcript has them |
| Files changed | Probably | From the tool calls in the transcript. Their names come from the app's own files; no real one was seen. Changes by commands do not show |
| Made or changed | Estimate | From the file's own date |
| Chat on screen | By the window's name | `known` has the titles for `Snapshot::show`. The app's files do not tell which chat has the focus |
| Chat's saved file, link | File yes, link not known | `app_id` is the conversation's id |
| Prompts and own buttons in a chat | Built, **never tried** | `send_message`; off until `allow_prompts` is set |
| New chat | Built, **never tried** | `new_conversation`, by the documented call |
| Stop at a max | Built, **never tried in the app** | `hook_files`: a plugin with a `PreInvocation` hook, put in place by `connect` |
| Other PCs | Not here | The `others` lists are ignored, as `Provider` allows. The net crate can send this snapshot |

Assumptions, each in one place: `input_tokens` has the cached ones in it (`INPUT_HAS_CACHED`), and the weights (`WEIGHT_*`), both in `src/transcript.rs`.
