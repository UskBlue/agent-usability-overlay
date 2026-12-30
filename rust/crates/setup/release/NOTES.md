<!-- Version 29 -->
**Please note: this version still has bugs.** We are working on fixing them, to make the interface properly usable again. If something goes wrong, tell us on the [issues page](https://github.com/UskBlue/agent-usability-overlay/issues). One we are looking into, not confirmed yet: after you stop a chat, one of your own buttons may say "Sent to Claude" while nothing arrives.

- **A to-do list in Progress.** Claude writes the list for a Code chat once, and after that only names what is done. **Ask what's done** checks it, and **Tell only what's new** makes a schedule ask just that. This uses less of your limit than whole reports.
- **Reports on a schedule in Claude projects.** Start one from a project's main chat and Claude keeps the schedule itself, once an hour at most.
- **Your buttons, your order.** Drag the buttons in the title bar to any place. **Icons only**, under the three dots, takes the names off them.
- **GalleryWalk works in Claude projects.** You can comment on every idea and drag what you chose into the order it should be done in. **Send my picks** sends by itself.
- **Smaller save points.** Older ones keep only what was different, so please don't delete single files in "Claude save points": older save points need the newer ones. Version 28 and older can't put those smaller ones back.
- **Google Antigravity, the documented way.** Click **Connect Antigravity** in the Usage menu to see your chats and their tokens. For your limits you also need [Google's Antigravity CLI](https://antigravity.google/docs/cli/install), version 1.5.22 or newer, with you signed in to it once.

**Do you have version 26, 27 or 28?** Press **Sync**. With Auto sync on, it comes by itself when you open Claude.

**Do you have version 25 or older?** Those can't get this one with Sync. Open the Start menu, type `cmd`, press Enter, and paste this line once. Your settings are kept, and after that Sync works:

```
powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
```

**To install:** download `agent-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app. Windows may warn about an unknown publisher, because the program has no paid certificate.

Not there yet: Google Antigravity passed its tests, but connecting it and reading its limits have not been tried in the real app. New project finds Claude's form by its English names, so with Claude in another language it copies the prompt instead. No Linux.
