# A failed refresh with games listed looked like a good one

2026-12-23, issue 2459.

- After a refresh failed, the Account page kept the games it had and showed only a small "Offline", even when the server had answered with an error.
- The page's status now reads "Could not refresh", and a line over the games says "This list may be out of date." (`savesListLine` and `accountStatusLabel` in `app/src/platform/accountFlow.ts`; `listLine` in `NativeAccountPage.swift`).
- `listed` alone does not mean a refresh failed: an upload can put a game in the list before the first try. The web also checks that nothing is loading and that `syncState` is `offline`.
