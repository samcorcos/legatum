# 2026-12-22: turns waiting to sync were lost when a second game started (web)

Issue 2468. The autosave store keeps one game: the first save of game Y deleted every save of game X. If X's newest
turn had not reached the account, it was then only in memory (`pendingUploads`), and a reload or a sign-out lost it.
The stored marker holds a turn, a time and a hash, never the save.

Now `prune` (`app/src/platform/autosaveStore.ts`) asks `unsentTurn` (`accounts.ts`) about each other game, and leaves
the newest turn where it is while its account has not had it.

- **No second store.** The turn is already in the database, so keeping it needs no new write that a full disk could
  refuse. Raising the database's version for a new store would also break the older builds the site still serves.
- **It is gzipped in place.** Records without `text` are invisible to `listAutosaves`, the crash screen and older
  builds, so Continue still offers the new game only. `listNewestTurns` is the one list that shows them.
- **It goes at the next `refreshCloudSaves`** once the server has that turn or a later one (`settleKeptGames`). A later
  one can come from another device; nothing here could open the kept turn, so it would leave the status on "Offline".
  After the cloud copy or the account is deleted, it goes with the next save.
- A turn played while signed out has no marker. "Unsent" therefore means a marker, or a save the server never
  acknowledged, whoever is signed in: judging by the session lost it when the first sync after sign-in failed.
- An older build of the site still deletes it, and a browser without `CompressionStream` keeps none.
- A kept turn can upload late, and the server lists games by upload time, so Continue picks by when a turn was played.
- A game deleted on another device while its turn waited here was uploaded again (issue 2441). Once deployed, the Worker refuses it for 90 days if the turn names a base revision. This device then stops syncing the game: the one being played stays as an unsynced game, but a kept turn of an older game goes with the next save (`22-cloud-save-delete-marker.md`).
- Left open: if another device went back to an earlier turn and synced it, the kept turn is refused on every refresh
  while that copy is behind it, and the status stays "Offline". Opening or deleting that game's synced copy clears it.
- For keeping and sending, a game's newest turn is its highest one, never the latest `savedAt`: the device's clock can go back, and then the
  synced turn before it looked newer and the unsent one was dropped. The open game is the one with a
  plain record. A write drops the later turns itself, so a tab closed before `prune` leaves no abandoned turn on top.
