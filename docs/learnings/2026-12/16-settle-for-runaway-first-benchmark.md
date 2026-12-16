# Settling side wars cuts dead time but lengthens games a little; reading an economic runaway alone does almost nothing

**Date:** 2026-12-16. **Issue/PR:** #2071, #2075. **Runs:** Actions `ai-bench.yml` 49873936570 (econ), 49873958805 (settle), 49873978822 (both).

Three paired benchmarks of 640 six-player Hard games each (seeds 220001 to 220640, random full-roster lobbies), against the same branch with both genes off. Measured with `tools/sim/diplomacy_metrics.py`. The pass rule was written in the pull request before the runs: fewer dead turns, without longer games or more empires eliminated before turn 100.

| | Genes off | `runaway_economy` 130 | `settle_for_runaway` 30 | Both |
| --- | --- | --- | --- | --- |
| Dead turns, mean | 38.3 to 38.6 | 37.0 | 33.4 | 32.0 |
| Dead turns, median | 25 to 26 | 24 | 21 | 14 |
| Seeds with fewer / more dead turns | | 109 / 88 (p = 0.15) | 312 / 248 (p = 0.008) | 308 / 249 (p = 0.014) |
| Decided by turn 150 | 12% to 13% | 12% | 9% | 9% |
| Favourite goes on to win | 51% to 52% | 51% | 50% | 47% |
| Second-enemy lag, median | 40 turns | 40 | 40 | 40 |
| Game length, mean | 255.3 | 256.8 (p = 0.74) | 259.2 (p = 0.002) | 259.8 (p = 0.003) |
| Peace agreements per game | 16.9 | 16.9 | 22.4 | 22.6 |
| Wars started per game | 17.1 | 17.2 | 20.4 | 20.5 |
| Cities captured per game | 28.7 | 28.9 | 27.2 | 26.9 |
| Eliminated before turn 100, per game | 0.33 | 0.33 | 0.33 | 0.33 |

- **`settle_for_runaway` does what it was built for.** Games are decided later and the wait after they are decided is about 5 turns shorter (13%), 6 with both genes (16%). It works by churn: a third more Peace agreements and a fifth more wars, with slightly fewer captures.
- **It breaches the length limit as declared.** Games run 4 turns longer on average (1.5%). By the rule written before the run neither arm passes, so both genes stay off. Whether 4 turns is an acceptable price for 5 to 6 fewer dead turns is the maintainer's call.
- **`runaway_economy` at 130% is close to a no-op alone**: it flips about one game in three, and nothing moves significantly. The threat model usually names a target first, and a 130% economy lead with the most cities is rare. With the settle gene it adds a little (median dead turns 21 to 14, favourite conversion 50% to 47%); that difference between arms was not tested for significance.
- **Second-enemy lag did not move** in any arm (median 40 turns). Settling frees armies but nothing makes them declare on the leader sooner. That is the next lever: the coalition pact only opens at a 3 VP lead (`PACT_LEAD`), which is late.
- **Hard-only baseline differs from human games.** With these lobbies the favourite converts 52% of the time and gets a second enemy after a median of 40 turns; in uploaded games a human favourite converts 82% and waits about 75 turns. The sim proxies show direction only.
- **The length limit was then lifted** (maintainer, 2026-12-16: "lengthens games is fine. 250-300 turns is the target"; `docs/design/decisions/2026-12/16-diplomacy-game-length-limit.md`), so `settle_for_runaway` passes and its default is 30.
- **Saved human games, `settle_for_runaway` 30 against 0** (`tools/sim/human_bench.py run`, local, 2026-12-16): Gate PASS. Checkpoints held or won 99 of 224 runs with the gene off and 111 with it on (+5.4 points, 12 runs flipped to Hard and none away, p = 0.0005); all of the gain is in the defence checkpoints (`war-german-air-early` 50% to 100%, `germany-defend-essen` 75% to 94%). The four stop-the-leader checkpoints did not move. Proxy against Hard: Hard stopped the proxy in 16 of 16 games in both arms, with Hard's median win turn 238.5 to 270. Recorded-game replays: no difference outside noise.
- **Not done:** other gene values (15, 20 for settle; 115, 120 for economy).
