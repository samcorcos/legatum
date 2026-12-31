## 2026-12-29: Hard used to skip scripted order passes (#4136)

- **Cause.** The live Hard seat wrapped a scripted brain but forwarded only its plan. The default `Brain::orders` skipped passes specific to `ScriptedBrain::orders_staged`. The decision trace still ran them.
- **How it showed.** "Leave the land first, then declare" (`leave_first.rs`) passed its unit tests and 1,280 paired hosted games looked healthy. A log of the declarations held back showed none at all in those games, so the pass had never run. A test through the real wrapper then showed a Hard empire that never got its War (`crates/ai/tests/diplomacy.rs::hard_leaves_the_enemys_land_and_then_declares`).
- **What changed.** The pass sits in `ScriptedBrain::plan_staged_with_allocation`, which every path shares.
- **Again on 2026-12-30.** Hard skipped world market trades (#4582) and the removal of builds a mission order had closed (#4502). #4324 restored both through `finish_orders`. The market tests exercise `SearchBrain` directly.
- **Next time.** Since [#4609](31-search-order-parity.md), `SearchBrain::orders` delegates the whole turn to `ScriptedBrain::orders`. Put passes that need the complete plan in `orders_staged`. Test through the live wrapper and count the expected orders before interpreting win rates.
- **Also.** A route that crosses a foreign city stalls without an error, because no one may stop there and one turn's moves may end on it. `rules::movement::quickest_way` plans each turn's stop, so a route passes through an allied city only when the same turn's moves carry it out again.
