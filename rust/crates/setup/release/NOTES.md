<!-- Version 30 -->
- **Claude and Antigravity each have their own overlay.** Both show at once, each on its own app. Your own buttons, shortcuts and order are shared. Chats, limits and maxes stay apart.
- **Progress reports your way.** Write your own prompt, pick any time from 1 minute, and choose when a report waits for your limit. In a Claude project the overlay now keeps the time itself: it writes the line for you when that chat is on screen and its box is empty. A schedule that version 29 made can still be stopped in the menu.
- **Long prompts on your own buttons**, up to 20,000 letters. In a Code chat, a long one goes along as a text file.
- **"Sent to Claude" only when it was.** After you stopped a Code chat, one of your own buttons could say so while Claude Code had refused the words. Now they are copied for you to paste.
- **Sending with a token is gone.** The overlay deletes the token it kept on your PC. If you had set this up, you can also delete the scheduled task "Overlay button: ..." in Claude.

**Do you have version 26, 27, 28 or 29?** Press **Sync**. With Auto sync on, it comes by itself when you open Claude.

**Do you have version 25 or older?** Those can't get this one with Sync. Open the Start menu, type `cmd`, press Enter, and paste this line once. Your settings are kept, and after that Sync works:

```
powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
```

**To install:** download `agent-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app. Windows may warn about an unknown publisher, because the program has no paid certificate.

Not there yet: Google Antigravity passed its tests, but connecting it and reading its limits have not been tried in the real app. New project finds Claude's form by its English names, so with Claude in another language it copies the prompt instead. No Linux.
