# Phone race and diplomacy pages: what tripped the build (2026-12-16, issue 2083)

- **The turn-203 save predates deals.** `p892-race-panel-t203` has no `diplomacy.deals`, so Quick deals, Give Gold and
  Open Borders never show on it, and an ally's Make a deal is disabled ("No agreement can be offered"). Test those on the
  fixture engine with `setup.deals = true` (`mobile/pages/race/EmpirePage.test.tsx`), not on that save. The turn-1 game
  has deals but nobody met.
- **The global touch floor beats a row's `min-height`.** `touch.css` sets `min-height: 44px` on every button at a higher
  specificity than one class, so `.m-vr-row { min-height: 62px }` silently became 44. Size tall rows by padding (40 px
  portrait + 2 × 11 px) instead of fighting the floor.
- **A page over the map needs its own bottom-surface name.** The shell's `data-bottom` decides what the advisor line and
  map tools make room for; the race layer sets `race` (and its dock is measured for `--m-surface`), otherwise the
  command cluster stays mounted under the page and the advisor line sits over the race rows.
- **Advisor wording follows the anchor, not the layout flag.** The phone tips say "Diplomacy on X" (the old ledger's
  button). Rather than thread a shell flag through every tip, `stepInstruction` rewrites the line when the ring lands on
  the shell's race pill or inside the race page (anchors `race-pill`, `race-page`), the way it already does for the
  desktop frame's faces.
- **The advisor card hid whenever `diplomacyOpen` was true** (`Advisor.tsx` `paused`), which is why every diplomacy tip
  was one step. The shell's empire page is a page, not a dialog, so in the shell the card stays up and the Peace,
  Alliance and Gold tips take two steps (row, then the page's `make-deal` or `give-gold`); the tips read the open page
  through `AdvisorContext.diplomacyTeam`. Pages stack at one z-index, so a ring target is looked up only in the topmost
  `.m-rpage` (the last in document order): a row under an empire's page looks visible to `getClientRects` but can't be
  tapped.
- **`respondToOffer` is a desktop flow, not just "queue the answer".** It shows a notice with Undo over the map and
  `goToNextAnswer` closes or retargets Diplomacy. On the phone page that notice sat over the painting and the page
  jumped; the phone queues the answer with `queueDiplomacy` on the local forecast and shows the queued line in place.
- **A kit utility class can undo a page's wrap rule.** `.m-mut` sets `white-space: nowrap`, and the race page's
  one-class `.m-offer-when { white-space: normal }` lost or won by stylesheet order. Write the override as
  `.m-mut.m-offer-when`.
- **"Their price" can be more Gold than you have.** The deal quote says what they would accept, not what you can pay;
  `dealDraft.ts` now exposes `price` and `overBudget` (against free Gold after queued orders), and the phone dock says
  "X wants 160 Gold from you; you have 120." instead of filling an offer that the Gold check then blocks.
- **Phone page class prefixes are global, so give each page its own.** The race pages, the Research page (PR 2091)
  and the game report (PR 2089) were built in parallel lanes and all used `.m-rp-*` (`-body`, `-dock`, `-nav`,
  `-back`, `-meter`, `-wide`). Every stylesheet is global, so Research's narrow-screen `.m-rp-wide { display: none }`
  and `.m-rp-dock .m-btn { min-width }` reached the race dock. The race pages now use `.m-vr-*`. Before naming a
  new phone page's classes, grep `app/src/mobile` for the prefix. Research and the game report still share theirs.
