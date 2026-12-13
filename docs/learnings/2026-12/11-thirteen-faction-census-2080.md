# Full 2,080-game census of all thirteen factions on rules 136

Date: 2026-12-11. Refs #1410. Report: `docs/sim-results/2026-12-11-census-thirteen-factions-rules136.md` (2,080 Hard games, `--all-factions`, seed 9311003, 20 full 13-faction cycles, master `0f8fbe4f3`, 0 panics).

1. **The spread narrowed again.** Per-seat win rate runs from India 16.7% and Russia 15.8% down to Rome 10.1% and the Inca 8.0% (an even game is 12.5%). India against the Inca is 214 wins to 102, about 2.1x (pillar 8 asks for 1.5x); the 1,040-game rules 130 snapshot had 3.1x. Among the other twelve, India against Rome is 214 to 129, 1.66x (1.95x before). The two runs differ in rules version and sample size, so read the change as direction, not size.
2. **Ties.** Each faction has 1,280 seats, so a 12% win rate carries roughly a 0.9-point standard error. Gaps under about 2 points (Celts, Mongols, Sparta, Egypt, Aztecs) are ties.
3. **Pacing is unchanged.** Mean length 282.2 turns (median 274), capital wins 1.7%, hold break rate 27.4% of started holds, every game reaches the World War era.
4. **Cost.** 2,080 games took 174 minutes on 4 cores (about 5.0 s of wall time per game at 4 threads). Two `ai-bench.yml` dispatches of ten 104-game shards would be faster when Actions is healthy.
