# What the net crate gives the rest

## Putting it together (app crate)

- `Link::new(Net::from_tailscale, Link::PORT, app_folder/"linking-off")`, then `start()`. `Pcs::new(app_folder/"pcs.json", <this PC's name>)`, then `start()`. The name is what C# calls `Environment.MachineName`: `COMPUTERNAME` on Windows.
- After each read: `let list = answer(&snapshot)`, then `set_answer(list)` on both. Before each read: `merge(&[link.others(now), pcs.others(now)].concat())`, Tailscale's first, is `others` for `Provider::read`.
- Start of the program: with `--after <id>`, call `update::after(id, app_folder)` before anything else.
- Look for a new version: `is_newer(|| read_published(&system()))`. If that is false and `has_answer()` is too, the PC had no network: try again after 60 s, five times at most.
- Update: `update::run(app_folder, &|w| read_release(&system(), w), &Keys(KEYS))`, or `run_if_newer`, which looks at the number first. `Ok(true)`: wait until nothing is being written, then `start_new(app_folder)` and close. If that fails, `put_back(app_folder)`: true shows "Didn't work", false "Close and open me". `Ok(false)`: "Latest version".
- A project's zip for Sync: `Repo::parse(link)`, then `download(&system())`.
- All of `add`, `turn`, `run`, `read_*` and `download` take seconds: never on the thread that draws.

## The "My PCs" menu (ui crate)

340 wide, the second tab beside "Sync". A click on a tab sets the asking back; a click on "My PCs" also empties the words. What the clicks do is in `menu.rs` (`Menu`).

1. Dim: "See the chats and tokens from all your PCs in one list. They share chat and project names, tokens, status and limits, never what is in a chat, and only with each other."
2. "Find them with Tailscale" with a switch: `link.is_on()`, `set_on(!is_on)`. An error is left alone: the switch then stays as it was. Under it, dim: `tailscale_words(&link)`.
3. A line. "Or connect them yourself"; dim: "On the same home network, or your own VPN."
4. Box "1. Code, the same one on all your PCs" (at most 40 signs) with `pcs.code()`. When it is left: `Menu::keep_code`.
5. Right under it, small: "Copy" (blue, only with a code; copies `pcs.code()`, then `copied(worked)`), and `code_button()` (blue, red while `is_asked`), which calls `press_code`.
6. Box "2. The other PC's name or address, on one of them only" (at most 253 signs), empty each time.
7. Button "Connect": `press_connect(pcs, code)`. When true, run `pcs.add(address)` beside the drawing, then `connected(result)` and draw again.
8. `words`, when there are any.
9. A row for each of `pcs.all()`: its name, or its address while it has none, then ", connected" when `at` is under 2 minutes ago, else ", not reached now" and dim. Small and dim: "remove", which calls `press_remove(pcs, id)`.
10. Dim: "This PC is <name>, <here()>", without the comma when `here()` is empty. `here()` reads the network cards: once per drawing is enough.

`is_shared(link, pcs)` is C#'s `Reader.IsShared`.

## Sending to a project quietly

`fire::fire(&system(), task, &token, words)` starts a person's scheduled task, which passes the words on to its project's main chat. It takes seconds. What to do with the answer:

- `Sent`: Claude took it. `Unsure`: it may have, so never send it again another way. `NotNow`: it surely did not go (no network, or 30 an hour for a task, 100 for an account). `Refused`: the token or the task is gone, so it has to be set up again.
- `fire::find(text)` gives the Fire URL's task and the token, and only with exactly their shapes. A `Token` never shows in a log.
- `vault::seal` and `open` encrypt with Windows, for this person on this PC. On other systems they give nothing, so nothing is linked there.
- Claude has no way to make the token but its own page: https://platform.claude.com/docs/en/api/claude-code/routines-fire

## A release

`overlay-release.json`, its signature `overlay-release.json.sig`, and the files, all as assets of a GitHub release with the tag `v<version>`:

    {"version": 25, "files": [
      {"platform": "windows-x86_64", "at": "app/ClaudeUsage.exe", "asset": "ClaudeUsage-windows-x86_64.exe", "size": 1234567, "sha256": "<64 hex digits>"},
      {"platform": "any", "at": "mod/usage-button-feed/hooks/register.ts", "asset": "register.ts", "size": 1234, "sha256": "..."}]}

`at` is `app/<name>` or `mod/<path>`. Links are made in the program, so a manifest can't point elsewhere. The signature is looked at before anything in the manifest is. Nothing is written until every file is there and has the right size and SHA-256.

## Still to decide

1. **A lost key.** The secret key (Ed25519) is only on the maker's PCs, in `Agent Usability Overlay key\release.key` in the user folder, and never on GitHub: whoever gets into the account can't sign. `KEYS` can hold more than one: a next key can be let in by a version that the present one signed. When the only key is lost, everybody runs Install once.

## Releases

`crates/setup/release/publish.ps1 -Version N` does all of it, on any PC with the key. It raises `VERSION` on main last, once the files are there and right. It runs all tests first, but not again when they passed before with exactly the same files and version, as after `-Try`.

Overlays of version 25 and older don't take a release: `files/get.ps1` installs over them.

## Also open

5. **Linux.** Reading over HTTPS is not there: `Transport` needs a pure Rust TLS library or the system's curl. On Tailscale, only PCs with Windows are asked and answered, as in C# (`SYSTEMS` in `link.rs`); a Linux PC has to be added there, and C# versions will still not talk to it. By hand, Linux works with C# versions as it is. The code for Linux was not compiled or run.
6. **Windows' own warning.** A program without a certificate from a known maker can be stopped by SmartScreen. The C# one is built on the PC, so it never was.

## Building

`mio`, `socket2`, `getrandom` and `windows-sys` are held at versions from before "raw-dylib": newer ones need dlltool with an assembler, which the windows-gnu toolchain alone does not have.
