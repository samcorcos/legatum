# Hosting a saved game on the iPhone: the round trip needed the host's Save to file

Date: 2026-12-22
Issue: #2643.

- **The engine path was never the gap.** `HostSide::from_save` (the website's `NetHost` with every seat but the host's opened) worked and the online tests used it; what was missing was a way to choose a save on the screens, and a way out again. The native host's game menu hid Save to file ("the host keeps its turns"), so a game hosted on a phone could never be hosted again later: the web host's Save to file (`onlineSaveFile`, marked `online`) is half of "Host a saved game". Port both halves together.
- **Hand the host the engine save, not the file.** `NetHost::new` reads the bare engine save (the envelope's `game` string); a `legatum-save` envelope fails there as a damaged save. `ChosenSave::read` in `online.rs` unwraps and checks it in the web's words first, so a bad file is refused when chosen, not when Host is tapped.
- **A saved game's names are the game's own.** The envelope's `names` come from the view's human players (`Player 1` in a game set up without names), not from the names the players typed on Multiplayer, as on the web.
- **Large save texts bypass the JSON request.** A save can be megabytes; the file and synced paths pass its bytes through `legatum_online_choose_save` rather than escaping them into a `{"m": …}` request. An autosave is chosen by its campaign and turn, and Rust reads it from the store.
