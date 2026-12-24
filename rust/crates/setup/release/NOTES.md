The first version written in Rust. It does what the C# version did, with much less memory, and adds:

- **Set a max**, in the Usage menu: how much of your 5-hour limit a chat or a project may use. At its max the chat is stopped until the limit resets.
- **Usage** and **Logistics** can be dragged off their button and stay open where you drop them.

**To install:** download `claude-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app.

**From an older version:** it does not update to this one by itself. Install takes it over and keeps your settings.

Windows may warn about an unknown publisher, because the program is not signed. GitHub built it from the code of this version.

Not there yet: Sync can tell that there is a newer version, but not install it. Google Antigravity is only partly tried. Stopping a chat at its max passed its tests, but has not been tried in a real chat. No Linux.
