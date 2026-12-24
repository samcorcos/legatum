# One press does one thing while the fights play

Date: 2026-12-24
Issue: #2428.

- **Esc did two things:** `gameplayKeys.ts::handleOverlayKey` and the fight queue's own key listener are both on `window` in the capture phase. `stopPropagation` does not stop another listener on the same node, so one Esc closed the report and skipped the fights. The handler that runs first now decides: with a report open and the fight strip up, Esc only skips.
- **A double click closed the report:** the first click on Skip removes the strip, the report moves up into its place, and the second click lands on its Close button. `Close` ignores a click whose `detail` is 2 or more, so no timer is needed and a first click always works.
- **The camera looked once:** `queueCamera.ts` measured the panels only as each fight started. It looks again when the report opens, after any glide has ended, because a position measured during a glide is not where the fight will stand.
