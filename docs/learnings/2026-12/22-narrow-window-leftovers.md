# 2026-12-22: Two panels in one column, on a short window (issue 2535)

- **Stopping a panel above the minimap costs it its content at 600 px tall.** The turn report ended above the minimap
  like the unit panel does, which left under two of its rows on screen. It keeps the whole column instead, and the minimap
  is hidden while it is open (`touch.css`). Only a window over 700 px tall has room for both.
- **A panel that waits must listen while it waits.** The report's "a new choice closes me" listener ran only while the
  report was on screen. A choice ends a celebration, so the report the celebration held back then opened over the panel
  just chosen. Listen from `reportOpen`, not from what is drawn.
- **Move `--lens-bottom`, not the minimap.** The unit and city panels and the advisor card measure from the same
  variable, so raising it for the observer bar moves them together.
- **Judge a card's slot for the slot's own column.** The advisor card's place depends on what is in its current column.
  Deciding "would it reach the turn button?" from there could move it back and forth, so the test uses the centre column.
