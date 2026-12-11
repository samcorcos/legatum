# Idle-time pacing made the tech tree's art warm-up too slow (2026-12-10)

The nightly first-open probe flagged the tech tree again: 27 to 42 files, 574 to 905 KB, 1.5 s until every picture had loaded (limits 40 files, 500 KB, 1 s). The warm-up list was right; it was not finished when the tree opened.

Two causes, both in `app/src/artWarm.ts`:

- **Three sets warmed at once.** The whole small-art set (several hundred files) started on mount, before the tree's own set and the diplomacy plates, and all three shared the connection.
- **`requestIdleCallback` between files.** While a game starts, the browser granted an idle callback only about a dozen times a second, so the tree's ninety files (it had grown from sixty) took over 6 s whatever the bandwidth. Raising the files in flight from 4 to 6 changed nothing until the idle wait was removed.

Fix: one lane (tree, then plates, then the small-art set). Each set starts when the one before it settles, or 4 s after it was asked for, whichever comes first: an image request can hang with no load or error event, and an unbounded wait would then hold every later set. Past that shared deadline later sets can overlap. The tree's set is fetched six at a time with no idle wait; `decoding = 'async'` is only a hint that the browser may decode off the main thread.

Measured at `7b12a7f72`, before the 4 s cap was added, with `tools/perf/first-open.cjs` configured to open the tree 3 s after the save loaded and the start overlays were dismissed (dismissing them takes at least another 1.5 s): 2 network files, 84 from cache, 64 KB, 1,091 ms (before: 42 files, 905 KB). That is still above the 1,000 ms limit on the earliest open; with the 6 s wait it was 563 to 698 ms.

Rule: pace background fetches by idle time only when being late does not matter. A set a player can open within seconds needs a deadline, and the probe's `cached` count says whether it met it.
