# A layout flag must never decide whether a hook runs

**Date:** 2026-12-15

PR #1914 changed `SeatBar.tsx` to `!touch && !phone && useAdvisor(...)`. When the window crossed 700 -> 699 px mid-game, `phone` flipped, the hook was skipped, and React threw error #300 (fewer hooks than expected): the crash screen (#1926). Two reviews (the author's and a cross-family peer's) passed it, and CI was green, because the app has no ESLint `rules-of-hooks` check and no test resizes across the phone breakpoint.

Fix: call the hook every render and gate its result. Guard: `app/src/hookCalls.test.ts` fails on any hook call written after `&&`, `||` or `?` in app source. It is a text check, not a full linter; a hook inside an `if` block or a loop still slips through, so reviewers should still look for that.
