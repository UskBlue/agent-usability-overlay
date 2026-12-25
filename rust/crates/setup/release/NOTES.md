<!-- Version 27 -->
- **New project** is a new button. It opens a new chat with a ready-made prompt that keeps the work sorted: each task in its own named thread and, if it goes on GitHub, a branch with tests for each feature. Under the arrow you say what you want to make and where it starts. The shortcut is Ctrl+Alt+P, and you can hide the button in Settings.
- **The Sync menu shows which version you have.** The GitHub logo beside it opens the page where you can send in ideas and report problems.
- **Cut, copy and paste with the right mouse button** in the overlay's text boxes.

**Do you have version 26?** Press **Sync**. With Auto sync on, it comes by itself when you open Claude.

**Do you have version 25 or older?** Those can't get this one with Sync. Open the Start menu, type `cmd`, press Enter, and paste this line once. Your settings are kept, and after that Sync works:

```
powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
```

**To install:** download `agent-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app. Windows may warn about an unknown publisher, because the program has no paid certificate.

Not there yet: The New project prompt has not been tried in a real chat. Google Antigravity is only partly tried. Stopping a chat at its max passed its tests, but has not been tried in a real chat. No Linux.
