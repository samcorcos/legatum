## 2026-12-27: a test's generated opening moves with any sight or AI change

- Cause: `plan_tests.rs::early_game` lets AIs play four turns, so any rule the AI reads changes the position. When a unit on a Mountain began to see 4 tiles (#3565), Switzerland's Spearman was out of its capital, and `hard_goes_to_war_against_a_rival_counting_down_to_victory` failed at "no reason for war at turn 5". Hard was right: one Archer held the capital, and it forecast a 37% capture.
- Moving the Spearman back was not enough. It still had a `goto` queued from the opening, so it left again on the next `resolve_turn`. A test that places a unit from a played opening must clear its `goto` too.
- How it was found: the same `plan_candidates` and unit dump, run on the old and the new rules side by side. Diff that before deciding whether a failing AI test is drift or a regression.
- A `RULES_VERSION` change that alters play needs its replay pins moved, not only the version stamp: `tools/sim/repin.sh`, and by hand the two turn-3 hashes in `crates/wasm/src/lib.rs::legacy_plain_and_experimental_hard_saves_and_tapes_load_and_replay`.
