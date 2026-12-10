# Idle-time pacing made the tech tree's art warm-up too slow (2026-12-10)

The nightly first-open probe flagged the tech tree again: 27 to 42 files, 574 to 905 KB, 1.5 s until every picture had loaded (limits 40 files, 500 KB, 1 s). The warm-up list was right; it was not finished when the tree opened.

Two causes, both in `app/src/artWarm.ts`:

- **Three sets warmed at once.** The whole small-art set (several hundred files) started on mount, before the tree's own set and the diplomacy plates, and all three shared the connection.
- **`requestIdleCallback` between files.** While a game starts, the browser granted an idle callback only about a dozen times a second, so the tree's ninety files (it had grown from sixty) took over 6 s whatever the bandwidth. Raising the files in flight from 4 to 6 changed nothing until the idle wait was removed.

Fix: one lane (tree, then plates, then the small-art set, each waiting for the one before, but at most 4 s from when it was asked for: an image request can hang with no load or error event, and an unbounded wait would then hold every later set), and the tree's set is fetched six at a time with no idle wait. A fetch costs the main thread nothing and the images decode off it. Probe on the same build, tree opened 3 s into a game: 2 network files, 84 from cache, 64 KB, 1,091 ms (before: 42 files, 905 KB). The probe's "3 s" is its wait after opening the save and dismissing the start overlays (at least another 1.5 s), so the time is still just over the 1,000 ms limit on the earliest open.

Rule: pace background fetches by idle time only when being late does not matter. A set a player can open within seconds needs a deadline, and the probe's `cached` count says whether it met it.
