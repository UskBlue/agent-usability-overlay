# What the overlay can show for Antigravity

Hooks tell of each chat, its folder, its helpers and whether it works (`src/notes.rs`). Google's own command `agy usage --json` tells the limits (`src/usage.rs`). The app's key and local server are not used: see [docs/ANTIGRAVITY.md](../../../docs/ANTIGRAVITY.md). Neither the hooks nor the command were **tried in the real app** yet.

| Feature of the Claude overlay | Antigravity | How, or why not |
|---|---|---|
| 5-hour and weekly limit, when they reset | Yes, with Google's CLI | The form of the answer is not documented. An odd answer means no limits |
| Limits per group of models | New | The fullest group stands for each kind; the others follow as "Weekly, Gemini Models". `groups()` has them all |
| Limits after a restart | Yes | `remember_in(file)` |
| "Full around" | Yes | Only with a 5-hour limit |
| Tokens: 24 hours, window, total | Yes | From the transcripts of chats used since connecting |
| Percent for each chat | Yes, an estimate | Only with a 5-hour limit, and from the first window that began after connecting (`is_partial`). Weights for fresh, cached and written tokens are assumed: 1 : 0.1 : 6, the same for all models |
| Title | The first words of the first request | The app's own titles are not told |
| Project and its folder | Yes | The chat's folder |
| Helpers count for their chat | Yes | From `rootConversationId` |
| Copied chats count once | Yes | If the copy keeps its rows as they were; not seen |
| Working | Yes | From the hooks, for up to 15 minutes without a sign |
| Waiting for you | **No** | No hook tells it |
| What it is doing | Partly | The last tool call's own words. No list of agents and background tasks |
| "Last request" and its cost | Yes | |
| Tokens of a summary when a chat gets too long | **No** | Not known if the transcript has them |
| Files changed | Probably | From the tool calls in the transcript. No real one was seen. Changes by commands do not show |
| Made or changed | Estimate | From the file's own date |
| Chat on screen | **No** | The hooks do not tell it |
| Prompts, own buttons and new chats | **No** | The terms do not say whether that is fine. Own buttons copy their words |
| Stop at a max | Built, **never tried in the app** | `hook_files`: a plugin with a `PreInvocation` hook, put in place by `connect` |
| Other PCs | Not here | The `others` lists are ignored, as `Provider` allows |

Assumptions, each in one place: `input_tokens` has the cached ones in it (`INPUT_HAS_CACHED`), and the weights (`WEIGHT_*`), both in `src/transcript.rs`.
