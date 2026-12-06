# Making a won online game in e2e: edit the host tab's kept save and reload

An online e2e cannot win a game quickly (no turn limit reaches the room config, and the host engine is not on
`window`). The host tab keeps its live save in `sessionStorage['legatum.online.save']` and a reload resumes the
room from it, so a test can edit that save (drop `archive`, which would no longer match; set `finished` and
`winner`) and reload. Three things follow from the resume, and the test must handle each:

- Send the guest to `about:blank` before the host reloads: a guest polling a host that is gone logs the relay's
  503 on `/api/status`, which the e2e console watch fails.
- A resumed game's seats are locked and every seat credential is new. The host clicks "Reclaim my seat"; then it
  opens the guest's seat from the seat bar ("Open seat", a confirm dialog), and the guest, back on "Choose your
  seat" with its stale credential refused, clears `legatum.lan.seat` and takes the seat afresh.
- The outcome films stream from the cinematics host, which the sandbox cannot reach; `reducedMotion: 'reduce'`
  skips them.

Used by `app/e2e/online-continue.spec.ts` (#855).
