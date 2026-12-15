# Hard search adopted shots the engine refuses

**Date:** 2026-12-15 (Claude, #1971)

**What happened.** In 32 six-player Hard games on master `42e71a5`, AI empires had 41 refused ranged attacks: 19 fired from closed foreign territory, 17 blocked by a Forest, Mountains or Hills, and 5 by units with no moves left. One Field Cannon fired the same blocked shot over the same Mountain on six turns in a row, so the unit did nothing for six turns.

**Cause.** All of them came from the `search-tactics` stage (`crates/ai/src/search/joint_tactics.rs`), never from the scripted planner. The search checks shots with `forecast_attack_mode` on its arena view. `ViewArena::from_view` turns closed neutral land into Ocean with no owner and gives units their moves back. So in the arena, closed land looks open, neutral Forests and Mountains block nothing, and spent units look ready.

**Fix.** Candidate shots are now checked on the real view (`forecast::ranged_shot_clear`, the shooter-side half of `forecast_attack_mode`, plus `moves_left > 0`) before the search can adopt them. A candidate that fails keeps the unit's Hard order. Same seeds: 41 refused shots → 4, all simultaneous-turn races.

**How to find this kind of bug.** Run a small `legatum-sim --tape-out` batch, replay the tapes with `game_dump`, and count `OrderFailed` events by reason. To find the culprit, replay the tape to the turn, rebuild the seat's brain with `make_brain`, and read `orders_with_decision_trace`: `OrderTrace.stages` names the stage that added the order, and `passes` names the planner pass. The decision-trace JSONL from `--decision-trace` does not include stages.

**Lesson.** The arena is a simplified copy of the world. Anything the search adopts for the real turn must be checked on the real view. Only the arena's rollouts may rely on the arena.
