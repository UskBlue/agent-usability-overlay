<!-- Version 26 -->
The project has a new name: **Agent Usability Overlay**. You don't have to do anything for that.

- **Sync installs new versions again**, with one click, and Auto sync does it when you open Claude. Each version is signed, and the overlay checks that before it installs anything.
- **Do you have version 25 or older?** Those can't get this one with Sync. Open the Start menu, type `cmd`, press Enter, and paste this line once. Your settings are kept, and after that Sync works:

```
powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
```

New since version 24, which was written in C#: much less memory, **Set a max** in the Usage menu, for how much of your 5-hour limit a chat or a project may use. **Usage** and **Logistics** can be dragged off their button and stay open.

**To install:** download `agent-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app. Windows may warn about an unknown publisher, because the program has no paid certificate.

Not there yet: Google Antigravity is only partly tried. Stopping a chat at its max passed its tests, but has not been tried in a real chat. No Linux.
