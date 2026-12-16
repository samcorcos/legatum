# Phone sheet foot: a label that does not fit must not eat its padding

Date: 2026-12-16. Issue 2078.

- `text-overflow: ellipsis` does nothing on a flex container's own text. `.m-btn` is `inline-flex`, so `.m-btn.grow` (with `min-width: 0` and `overflow: hidden`) let a long label overflow the button's content box on both sides and be cut at the border: `Next: Crossbowman` ran edge to edge of its pill at 320 px wide. An ellipsis needs a block box, so a foot button that may shrink is `display: block` with a line height that centres its one line.
- Two equal halves (`flex: 1 1 0`) cannot hold `End turn anyway` and a `Next:` label with a unit name at 320 px. The foot now wraps: `flex: 1 1 auto` sizes each button to its label, and when the two do not fit on one row they stack, each full width. The ellipsis is only the last resort for a label longer than a whole row.
- The turn-1 spec could not see this (its `Next:` label is short). `e2e/phone-this-turn.spec.ts` now swaps the name for `Crossbowman` in the page and measures the gap between the text and the button's edge at 390 and 320.
- A wrapping row must be checked in every label state. `End turn anyway` becomes `Tap again to end turn` on the first tap; the longer label re-wrapped the foot, the armed button jumped up a row and the second tap landed on `Next:` (UI review, real taps at 320 on turn 1 and at 390 on the turn-117 save). A button whose label changes in place is sized to its longest label from the start (`data-wide` and a zero-height `::after`), and the spec checks that its box does not move when armed.
