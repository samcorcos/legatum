# 2026-12-31: Coalition pledges must block entry as well as exit, and declined-offer War supersession belongs only on Hold or coalition targets (R4 Lane 2)

`Refs #3937`. AI-only (zero `crates/core` edits, zero `RULES_VERSION` bump).

## What we learned

1. **Coalition pledges must block re-entry as well as hold back joining while units are inside, and pledge deadlines must stay separate from unrelated wars (`leave_first.rs`, Fix L).**
   - `scripted.rs` plans on `as_if_outside`, so `coalition_pledge` pledged while own units stood inside the target's land. Core skipped that member at launch and dropped it on the next turn (`Left`), causing join/leave loops (5 joins and 5 exits in R3 seed `2100002` T264–273).
   - Holding back `Order::Coalition { join: true }` while `held_up` finds units inside lets them walk out first at zero coalition cost, and adding `pledged` to `enemy_teams` even when nobody is inside stops Scouts and Artillery from walking back in on the pledge turn.
   - Computing `deadline` from `enemy_teams` after adding `pledged` leaked a pledged Victory Holder's 2-turn deadline onto units leaving an unrelated War target's land and disbanded them. Tracking `held_teams` inside the `if wanted` loop and computing `deadline` strictly from `held_teams` fixes this cleanly.
2. **Urgent endgame `Campaign` plans were deleted by the front-switching filter (`plan.rs`, Fix P).**
   - `urgent_front` previously matched only `PlanKind::Contain`, so when `Campaign` against a Victory Holder ranked first (R3 seed `2200406` T237–243), `recent_other_campaign` dropped both `Campaign` and `Contain`.
   - Matching `Contain { against } | Campaign { against, .. }`, skipping candidates with `kind.war_target() == Some(*against)` in `next`, and keeping `Campaign` when `urgent_front == Some(*against)` preserves urgent endgame wars while keeping the ordinary front-switching filter intact.
3. **Declined-offer War supersession belongs only on Victory Hold or active coalition targets (`diplomacy.rs`, Fix S).**
   - Core allows one ordinary diplomatic order per rival per turn and ends open offers on War (`WAR_ENDS_OFFERS`). Declining a worthless offer added the sender to `handled`, letting a Victory Holder stall declarations every turn (`2200406` T236).
   - Applying `S` to every rival failed `human_bench --mode all`: `inca-1` (`train`) `storm counter` fell by 11/64 runs (`35/64 -> 24/64`) when Team 1 dropped a refused Alliance offer from Team 4 on T38 to snipe Team 4's Settler instead of retaking Karakorum, and ordinary offers could be left unanswered when `refine_diplomacy` dropped a declaration.
   - Narrowing `S` to `rival_hold_of(v, against).is_some() || v.diplomacy.pact.as_ref().is_some_and(|p| p.target == against)` keeps the Victory Hold and coalition exploit closed, restores `human_bench` to `Gate: PASS` (`inca-1 storm counter` `56.2% -> 56.2%`), eliminates unanswered ordinary offers, and leaves existing tests untouched.

## Verification

- **Tests & mutations:** 22 new tests (`8` L, `5` P, `8` S, plus Pillar 5), **21/21 paired mutations killed** (`L1, L2a, L2b, L3–L8`, `P1–P5`, `S1–S7`). `cargo test -p legatum-ai`, `cargo test --profile ci-test -p legatum-sim`, `cargo fmt`, and `clippy` passed with zero edits to existing tests (`deals.rs`, `hold_metrics.rs`).
- **Replays & smoke:** 16 R3 replays on `13177f86b7` (`0` next-turn exits across `2100002`, `2200403`, `2200405`; Mongols declare on Athens at T236 in `2200406`) and 24 fresh 2×2 smoke games (`2373001..=2373006`: `0` panics, `0` duplicate orders, `next_turn_coalition_exits` `2 -> 0`, `0` walkout loops, `0` delayed Hold launches).
- **2,400-game H2H (measured on wider `S`):** Actions run [`52926308489`](https://github.com/samcorcos/legatum/actions/runs/52926308489) (`2374001..=2375200`, `0` panics): `-0.083 pp/seat`, 95% bootstrap CI `[-1.028, +0.833] pp/seat`, `p = 0.9051`.
- **`human_bench.py --mode all` (narrowed `S` vs `063a74a96d`):** **`Gate: PASS`** (Proxy `16/16`, Checkpoints `128/224`, all 20/20 Replay rows `+0.0 pp`).
- **`compare_games.py --base origin/master` (`063a74a96d`):** 4 of 5 identical; `All Hard, shipped rules, 160 turns, seed 3200001` diverges at turn 128.
