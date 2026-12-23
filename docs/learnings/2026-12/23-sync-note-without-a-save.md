# A "not synced" note can outlive the save it is about

2026-12-23, issue 2459.

- Which turns still have to be sent is noted in `localStorage` (`legatum.pendingSync.v1`); the turns themselves are in IndexedDB. A browser can lose the second and keep the first. The Account page then said "Some turns are not synced yet. Click Refresh to try again." for ever, because no refresh had anything to send.
- `refreshCloudSaves` (`app/src/platform/accounts.ts`) now drops such a note once the list has loaded and this device holds no turn of that game.
- `listNewestTurns` and `listAutosaves` never throw: an empty list can mean "no saves" or "could not read them". Before dropping anything because a save is missing, ask `gamesKeptHere` (`autosaveStore.ts`), which gives null when the database could not be read. The note then stays.
