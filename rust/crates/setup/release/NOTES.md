<!-- Version 28 -->
- **New project makes a real project now.** It fills in Claude's own form for you and starts the first chat. Your rules go into the project's context as "Project rules.md", and Claude is asked to save them as its instructions. The prompt shows in the menu, so you can change it, and **Reset** brings the default back. The mouse pointer jumps for a moment while it drops the file in the form.
- **Progress** is a new button. It asks the open chat for a progress report in plain words, with a structure you choose. In Code chats it can ask again by itself, every so many minutes, hours or days. In the main chat of a Claude project it asks once. The shortcut is Ctrl+Alt+R, and you can hide the button in Settings.
- **GalleryWalk is much bigger.** The gallery page is ready-made, so Claude only writes the ideas. You can sort them, pick, turn ideas down, add notes and set the build order, and **Send my picks** puts them in the chat. Past ideas keeps every old idea, with a search and marks. After your first walk, the menu also guesses what the next one will take of your limit.
- **Every button's menu can be moved.** Drag it by the small handle at its top. It stays open where you drop it, until you press its cross or its button.

**Do you have version 26 or 27?** Press **Sync**. With Auto sync on, it comes by itself when you open Claude.

**Do you have version 25 or older?** Those can't get this one with Sync. Open the Start menu, type `cmd`, press Enter, and paste this line once. Your settings are kept, and after that Sync works:

```
powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
```

**To install:** download `agent-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app. Windows may warn about an unknown publisher, because the program has no paid certificate.

Not there yet: Send my picks, and asking for a progress report in the main chat of a Claude project, passed their tests but have not been tried in the real Claude app. Progress reports on a schedule were only tried on made-up chats. New project finds Claude's form by its English names, so with Claude in another language it copies the prompt instead. Google Antigravity is only partly tried. Stopping a chat at its max passed its tests, but has not been tried in a real chat. No Linux.
