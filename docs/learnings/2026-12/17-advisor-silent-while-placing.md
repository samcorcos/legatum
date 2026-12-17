# The advisor is silent during a map placement unless its step is the placement's

Date: 2026-12-17 (issue 2138, PR 2149)

While `place` is open (a wonder, or on the phone shell a terrain improvement's tile aim), `ui/Advisor.tsx` shows a
suggestion only if its id is `city:<placing city>` (or, since this change, the `tileImprovements` lesson) and its current
step targets a tile or the aim tray's `buyConfirm`. Lessons and strategy tips are also gated off by `!ctx.placingBuild`.
So any new flow that opens a tile aim from an advised Build must add its own tile step (now `ui/advisorAim.ts::aimSteps`)
and pass the Advisor filter, or the card vanishes the moment the player follows it. Desktop is untouched: improvements
there are placed from the city panel's list, so `buildNeedsTile` is true for them only when `ctx.shell` is set.

Related: a phone page that covers the map without asking a decision needs `data-dismissible` beside `data-game-overlay`.
The advisor hides under any `[data-game-overlay]:not([data-dismissible])`. The shell's city page lacked the mark. So a
ring on a page-only control (Automate, Buy a tile, Grow instead) opened the page, which hid the advisor. That unmounted
the ring, whose cleanup closed the page again, in an endless loop with no ring ever drawn. The unit page already
carried the mark.
