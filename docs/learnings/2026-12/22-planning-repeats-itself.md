# After the big copies went, the rest of a turn's cost is small repeated questions

Date: 2026-12-22
Issue: #2553 (CPU work after step 3).

- **Result:** same games, same `sim_bench` digests, faster on one thread (M3 Max, best of three): eight players 17.19 to 14.86 ms a turn (1.16x), duels 4.44 to 4.10 (1.08x), small-map duels 4.89 to 4.35 (1.12x).
- **Playouts skip what nobody reads.** The joint-tactics search recorded every player's memory of the map after every movement round, then threw it away. `rules::play_tactical_turn` plays the same phases in place without it. `tests/property_fuzz.rs` checks that it leaves the same board as `resolve_tactical_turn`.
- **A relation between two teams is looked up by its place in the list** (`diplomacy::relation_between`), with the old search for lists in another order.
- **Asked once instead of per tile or unit:** border permission (`PlayerView::entry_table`), spare Iron for Siege offers (`resources::ViewSupply`) and garrison sort keys. The Great Work plan, which most planners never use, is now made only when read. The search for a rival's arrival within two turns skips tiles it can't arrive from in time.
- **A lazy value must read what the eager one read.** Making the Great Work plan lazy changed games, because `prepare_hard_defense` replaces `ctx.threat` after the planner is built and the plan had always used the earlier scores. `Planner::first_threat` keeps them. Whether the plan should use the newer scores is an AI question, not a speed one.
- **Not worth building:** a cache of siege routes (13% to 17% of requests repeat within a planner, about 1% of time) and reuse of playouts that reach the same position after one turn (10% to 19% do, also about 1%).
- **Build settings, same code:** the `sim` profile runs 1.08x to 1.11x faster than `--release`, and `tools/sim/build-pgo.sh` 1.13x to 1.18x faster than `--release`. `ai-bench.yml` still builds with `--release`.
- The profile is now flat: no single function has more than 4% of the time to itself.
- **Skipping the shared opening of a paired benchmark is not safe.** Whether the candidate plays the same opening is known only by running its planning and the views it plans from, which are about 90% of the cost.
