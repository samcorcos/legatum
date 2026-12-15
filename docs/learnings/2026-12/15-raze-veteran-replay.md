# Can the Swiss siege test the occupying veteran experiment?

The Khanbaliq replay in #1706 uses rules 143. At that time razing removed a city immediately. Since #1808, razing removes one population per turn. The Hard AI only credits a possible escape when the city can disappear this turn (`crates/ai/src/raze.rs`, `garrison_save_value`).

The first check for the historical starts at T108, T109 and T110 is therefore the population of Khanbaliq before orders. At population above one, weights 0 and 100 both give zero escape credit. The historical result for an immediate raze cannot establish a benefit under those conditions.

## What the replay shows

Khanbaliq (city 12) had **four population on every recorded start**. Musketman 103 and the city were still occupation-locked. These are the Swiss player's values before orders.

| Turn | Veteran HP | City population | Earliest possible destruction if razing starts now |
| --- | ---: | ---: | --- |
| 108 | 77 | 4 | end of T111 |
| 109 | 97 | 4 | end of T112 |
| 110 | 65 | 4 | end of T113 |
| 111 | 21 | 4 | end of T114 |

The last column assumes one tick per turn, continued ownership and no other population changes. Combat resolves before the tick. Even the earliest start in the table cannot free the unit before T111 combat by destroying the city. The old tactic of destroying the city on T109 and moving on T110 is unavailable at this population.

## Reproduction

Use the [published agent tape and checksum](https://github.com/samcorcos/legatum/issues/1716#issuecomment-7665704312) at `55b6789`. Only the tape is needed. Run the original `decision_audit` example with `--tape tape.json --out out --diff-only --fixture-turns 108,109,110,111`. For each saved state, read `player_view(&state, PlayerId(0))` in that build. Check city 12, garrison 103 and both occupation locks. Never resolve these historical orders as a current-rules game.

The tape reproduced all 241 state hashes. Regenerating rival strategies differed on 129 of 1,069 seat-turns. The positions use recorded orders. The comparison below uses historical shadow-brain memory, not a claim to reproduce each rival decision.

## Paired decision check

At `15023e4c` (rules 156), deserialize each Swiss view and the seat 0 entry from its corresponding `memory-T*.json`. Feed the same view and restored opponent memory to two new Hard Switzerland brains per salt. Use the game seed 5365395681580331 with the seat seed and salts 0–3 from `decision_audit::hard_brain`. Override only `raze_save_veteran` in sparse decision parameters, at 0 and 100. Compare the full order lists, including whether either starts razing city 12.

**All 16 pairs produced identical orders. Neither arm began razing.** These are four starts from one siege, including T111 as a late control. This checks the policy on historical views only. It measures neither win rate nor veteran survival under current rules.

Leave the default off. This replay cannot justify a full census. A new test would need a current-rules position with an occupation-locked veteran in a one-population city and a viable escape, plus holdable, imminent-peace, trapped and VP-bearing controls. The focused Rust tests (`cargo test -p legatum-ai --lib raze::tests`, 11 passed) already cover the population cutoff and those safety conditions.
