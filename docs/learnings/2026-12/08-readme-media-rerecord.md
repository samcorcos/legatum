# Re-recording the README media after the 2026-12 UI changes

- The launch recorder (`app/e2e/media/launch.media.ts`) had drifted from the UI: a veteran promotion card now blocks End Turn after a resolve, the race panel became the leader ribbon (its Ledger button is labelled "Score ledger" for assistive tech, so select it by `data-testid="leader-ribbon-ledger"`), and Diplomacy is opened from the ribbon's Rivals drawer, not a link under an always-open table.
- The committed late-game saves predate the five technologies added to earlier eras (45 to 50). Loaded today, every empire showed "Ancient" in the top bar at turn 203. `save()` in `app/e2e/media/stepped.ts` now grants each empire the earlier-era technologies below the era it is researching in, so clips show the era the game was in.
- A new Age now opens with the Age score sheet; the painted era takeover only follows when its film can play. The era loop shows the Age sheet.
- Films stream from `cinematics.playlegatum.com`. In a sandbox that cannot reach it, every clip that triggers a film fails the console-error check; `MEDIA_FILMS_DIR` serves local copies by SHA-256 and skips the rest.
