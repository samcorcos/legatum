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
- **It goes with the first save after the server has the turn**, or after the cloud copy or the account is deleted.
- An older build of the site still deletes it: its `prune` knows nothing of this.
- A turn played while signed out has no marker. It counts as waiting while its owner is not signed in and the server
  never acknowledged that exact save.
- So once the owner is signed in, such a turn counts as sent even if `syncAfterSignIn` did not send it (the saves list
  failed, or the tab closed first; only signing in runs it): starting another game then still drops it.
- A browser without `CompressionStream` keeps the waiting turn as text, so it is not hidden there.
