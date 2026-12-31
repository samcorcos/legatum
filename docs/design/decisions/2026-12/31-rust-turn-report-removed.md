# The Rust turn report is removed; `format.ts` is the only one

Date: 2026-12-31 (#4510)

- **Decision:** `crates/client/src/report`, its `report_lines` request and its parity tests are deleted. The turn report is
  written only by `app/src/format.ts`.
- **Why:** nothing in the app, the desktop app or the Rust map used it. The maintainer agreed on 2026-12-30 to stop moving
  web client code to shared Rust ([#3166](https://github.com/samcorcos/legatum/issues/3166)); for turn reports the Rust
  version took 41 to 75 ms against about 2 ms for the web code. The copy had also fallen behind: it could not read a view
  with missions and lacked the wording for limited-wars demands.
- **What stays:** the naming helpers other Rust modules use (`crates/client/src/names.rs`), and the test that builds every
  event type for `format.ts` (`app/src/report.wasm.test.ts`).
- **Changes:** for turn reports, this ends the "moves into Rust over time" row of `20-native-client-plan.md`.
