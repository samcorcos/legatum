# A deleted cloud save needs a marker on the server

**2026-12-22, issue 2441.** The accounts Worker checked an upload's base revision only when the save still had a row. A save deleted on one device therefore came back with the next turn from any other device that had synced it. "No row, but a base revision" can't be refused by itself: the Worker also prunes the oldest games past the cap, and going back to one of those should upload it.

So a player's delete leaves a row in `deleted_saves` and a prune doesn't. An upload with a base revision is refused with `reason: "deleted"` while the marker is there; one without a base revision counts as syncing the game again and clears it. The check sits inside the `INSERT`, so a delete that lands between the read and the write is caught too.

One gap is left: a device whose very first upload was stored but never acknowledged has no base revision, so its retry looks like a new sync.
