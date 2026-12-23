# 2026-12-23: Load an earlier turn missed saves still being written

Autosaves are written one at a time (`tail` in `app/src/platform/autosaveStore.ts`), and each write also prunes and gzips older turns. Turns ended faster than that pile up in the queue. `listCampaignTurns` read the database without waiting, so after 11 turns of about 0.2 s each in headless Chromium, "Load an earlier turn" offered turns 1 to 4; six seconds later it offered 3 to 11.

`listCampaignTurns` now waits for `autosavesSettled()` first; the dialog already says "Looking for saved turns…" meanwhile. Any new reader that must see the latest turn has to wait the same way. The other readers (`listAutosaves`, `listNewestTurns`, `gamesKeptHere`, `readAutosaveText`) still don't.
