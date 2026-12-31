## 2026-12-31: Measure the time that passed, don't count timer ticks

- **What failed:** the hosted test "a shader refused long after gives way to 2D once" waits up to 12 seconds for the "3D map stopped" note to go. The note is meant to stay for 8. In one run on a GitHub Mac that wait timed out. The picture taken afterwards shows the note gone and nothing covering the map.
- **Likely cause:** the note took a fixed 200 ms off its 8 seconds at each tick of a 200 ms timer. A busy page runs timers late, so the same number of ticks takes longer. That run's log has no tick times, so this is not proven.
- **Changed:** each look at the note takes off the time that really passed since the last one, and none if either look found the note covered.
- **A hidden tab needs its own look:** a browser may stop its timers, so the looks before and after can both find the tab in view. `visibilitychange` looks too.
