## 2026-12-27: The plural of a unit's name has one Rust helper

- Three Rust copies of the app's `pluralUnit` disagreed: mission prizes read "2 Legionarys" and the turn report "2 Gaesataes" or "2 Reisläufers". Fixing one copy alone broke the parity test between the Rust and app turn reports (`report.wasm.test.ts`).
- Now `data::plural_unit` in the core is the only Rust one, and `pluralUnit` in `app/src/data.ts` follows it. `PRIZE_PLURALS` in `missions/tests.rs` and the list in `data.test.ts` hold every unit a mission gives.
