## 2026-12-30: Never tell two constants apart by address

- **What happened.** `missions::targets::elsewhere` skipped the mission itself with `std::ptr::eq` on two `&'static Mission`. The trees are `const`, and Rust may give each use of a `const` its own copy. `ci-test` builds used one copy and `release` builds more than one, so a mission sometimes took its own named cities for another mission's and named a different city. The same orders then gave another state (#4317).
- **It looked like a compiler fault and was not.** There was no `unsafe` code, and the result was stable for each build profile.
- **How it was found.** Record the pinned game with `--tape-out` on both builds. The first turn with equal orders and unequal hashes is a rules fault, not an AI one. Then dump the state after that turn on both builds (`crates/sim/examples/extract_state.rs`) and compare the JSON. One field differed.
- **Rule.** In `crates/core` and `crates/ai`, compare names, ids or slots, never addresses. A test that passes a copy of the constant catches this in every build.
