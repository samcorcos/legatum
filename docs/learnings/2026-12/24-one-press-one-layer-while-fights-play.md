# One press does one thing while the fights play

Date: 2026-12-24
Issue: #2428.

- **Esc did two things:** `gameplayKeys.ts::handleOverlayKey` and the fight queue's own key listener are both on `window` in the capture phase. `stopPropagation` does not stop another listener on the same node, so one Esc closed a panel and skipped the fights. The queue now leaves an Esc that is already `defaultPrevented`; over an open report with the strip up, the overlay handler only skips.
- **A double click pressed what was underneath:** the first click on Skip removes the strip, and the second landed on the report's Close, a rival's portrait (it opened Diplomacy) or the map. Guarding Close fixed only one of the three. Skip now swallows the second press itself (`FightStrip.tsx::swallowSecondClick`).
- **The camera looked once:** `queueCamera.ts` measured the panels only as each fight started. It looks again when the report opens, after any glide has ended, because a position measured during a glide is not where the fight will stand. With no clear spot it no longer glides a fight from one covered place to another.
- **Check a new browser test on `master`:** the first version of the double-click test passed there too, because an 8-empire ribbon moves the report away from Skip.
- **The queue's own Esc must be used up too** (follow-up to #3046): it skipped the fights but let the key go on, so the game's handler also cleared the selection. While the strip is up it now stops the key. It listens on `window`, ahead of a tooltip's listener on `document`, so it cannot see that the tooltip will take the key: it asks `tipOpen()` instead, and leaves Esc to an open dialog the same way.
- **A click comes when the press is let go:** a guard timed from the first click missed a second press held for longer than the guard. The clock now stops while that press is held.
