## 2026-12-22: A test waits for what must appear, one `act` at a time

- **Cause of the flaky Account tests (#2634):** they waited a fixed 20 ms, but the "not synced yet" row appears only after the saved game is read from IndexedDB, which takes longer on a busy machine. With that read slowed by 150 ms, 7 of the 20 tests in `AccountDialog.test.tsx` and `AccountPage.test.tsx` failed.
- **Fix:** `settled(check)` in `app/src/test/settled.ts` looks again until the check passes. With the same slow read all 20 pass.
- **`vi.waitFor` inside one `act` never sees the change:** React draws state set during an `act` only when that `act` ends, so the wait times out. `settled` runs each look after its own short `act`.
- A fixed wait still suits "this must not happen": a slow machine can't make that fail.
