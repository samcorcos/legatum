# A deleted cloud save needs a marker on the server

**2026-12-22, issue 2441.** The accounts Worker checked an upload's base revision only when the save still had a row. A save deleted on one device therefore came back with the next turn from any other device that had synced it. "No row, but a base revision" can't be refused by itself: the Worker also prunes the oldest games past the cap, and going back to one of those should upload it.

So a player's delete leaves a row in `deleted_saves` and a prune doesn't. An upload with a base revision is refused with `reason: "deleted"` while the marker is there; one without a base revision counts as syncing the game again and clears it. The check sits inside the `INSERT`, so a delete that lands between the read and the write is caught too.

Gaps left:

- The marker counts for 90 days. A device that uploads after that brings the save back.
- A device that sends no base revision looks like a new sync. That happens when its first upload was stored but never acknowledged, or when its revision record for the game was pushed out: the web client keeps 200 per-turn records across all games (`setRecordBaseRevision` in `app/src/platform/accounts.ts`).

The web client (#2586) and the iPhone app (#2598) both take `reason: "deleted"` as "stop syncing this game". The game is then treated like any unsynced one, so on the web a kept turn of an older game goes with the next save. A client from before those changes keeps the turn pending and retries.
