# 2026-12-22: the narrow window's story lane still made room for the old race strip

Issue 2504. At 960 px and below the Losses card and the turn report ran the window's full width: the card's × was under the
Victory race sidebar and the report covered the Age cards.

- **Cause:** the `max-width: 960px` block in `touch.css` set `--race-width`, `--race-top`, `--story-right` and `--story-top`
  for a race strip across the top that no longer exists. Deleting them let the ordinary values apply. Only
  `--story-left: 16px` stays, because no column is free beside an open panel. Phones took their 8 px margins from the
  same block; those now sit with the shell's own variables in `mobile/shell/shared.css`.
- **One variable, several readers:** `--race-width: calc(100% - 16px)` also pushed the observer bar off the left of the
  window from 761 to 960 px. Search for every reader of a layout variable before changing it.
- **Two panels in one column:** the report and the city panel share the left column here. Any difference in height leaves a
  strip of the lower one showing, so the panel is hidden (`visibility`) while the report is open.
- **A small fixture hides an overlap.** The Losses fixture has a narrow race strip and no Age cards, so checking the card
  against what is on screen passes on the broken layout. The test checks the sidebar's full width instead, and the
  late-game save (`e2e/saves/sidebar-mid-t117`) shows the crowded case.
- **Do not run another Vite dev server from the same checkout during `losses.spec.ts`:** the title screen of the spec's first
  test then never appeared, twice. With the other server stopped it passed.
