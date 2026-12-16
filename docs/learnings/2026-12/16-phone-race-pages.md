# Phone race and diplomacy pages: what tripped the build (2026-12-16, issue 2083)

- **The turn-203 save predates deals.** `p892-race-panel-t203` has no `diplomacy.deals`, so Quick deals, Give Gold and
  Open Borders never show on it, and an ally's Make a deal is disabled ("No agreement can be offered"). Test those on the
  fixture engine with `setup.deals = true` (`mobile/pages/race/EmpirePage.test.tsx`), not on that save. The turn-1 game
  has deals but nobody met.
- **The global touch floor beats a row's `min-height`.** `touch.css` sets `min-height: 44px` on every button at a higher
  specificity than one class, so `.m-rp-row { min-height: 62px }` silently became 44. Size tall rows by padding (40 px
  portrait + 2 × 11 px) instead of fighting the floor.
- **A page over the map needs its own bottom-surface name.** The shell's `data-bottom` decides what the advisor line and
  map tools make room for; the race layer sets `race` (and its dock is measured for `--m-surface`), otherwise the
  command cluster stays mounted under the page and the advisor line sits over the race rows.
- **Advisor wording follows the anchor, not the layout flag.** The phone tips say "Diplomacy on X" (the old ledger's
  button). Rather than thread a shell flag through every tip, `stepInstruction` rewrites the line when the ring lands on
  the shell's race pill or inside the race page (anchors `race-pill`, `race-page`), the way it already does for the
  desktop frame's faces.
