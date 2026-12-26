# Antigravity: what the overlay may read

An open question, written down on 26 December 2026. This is a reading of the terms, not legal advice.

## The question

The Antigravity app leaves a key on the PC (`csrfToken`, in `~/.gemini/antigravity/daemon/*.json`). With it, the overlay can ask the app's own local server for the limits, the titles of the chats, their projects and whether they are working.

[Google's Antigravity terms](https://antigravity.google/terms), section 6, forbid the use of "entitlements or credentials (such as OAuth tokens) provided by the Antigravity service" in other software, outside the official app. They don't say whether a local key, used on the same PC and only to read, counts as that. Access to Antigravity can be suspended for breaking them. The terms say this does not touch the rest of the Google account.

## What was decided

**The key is off.** The code for it is still there and still tested, but the overlay never calls it.

In its place the overlay uses hooks, which the terms name as an allowed way to add to Antigravity:

- Nothing is put in Antigravity until the person clicks **Connect Antigravity** in the Usage menu. That adds a plugin in `~/.gemini/config/plugins/usability-overlay`, and the small helper that starts the overlay with Antigravity. **Disconnect Antigravity** takes both away, and so does Uninstall.
- At the start of a chat, before each call of a model and at the end, Antigravity runs the overlay's program and tells it which chat it is, its folder, and where its transcript is. The overlay keeps that in a small note of its own. What the person typed is not kept in it.
- The overlay reads only the transcripts it was told of, and only after a hook told something new.

| | With hooks, now | With the key |
|---|---|---|
| Tokens, projects, files changed, working | yes, for chats used since connecting | yes, for all chats |
| Limits, percents, a max for a chat | no | yes |
| The app's own titles, so which chat is open | no, the first words of the first request | yes |
| Save point and a project's own Sync | hidden, as they need the open chat | could be shown |

## Still not certain

- [A reply on Google's forum](https://discuss.ai.google.dev/t/tos-clarification-may-a-local-codex-mcp-bridge-use-agentapi-with-antigravity/184590) says that polling of local conversation state and transcripts by other tools is restricted under section 6. Its writer is not marked as Google staff, and neither the terms nor the [FAQ](https://antigravity.google/docs/faq.md) say this in those words. The overlay does not poll them, but it does read them after a hook. If Google says that is not allowed either, only the working state and the project can stay, as the hooks tell those themselves.
- Others asked about reading limits, without an answer from Google that settles it: [178823](https://discuss.ai.google.dev/t/178823), [201373](https://discuss.ai.google.dev/t/201373), [203779](https://discuss.ai.google.dev/t/203779).

## How to find out

1. Ask on [Google's Antigravity forum](https://discuss.ai.google.dev), and wait for an answer from someone marked as Google staff. Other replies are only opinions.
2. Ask the same through the support or feedback in the Antigravity app, to have an answer in writing.
3. Keep the link to the answer here, before anything is turned on.

A question that can be sent as it is:

> I use a small open-source overlay on my own PC that shows my Antigravity usage. It sends no prompts and nothing leaves the PC. Under section 6 of the Antigravity terms, on a personal plan:
> 1. May it read my remaining quota from Antigravity's local server (RetrieveUserQuotaSummary), with the csrfToken that the app stores on my PC?
> 2. May a plugin's hook tell it the transcriptPath, and may it read that transcript to count tokens?
> 3. If not, is there a supported way to show my own quota in another app?

## To turn the key on later

Only after a yes to the first question:

1. In `rust/crates/app/src/outside.rs`, `real`: add `.with_key().remember_in(folder.join("antigravity-limits.json"))` to the `AntigravityReader`.
2. In `rust/crates/app/src/core.rs`, `caps`: show `saves` and `projects` for Antigravity too, as the open chat is then known.
3. In `rust/crates/ui/src/lists.rs`, `usage`: change the line that says limits can't be shown.
