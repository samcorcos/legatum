# 2026-12-22: The observer bar in a narrow window (issue 2535)

- **A box placed by `right` alone shrinks to the room on its left.** The observer bar was measured from the Victory
  race's width. At 720 px that left 388 px for a 392 px bar, so it wrapped to two rows and touched the window's edge
  although most of the row was free: an observer's race is a short strip, not a column. From 700 to 980 px the bar now
  starts at the minimap's left edge (`observerBar.css`), stays on one row, and the minimap needs one lift, not two.
- **Two height queries that should be opposites: write one as `not all and (...)`.** `min-height: 701px` and
  `max-height: 700px` both miss a window 700.5 px tall, which browser zoom produces (`touch.css`).
- **A quiet button alone over the map needs a backing.** `btn quiet` has no fill because it normally sits on a panel.
  Until the game ends, an observer's turn dock holds only the Turn report control, so it takes the same backing as
  "Ready anyway" (`sidebar.css`).
- **The spectator bar is an observer bar too.** `.game:has(.observer-bar:not(.clean))` matches an eliminated player's
  spectator bar. Up to 760 px that bar had its own place, across the window, and covered "End turn"; nobody saw it
  because no test compared it with the turn dock. Since the same day, up to 980 px, it stands where the observer
  bar does, with no rules of its own for its place. Compare a floating bar with every control on its row, not only the last one it hit.
- **Rules for windows under 700 px in a desktop component are dead.** Those windows get the phone shell, which never
  mounts the observer or spectator bar.
- **A shorter selector can lose to an earlier rule.** Dropping `:not(.spectator-bar)` so one rule placed both bars made
  it weaker than the 1120 px rule above it, which kept its `right`. The observer bar, pinned at both ends, cut off Rec
  at 720 px. Measure the component you did not mean to change, before and after.
- **A breakpoint copied from the page layout is not where a box runs out of room.** The bar's switch sat at 960 px,
  where the panels change, but the bar still ran over the minimap's corner up to about 975 px. Its own switch is now at
  980 px. Measure the overlap at each side of a breakpoint, not only at the usual window sizes.
- **Reserve the foot of a panel with a variable, not one rule per width.** The report's height was limited above the bar
  only up to 960 px, so at 1000x600 a long report covered Play, Step and Speed. The report now reads `--report-foot`,
  and the observer bar sets it.
