## 2026-12-29: Hard never runs `ScriptedBrain::orders` (#4136)

- **Cause.** The live Hard seat is `search::SearchBrain` around a `ScriptedBrain`. It forwards `plan`, not `orders`, and takes the default `Brain::orders` in `crates/ai/src/lib.rs`. A pass added to `ScriptedBrain::orders_staged` therefore runs for Easy, Normal and the decision trace, and never for Hard.
- **How it showed.** "Leave the land first, then declare" (`leave_first.rs`) passed its unit tests and 1,280 paired hosted games looked healthy. A log of the declarations held back showed none at all in those games, so the pass had never run. A test through the real wrapper then showed a Hard empire that never got its War (`crates/ai/tests/diplomacy.rs::hard_leaves_the_enemys_land_and_then_declares`).
- **What changed.** The pass sits in `ScriptedBrain::plan_staged_with_allocation`, which every path shares.
- **Next time.** Put a pass for every level there, or in both `orders`. Test it through `SearchBrain`, and count in the benchmark that the new behaviour happened before reading win rates.
- **Also.** A route that crosses a foreign city stalls without an error, because no one may stop there and one turn's moves may end on it. `rules::movement::quickest_way` plans each turn's stop, so a route passes through an allied city only when the same turn's moves carry it out again.
