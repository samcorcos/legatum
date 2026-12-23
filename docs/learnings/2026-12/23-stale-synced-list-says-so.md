# A failed refresh with games listed looked like a good one

2026-12-23, issue 2459.

- After a refresh failed, the Account page kept the games it had with nothing over them. On the web its only sign was a small "Offline", even when the server had answered with an error; the iPhone already said "Could not refresh" then.
- A line over the games now says "This list may be out of date." on both (`savesListLine` in `app/src/platform/accountFlow.ts`; `listLine` in `NativeAccountPage.swift`), and the web page's status reads "Could not refresh" (`accountStatusLabel`).
- `listed` alone does not mean a refresh failed: an upload can put a game in the list before the first try. The web also checks that nothing is loading and that `syncState` is `offline`.
