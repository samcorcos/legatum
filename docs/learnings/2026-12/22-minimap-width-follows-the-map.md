# The minimap's width follows the map's shape and the window's height (2026-12-22, issue 2535)

- **A measured breakpoint for the minimap is only right for the map it was measured on.** A report beside a city panel was
  thought to clear the shifted minimap from about 1290 px. On another map it still overlapped at 1291 px, because the
  minimap is as wide as the map's shape and the window's height allow, up to `--minimap-max-w` (280 px in a window 1000 px tall).
  Set such a limit from the maximum width, not from a screenshot: the report now hides the minimap up to 1411 px.
- **A test that compares every pair of floating parts at many widths found this at once.** `observer-timelapse.spec.ts` checks the
  report, the minimap and the spectator bar against each other, with a mouse and with touch.
