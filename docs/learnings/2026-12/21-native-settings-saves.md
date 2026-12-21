# Native settings and save files: what to know

2026-12-21, branch `claude/native-settings` (plans/native-client.md, Phase 2b).

- **A native save must carry what it does not read.** The native session built every save from scratch, so a web
  save opened on the phone lost its `rewinds`, `unitIntros`, live feedback and any newer field at the first
  autosave. The session now keeps those from the envelope it loaded (`Carried` in `crates/native/src/session.rs`)
  and writes them back; `a_saved_file_round_trips_and_a_bad_file_is_refused_plainly` checks it. The spoken notes
  (`liveFeedback`) have their own fields in the session, so they are left out of the carried extras, and going
  back a turn keeps the notes as the web does. The rewinds also go into the uploaded record (`rewinds`), as
  `gameUpload.ts` sends them.
- **Going back a turn needs nothing new in the store.** `saves::keep` already drops a campaign's turns after the
  one written, so "Load an earlier turn" is a load of the kept turn under the same campaign id, followed by the
  usual autosave. Make the new session before freeing the old one, so a turn that will not open leaves the game
  as it was. The map shows the newest `CLIENT_OWNER` game (`pick_game`), so for a moment two may exist safely.
- **Player words for a refused file live in Rust** (`crates/client/src/savefile.rs`, after `app/src/saveErrors.ts`):
  the C entry point `legatum_client_open_file` returns them as its error, so Swift shows the error as is. Engine
  errors that are not a known kind still reach the player as "Could not load the save: …", as on the web.
- **The native screens were silent.** Nothing played the web's sounds once the web view was gone; a volume setting
  needed a player first (`NativeSound.swift`, the bundled `public/audio/manifest.json`, `.ambient` session so the
  ringer switch silences it).
- **"Relative time" needs the phone's zone for the day label.** `saved_ago` takes the UTC offset from Swift
  (`TimeZone.current.secondsFromGMT()`); Rust has no time zone database.
