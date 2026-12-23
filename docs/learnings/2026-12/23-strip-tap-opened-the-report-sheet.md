# A tap on a phone story strip opened the report sheet instead of the place

Date: 2026-12-23
Issue: #2535.

- **Fault:** after most turns the report is due while the story strips play. A press on a strip released the report on
  `pointerdown`, the This turn sheet opened under the finger, and the click never reached the strip, so the map never moved.
- **Fix:** `MomentLane.tsx` ignores presses on its own pieces; their buttons end the card, which releases the report. On a
  phone the due report waits for the last strip, as it does in a short desktop window, and a tapped strip puts it away.
- **The same fault at the foot:** with the sheet waiting, the End turn and decision buttons show during the strips. Their
  click ended the story, the sheet opened first and the button was gone. `MobileShell.tsx` puts a due report away on the
  press of any shell control except the turn medallion.
- **Dead end:** closing the sheet on every `jumpTo(at, true)`. The advisor makes such jumps by itself to uncover a tile, so
  This turn would close while the player reads it.
- **Testing:** use a real tap (`page.touchscreen.tap`) with `reportOpen: true`. A DOM `click()` has no `pointerdown`.
