# overlay-sync, for the other crates

Takes a GitHub project into a chat's folder. It draws nothing and has no network: both, and the save point, come from outside.

## The app
- `GitSync::new(file, Places { big, saves })`: `file` is the same `sync.json` as the C# version's. `big` is the person's home, Windows and Program Files; `saves` is the save points folder (`Claude save points` in the home).
- `run(folder, take_all, asks, download, save)`, `look(folder, always, download)`: slow, so on a background thread. All others are quick. One `GitSync` can be shared by threads (`Arc`). The app must not start two syncs at once.
- An error is a `Trouble`, with words for the menu; the button then says "Didn't work".

## net
- `download` is `Fn(&Repo) -> Result<Vec<u8>, Trouble>`: the zip at `repo.zip_url()`. User agent `sync-button`, 20 seconds of waiting, at most `MOST_BYTES`. Words for the troubles, as in C#: "That project is over 300 MB, too big for the overlay", "GitHub can't find it. Is it private, or is the link wrong?" (404), "Couldn't reach GitHub", "The download was cut off. Nothing was changed".
- `HOME`, `is_home`, `is_ours` are the ones of `Update`.

## actions
- `save` is `FnMut(folder, label) -> Result<Holds, Trouble>`: makes the save point (label "before sync"). `Holds` is `SavePoint.Holds`: is this file (its place with `/`, and its path), as it is now (size and time), in that save point? Any doubt must be `false`: a `true` lets "Use GitHub's" write over the person's own version.

## menus
| C# | Here |
|---|---|
| `StartSync`: what a press leads to | `menu::step` gives a `Step`: `Update`, `ShowParts`, `TellClaude`, `Look`, `Run { asks }` |
| after `Run` | `outcome.ask` set: make a `menu::Choice` with that folder and link, and show it. Else `menu::button_words`, `menu::menu_words` |
| after `Look` | `Some(parts)`: a `Choice`. `None`: `GitSync::words` goes to the chat, if the same chat and link are still there |
| `menu.Chosen` | if `choice.is_for(folder, url_for(folder))`: `GitSync::choose`, drop the choice, press Sync again |
| `menu.PickParts` | `step(.., picks: true, ..)` |
| `MenuState.HasChoice` | `Choice::is_for` |
| `PartsMenu` | `Choice::intro`, `has_new`, `groups`, `is_known`, `is_any`, `go_words`; for a row `Part::name`, `count_words`, `names_line`, `tip` |
| `SyncMenu` | `menu::shown_link`, `title`, `left_out_words`, `unsafe_words`, `keep` (when the box is left, before "Choose parts", and before "Sync now"), `wrong_link` (before "Sync now") |

Still in the menus crate, as it is drawing or waiting: the switches, "Sure? Click again", where the list was scrolled, the first 100 of `outcome.kept`, Auto sync, `ShowParts` waiting until the chat is in front, the fixed texts and `SampleParts`.
