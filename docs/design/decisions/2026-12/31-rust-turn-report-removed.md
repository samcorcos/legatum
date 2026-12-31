# The Rust turn report is removed; `format.ts` is the only one

Date: 2026-12-31 (#4510)

- **Decision:** `crates/client/src/report`, its `report_lines` request and its parity tests are deleted, with the small
  helper modules only it used. The turn report is written only by `app/src/format.ts`.
- **Why:** nothing in the web game, the simulator or the desktop app used it. The maintainer on deleting the files
  (2026-12-31): "if they are no longer being used, feel free to delete them, use your judgment." On 2026-12-30 the
  maintainer also agreed to stop moving web client code to shared Rust
  ([#3166](https://github.com/samcorcos/legatum/issues/3166)); for turn reports the Rust version took 41 to 75 ms
  against about 2 ms for the web code. The copy had also fallen behind: it could not read a view with missions and
  lacked the wording for limited-wars demands.
- **What stays:** `app/src/report.wasm.test.ts` still builds every event type for `format.ts`, and
  `crates/client/tests/cavalry_chase.rs` still checks that a turn's events hide what the player did not see.
- **Changes:** for turn reports, this ends the "moves into Rust over time" row of `20-native-client-plan.md`.
