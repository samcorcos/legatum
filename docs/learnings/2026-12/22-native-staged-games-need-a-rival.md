## 2026-12-22: A staged native test game with no rival ends at its first End turn

- **Cause:** `crates/native/tests` stage games with `blank_game`, which gives every other player no city and no unit. At the first End turn they are all eliminated and the game is won ("last team standing"), so the snapshot after it is the finished game: no unit page, no selection, and an aircraft list that is empty because the game is over, not because the order worked.
- **Evidence:** `client_veterans.rs` (#2560): a rename checked after End turn read `unit_page: null`; the snapshot had `finished: true` and a `GameWon` event. An aircraft Disband test passed for the wrong reason the same way.
- **What changed:** a test that ends a turn stages a rival city (`city(state, FOE, ...)`) and asserts `finished == false` before reading the next turn.
