# Removing a settings toggle can strand its stored value

2026-12-05, PR 909. The Settings dialog's Frame rate row was the only control that turned the perf overlay off, and
`perfOverlayState.ts` still read `legatum.perf=1` from localStorage on every load. Removing the row alone would have
left the overlay stuck on, over the title screen, for anyone who had switched it on. The fix makes `?perf=1` the only
switch and clears the stored key at start-up (`perfOverlayState.test.ts`).

When a control that writes a stored preference goes away, check what reads that key: clear it, stop reading it, or
keep another way to change it.
