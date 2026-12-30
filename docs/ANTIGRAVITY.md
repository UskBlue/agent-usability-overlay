# Antigravity: what the overlay may read

This is a reading of the terms and of an answer on Google's forum, not legal advice.

## What was decided

**30 December 2026.** Usk asked on Google's Antigravity forum and got an answer. Its writer has the forum rank "Regular", so it may not be from Google staff, and it says itself that nobody can approve a specific setup beforehand. The overlay follows it:

| Asked about | The answer | What the overlay does |
|---|---|---|
| **Chats:** hooks and the local transcript | Plugins and hooks are named as allowed in section 6 of [the terms](https://antigravity.google/terms). Reading your own transcript this way uses no credentials of Antigravity | On, once a person connects Antigravity |
| **Limits:** the app's local server with its `csrfToken` | Not a documented interface, so it can't be confirmed. Use `agy usage --json` | The code for the server and the key is **gone**. The command is used |
| **Prompts:** a button that writes in the open chat | Plugins are allowed, but the terms say nothing about this. The documented ways are `agy -p` and ACP | Off, and not built. Own buttons copy their words |
| **Window:** reading the title bar | Not covered by the terms. It touches no credentials and changes nothing in the app | On, as soon as the overlay sits on Antigravity |

A test, `nothing_of_the_key_is_left`, fails when the key or the server comes back in the reader.

## Chats

- Nothing is put in Antigravity until the person clicks **Connect Antigravity** in the Usage menu, or asks for it in Install. That adds a plugin in `~/.gemini/config/plugins/usability-overlay`, and the small helper that starts the overlay with Antigravity. **Disconnect Antigravity** takes both away, and so does Uninstall.
- At the start of a chat, before each call of a model and at the end, Antigravity runs the overlay's program and tells it which chat it is, its folder, and where its transcript is ([hooks](https://antigravity.google/docs/hooks)). The overlay keeps that in a small note of its own. What the person typed is not kept in it.
- The overlay reads only the transcripts it was told of, and only after a hook told something new.

## Limits

- The overlay runs [`agy usage --json`](https://antigravity.google/docs/cli/commands/usage), from Google's own Antigravity CLI, version 1.5.22 or newer. It calls no model. The person installs that CLI and signs in there; the overlay does neither, and sees no key.
- It looks for `agy` in `%LOCALAPPDATA%\agy\bin` and then in PATH, and only once Antigravity is connected.
- It asks at most once a minute, after a chat ended its turn. Otherwise every 5 minutes while chats are used, and every 30 when none is. After a failure it waits longer each time, up to an hour.
- Google does not document the form of the answer. `limits.rs` follows what others saw, and passes over what looks odd. It was **not tried on a real account** yet.

## What does not show

- The app's own titles, so also not which chat is open. A chat has the first words of its first request as its name.
- Save point and a project's own Sync, as they need the open chat.
- Chats from before Antigravity was connected. As those used a part of the limit too, the percent of each chat, and a max in percent, begin to count with the next reset. Tokens count at once.
