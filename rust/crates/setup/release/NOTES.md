<!-- Version 26 -->
The project has a new name: **Agent Usability Overlay**. You don't have to do anything for that.

- **Sync installs new versions again**, with one click, and Auto sync does it when you open Claude. Each version is signed, and the overlay checks that before it installs anything.
- **Overlays up to version 24 move to this one by themselves** and keep their settings. Those were written in C#; this one is written in Rust and uses much less memory.
- **Do you have version 25?** That one can't update by itself. Download the zip below and run **Install** once.

New since version 24: **Set a max** in the Usage menu, for how much of your 5-hour limit a chat or a project may use. **Usage** and **Logistics** can be dragged off their button and stay open.

**To install:** download `agent-usability-overlay.zip`, right-click it and choose **Extract All**, then double-click **Install** in the new folder. You need 64-bit Windows 10 or 11 and the Claude desktop app. Windows may warn about an unknown publisher, because the program has no paid certificate.

Not there yet: Google Antigravity is only partly tried. Stopping a chat at its max passed its tests, but has not been tried in a real chat. No Linux.
