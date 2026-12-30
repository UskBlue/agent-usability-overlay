# Agent Usability Overlay

A small overlay in the title bar of the Claude app on Windows: see your usage per chat, keep track of changed files, and start common jobs with one click.

> **Unofficial.** This is a homemade project. It is not made, checked or supported by Anthropic. "Claude" is Anthropic's name for its own product.

![The overlay and its menus, with made-up chats](docs/overlay.png)

*The chats in the picture are made up.*

## What it does

| Overlay button | What you get |
|---|---|
| **Usage** | Your 5-hour and weekly limits, and the tokens of each project from the last 24 hours. Click a project to see each of its chats. Shows which chat is waiting for you. |
| **Set a max** | In the Usage menu: how much of your 5-hour limit a chat or a project may use, with a slider or in tokens. At its max the chat is stopped until the limit resets. |
| **Logistics** | Files that two chats both changed, and all files your chats made or changed in the last 24 hours. |
| **GalleryWalk** | Asks Claude for a gallery of ideas about what you are working on. Choose how many, how thorough and which styles, or pick no style and be surprised. The overlay brings the gallery page in the look you pick, so Claude only writes the ideas. The Minimal look has no drawings and no mixing, and uses the least of your limit. In it you sort them, pick, mix two, ask for more detail, turn ideas down, comment on any idea, and drag all you chose into the order it should be done in. **Send my picks** puts them right in the chat. It also works in the main chat of a Claude project. Past ideas has every old idea, with a search and marks for picked, built and not for me; the next walk leans on those. After your first walk, the menu also guesses what the next one will take. |
| **Continue with New** | Writes a `HANDOFF.md` from the open chat and opens a new chat that reads it. It can also have `AGENTS.md` and `CLAUDE.md` set up. |
| **New project** | Makes a new project in the Claude app and starts its first chat. Your rules go into the project's context as "Project rules.md", and Claude is asked to save them as its instructions: each task in its own named thread, and each feature tested. Under the arrow you can give it a name, say what you want to make and whether it goes on GitHub, and change the prompt itself. **Reset** brings the default prompt back. It can also go to the open chat, or be copied. |
| **Progress** | Asks the open chat for a progress report in plain words. Under the arrow, choose a ready-made structure, such as a checklist, a table or only what needs you. **My own** sends your own prompt, just as you type it. It can also ask again by itself, every so many minutes, hours or days, and you choose when it skips a turn or waits for your limit. The **To-do list** page keeps what has to be done in a chat: Claude writes the list once, and after that only names what is done. With **Tell only what's new** on, a schedule asks only that and not for a whole report. In the main chat of a Claude project it writes one short line, and not while something is typed there. A schedule works there too: the overlay writes that line each time, while that chat is on screen. |
| **Save point** | Saves a copy of the open chat's project. Put it back with a click if something goes wrong. The last 8 are kept. The newest is a whole zip, and older ones keep only what was different, so please don't delete single files in "Claude save points": older save points need the newer ones. |
| **+** | Your own overlay buttons: a name, an icon and a prompt. The keyboard shortcuts are here too. |
| **Sync** | Gets the latest version of the overlay with one click. A red dot means there is one. You can also paste the link of another public GitHub project under the arrow, to get its newest files into the open chat's folder. |
| **Three dots** | Settings, next to Sync. Choose which overlay buttons show in the title bar. **Icons only** takes the names off them, for a short and calm title bar. Point at a button to see its name. |
| **My PCs** | Under the Sync arrow. Shows the chats and tokens from all your PCs in one list. |

Drag the buttons in the title bar to put them in any order, also from one group to another. Only the three dots stay where they are. **Back to the first order** is in the settings.

The menu of every button can be moved: drag it by the small handle at its top and it stays open where you drop it, until you press its cross or its button. You can have several open at once. The overlay moves aside when Claude shows its own icons in the title bar.

This project was called Claude Usability Overlay before. Old links still lead here. The overlay is written in Rust. It also sits on Google Antigravity, which is new and not tried in the real app yet: see [what it reads there](docs/ANTIGRAVITY.md). It does not run on Linux yet.

## Install

You need 64-bit Windows 10 or 11 and the Claude desktop app, with at least one chat started in its **Code** tab.

1. Download [agent-usability-overlay.zip](https://github.com/UskBlue/agent-usability-overlay/releases/latest/download/agent-usability-overlay.zip).
2. Right-click the zip and choose **Extract All**.
3. Open the new folder, and the folder inside it, and double-click **Install**.
4. Start a **new** Code chat. Your limits show after its first reply.
5. Do you use Google Antigravity too? Click **Connect Antigravity** in the Usage menu. It shows your limits there if you have [Google's Antigravity CLI](https://antigravity.google/docs/cli/install) and signed in to it once.

Windows may warn about an unknown publisher, because the project is not signed. The code is all here to read first. If you trust it, choose **Run**, or **More info** and then **Run anyway**.

Install does not need administrator rights.

**To build it yourself,** install [Rust](https://rustup.rs), press **Code** and **Download ZIP** on this page, extract it, and double-click **Install** there. That takes a few minutes.

The overlay starts when the Claude app starts and closes when it closes. Nothing runs while Claude is closed, unless you connected Antigravity. Claude and Antigravity each have an overlay of their own, and both show at the same time. What you change on one, such as an own button, a shortcut or the order, is there on the other too. Chats, limits and maxes stay apart, and each overlay has its own way to talk with its app. They close with the last of the two apps. Install adds a small Windows task for that, called "Claude Usability Overlay". Closing only the window can leave Claude itself running beside the clock. The overlay is then hidden, and closes once you quit Claude there.

To remove everything, double-click **Uninstall**. Your save points are kept. The newest of each project is a normal zip that you can open without the overlay.

**Do you have version 25 or older?** Those can't get this one with Sync. Open the Start menu, type `cmd`, press Enter, and paste this line once. It installs the newest version over the one you have and keeps your settings. After that, Sync works.

```
powershell -c "irm https://raw.githubusercontent.com/UskBlue/agent-usability-overlay/main/files/get.ps1 | iex"
```

## Update

Press **Sync** when it has a red dot. It gets the latest version of the overlay, installs it and restarts the overlay. Your settings are kept.

**Auto sync** does this by itself each time you open Claude. It is on until you turn it off, with the switch under the arrow beside **Sync**.

That menu also shows which version you have. The GitHub logo beside it opens the [issues page](https://github.com/UskBlue/agent-usability-overlay/issues), where you can send in ideas and report problems.

Each version is signed with the maker's own key, which is not on GitHub. The overlay checks that before it installs anything, and changes nothing when it does not fit.

If you pasted another project's link under the Sync arrow, Sync gets that project for that chat's folder. A pop-up first tells you it isn't the overlay's own project and shows its parts: Claude skills, agents and commands, instructions for Claude, and its folders. Skills, agents and commands can make Claude run things, so they start off. Turn on or off what you like. Sync asks again when the project gets a new part, and **Choose parts** under the arrow lets you change it. Claude settings, hooks and `.mcp.json` are never taken.

Sync makes a save point first and leaves files you changed alone. If the folder uses Git, Sync asks Claude in the open chat to do it instead, without the parts you left out. That uses your limit. Empty the link to go back to the overlay itself.

## My PCs

Install the overlay on each PC. Then open the arrow beside **Sync**, choose **My PCs**, and pick one way:

- **With Tailscale:** if your PCs are on your own Tailscale, turn on **Find them with Tailscale** on each PC. It is off after you install.
- **By hand,** on your home network or your own VPN:
  1. On one PC, press **Make a code**, then **Copy**.
  2. Paste the code under **My PCs** on the other PC.
  3. On one of the two, type the other PC's name or address.
  4. Press **Connect**.

Windows may ask about the network. Press **Allow** for private networks, on both PCs.

Keep the code to yourself. If someone else got it, make a new one and paste it on your PCs again.

## Keyboard shortcuts

They only work while Claude is in front. Change them under **+**, then **Keys**. One that types a letter on your keyboard, as AltGr+S does in Polish, is left alone.

| Keys | Overlay button |
|---|---|
| Ctrl+Alt+G | GalleryWalk |
| Ctrl+Alt+N | Continue with New |
| Ctrl+Alt+P | New project |
| Ctrl+Alt+R | Progress report |
| Ctrl+Alt+S | Save point |
| Ctrl+Alt+Y | Sync |
| Ctrl+Alt+L | Logistics |
| Ctrl+Alt+U | Usage |
| Ctrl+Shift+F1 to F3 | Your first three overlay buttons |

## Good to know

- It lists Code chats on this PC, and on your other PCs if you use My PCs. It does not list normal Claude chats or cloud chats. A chat started from a Claude project is listed under that project, any other one under the name of its folder. Those still count toward your limits.
- Tokens include what Claude reads again on every reply, so long chats grow fast.
- The % beside a chat is an estimate: your used limit, split by what each chat's tokens cost at Anthropic's list prices. The limit goes up with those, not with the number of tokens: what Claude reads again costs little, and what it writes costs most. So a chat with fewer tokens can have a higher %. Use outside the listed chats is spread over them.
- Files made by a command can be missing in Logistics.
- GalleryWalk, New project, Progress and your own overlay buttons send a prompt, so they use your limit like any other prompt. New project fills in Claude's own form for you, so you see its Projects page for a moment, and the mouse pointer jumps to the form to drop the file in it.
- A schedule for progress reports asks the chat it was started for, also when another one is on screen. It skips a turn when that chat did nothing new, unless you turn that off. It waits while the chat is closed, and while as much of your 5-hour limit is used as you picked: 90% at first, and **Never** makes it go on. Stop it under the arrow. The blue dot shows when the open chat has one.
- The to-do list is read from the chat's own file on this PC, so it works in Code chats and not in the main chat of a Claude project. Claude is asked to end a reply with a short line, such as "To-do done: 2", when it finished something. That takes a few words. Pressing **Ask what's done** makes Claude read the whole chat again, like any prompt, so a schedule skips it when Claude's last reply told already. The lists are kept in `todos.json` beside the overlay's other settings.
- In a Claude project's main chat, a schedule can only ask while that chat is on screen, alone, with nothing typed in its box. Until then it waits. You see each line it writes. The overlay can't read that chat, so it can't skip a turn there. A schedule that version 29 made shows as "kept by Claude": it is a scheduled task in Claude named "Progress report". To end it, open that project's main chat and press **Stop** under the arrow, or start a new schedule there, which takes its place. **Hide** only takes it off the overlay's list.
- Your own overlay buttons can hold up to 20,000 letters. In a Code chat, a prompt of over 6000 is saved as a file in the `overlay-prompts` folder of your project, and Claude gets one line that tells it to read that file. Git leaves that folder alone, and files over 30 days old are removed the next time a long prompt is sent.
- GalleryWalk keeps its pages and ideas in the `gallery-walk` folder of your project. Your list of old ideas is `ideas.jsonl` there. In a Claude project's main chat, Claude can't read your PC: there it gets the page from this GitHub project, no list is kept, and the overlay types one line in the chat box and presses Send for you.
- In a Claude project's main chat, the overlay types for you, which needs no setup. That goes for your own overlay buttons too, and a prompt of over 8000 letters goes along as a text file, for which the mouse pointer jumps to the chat box for a moment. If the chat doesn't take the file, it is saved in `Overlay prompts` in your user folder, and Claude is asked to start a thread that reads it on your PC. For that your PC has to be on with the Claude app open, and Claude asks you once for each project whether it may read that folder. If nothing works, the prompt is copied for you to paste. **Send without typing (advanced)**, at the bottom of the **+** menu, is an extra for sending quietly instead. It works through a scheduled task of yours in Claude, which you set up once for each project. Only you can make its token, on Claude's page: copy it while the setup is open and the overlay does the rest. Claude gets those words as passed on by your overlay, not as your own message, so it can still ask you before something that can't be undone. Each send uses a bit more of your limit than typing does, and Claude allows about 30 an hour. Without a setup, or when it surely didn't go, the overlay types in the chat as before.
- An update to the Claude app can break some of this until the project catches up.

## Privacy

- The token for sending quietly to a project is encrypted by Windows and stays on this PC: it is not in Sync, save points or logs, and goes only to Anthropic. The overlay looks for it on the clipboard only while you set it up, and then clears it. If you use Windows' clipboard history, take it out there too. Remove in the overlay forgets the token; to end it for good, take the API trigger off the task on Claude's page.
- It reads the chat files Claude Code and the Claude app save on your PC, to count tokens, show names, list files and write `HANDOFF.md`.
- `HANDOFF.md` and the `continue-notes` folder hold parts of your chat, word for word, in your project folder. Look through them before you share the project or put it on GitHub.
- It uses the Windows feature made for screen readers to find the icons and the chat name at the top of the Claude window.
- **Send my picks** in a gallery works through the clipboard. For 7 days after you start a walk, the overlay checks whether newly copied text begins with "GalleryWalk picks" and has that walk's own code. It keeps and sends nothing else you copy. The code is in the gallery page, and for a Claude project also in the message that starts the walk, so share a gallery only with people you trust.
- It has no account and no tracking.
- It goes online by itself for one thing: shortly after it starts, and then once an hour, it looks at this project's version number on GitHub. It sends nothing about you. Like any website, GitHub sees your internet address.
- Sync downloads from GitHub when you press it, and when you open Claude and there is a newer version, unless you turned off Auto sync.
- My PCs is off until you turn on Tailscale there, or make or paste a code. Your PCs then swap their lists straight with each other: chat and project names, token counts, when each chat was last used and whether it is working or waiting, your limits and the PC's name. Nothing from inside your chats. By hand, that is encrypted with your code. With Tailscale, Tailscale encrypts it.
- It adds one small mod to Claude Code, which Claude Code then lists in its settings. The mod writes your limits and what each chat is doing right now to a file on your PC, for the overlay. None of Claude's program files are changed.

## What is in here

| Path | What it is |
|---|---|
| `Install.cmd`, `Uninstall.cmd` | Double-click these |
| `rust` | The overlay, written in Rust. `PLAN.md` there says what is where |
| `VERSION` | The number of the newest version |
| `files/get.ps1` | What the line under Install runs |
| `files/mod` | The Claude Code mod that reads your limits and sends the prompts you click |
| `files/setup.ps1` | What Install and Uninstall run |
| `docs` | The picture above |

## Tests

Run `cargo test --workspace` in the `rust` folder. The tests leave the installed overlay alone.
