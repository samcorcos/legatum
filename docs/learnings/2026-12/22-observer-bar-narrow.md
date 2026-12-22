# 2026-12-22: The observer bar in a 700 to 960 px window (issue 2535)

- **A box placed by `right` alone shrinks to the room on its left.** The observer bar was measured from the Victory
  race's width. At 720 px that left 388 px for a 392 px bar, so it wrapped to two rows and touched the window's edge
  although most of the row was free: an observer's race is a short strip, not a column. From 700 to 960 px the bar now
  starts at the minimap's left edge (`observerBar.css`), stays on one row, and the minimap needs one lift, not two.
- **Two height queries that should be opposites: write one as `not all and (...)`.** `min-height: 701px` and
  `max-height: 700px` both miss a window 700.5 px tall, which browser zoom produces (`touch.css`).
- **A quiet button alone over the map needs a backing.** `btn quiet` has no fill because it normally sits on a panel.
  Until the game ends, an observer's turn dock holds only the Turn report control, so it takes the same backing as
  "Ready anyway" (`sidebar.css`).
- **The spectator bar is an observer bar too.** `.game:has(.observer-bar:not(.clean))` matches an eliminated player's
  spectator bar, which up to 760 px still spans the window above the turn dock. Removing the two-row lift put the
  minimap under it. Its own lift needs the longer selector (`.observer-bar.spectator-bar:not(.clean)`) to win.
