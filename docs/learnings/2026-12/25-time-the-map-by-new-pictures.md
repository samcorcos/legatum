## 2026-12-25: Time the map by the pictures with something new in them

- **Frame callbacks can look clean while the screen stands still.** Spreading a turn's work over more frames brought the longest time between callbacks from 16.8 to 10.4 ms, and the old picture stood longer than before.
- **Counting every picture shown is too kind as well.** An animation that Chrome runs by itself keeps new pictures coming while the page stands still: 17 ms by that count was 33 to 83 ms by the next one.
- **Count pictures with new content from the page.** Record a trace with `cc`, `benchmark`, `viz` and `blink.user_timing` in a visible window. Pair the begin and end of each `PipelineReporter` by process and `id2.local`, and keep those that say `STATE_PRESENTED_ALL`. A 4 px dot that changes colour every frame keeps a stretch with nothing to draw from looking like a stall.
- **Compare two versions only at the same pace, in the same quiet window, each more than once.** The Mac's graphics clock follows the load: a frame that waits its turn took 10 to 14 ms and the same frame drawn flat out 5 ms. Other work on the machine moved the result more than most changes did.
- **A screenshot inside a timed run is a gap in it.**
