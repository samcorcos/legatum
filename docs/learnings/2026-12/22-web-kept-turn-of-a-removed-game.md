# 2026-12-22: an older game's unsent turn was dropped when another device removed the game (web)

Issue 2441. The browser keeps the newest unsent turn of an older game (`22-unsent-turns-survive-a-new-game.md`). When
the server refused that turn with `reason: "deleted"`, `forgetCloudCopy` cleared the game's owner. `unsentTurn` keeps
only games with an owner, so the next autosave of the current game deleted the turn. No other copy was left: the synced
one had been removed, and it was behind this turn anyway.

Now the refusal also notes the game and its account (`legatum.removedElsewhere.v1`). `unsentTurn` keeps a noted game,
and `findImportableLocalSave` offers it on the Account page once the device's newest game needs no syncing. The iPhone app
does the same with `removed` in its ledger (`crates/native/src/cloud.rs`).

- It is never sent on its own: that would bring back a game the player removed. Syncing it, or removing it here, clears the note.
- The offer is only for the account that had the game, so another player signing in on a shared device does not see it.
- The turn also goes when the account is deleted, or once the account lists the game at that turn or a later one.
- The page offers one game at a time, so with two waiting its status still says "1 game not synced".
- It matters only once the server sends that refusal (#2447).
