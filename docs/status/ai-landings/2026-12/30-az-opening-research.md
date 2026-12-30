**AlphaZero opening-research pilot stopped (#4320, rules 205, 2026-12-30, offline research — no shipped AI change).**

**Goal.** Build an AlphaZero-type AI at least as strong as Hard (targeting Live Hard). The first branch tested a bounded hybrid that overrides only the first three technologies through completion after Hard's final order pass (no emergency switches), leaving all other decisions to Hard. Per the [design review](https://github.com/samcorcos/legatum/issues/4320#issuecomment-8227580113), even a winning version of this hybrid is "Hard with learned opening research", not a full AlphaZero agent.

**What was tried (Fast vs Live).** All experiments ran offline on pinned engine `4919c2af6dd97b115fd4abbf64cd006d702ffadf` (`RULES_VERSION` 205), six distinct random civilizations per map, standard settings (Industry, missions, deals and barbarians on):

- **Live Hard pass-through control:** On the smoke map, the Live Hard wrapper pass-through produced the exact same final state hash as unmodified Live Hard.
- **Discovery grid (Fast Hard, all six seats):** 24 paired maps (`43201000`–`43201023`) across ten simulated arms (Fast Hard, eight prespecified fixed priority queues, and uniform random legal research), plus a visible-terrain rule scored from the measured fixed lines. The top two fixed queues won 7/24 games each; VP share broke the tie for `Currency -> Writing -> Code of Laws` (taking the first legal priority and falling back to a legal choice when needed).
- **Model:** A small CUDA ensemble trained policy and action values from finished discovery games using only own faction and explored terrain counts (frozen weights SHA-256 `db89e124d1da818ad7d7ad9090497b6020e15095dca185fce311c9809e668430`). Independent Python inference matched the Rust rollout choices.
- **Fresh screen (Fast Hard, all six seats):** 96 maps (`43202000`–`43202095`), each seat 16 times, all 13 factions observed (454 distinct executions for 576 rows by reusing identical decisions). The locked **Live Hard** evaluation against five Live Hard rivals was never run because the branch stopped after this Fast Hard screen.

**Controls and 96-map Fast Hard results** ([signed public result](https://github.com/samcorcos/legatum/issues/4320#issuecomment-8229124363)):

| Opening | Wins (/96) | Gained/lost vs Fast Hard | Paired exact two-sided p |
| --- | ---: | ---: | ---: |
| Fast Hard | 19 | — | — |
| Fixed (`Currency -> Writing -> Code of Laws`) | 23 | 17/13 | .585 |
| Random legal | 21 | 15/13 | .851 |
| Terrain rule | 15 | 11/15 | .557 |
| Learned policy | 23 | 13/9 | .523 |
| Highest predicted value of eight | 22 | 14/11 | .690 |

The learned policy changed completed research on 95/96 maps against Fast Hard and 68/96 against the fixed opening, with +0.81 points VP share over Fast Hard. Directly against the fixed-opening control on fresh maps, it gained 9 wins and lost 9. The design review also specified untrained-network, no-search, and exhaustive-scoring controls to isolate search from learning; because the policy did not beat the fixed opening, PUCT search ablations were never reached.

**Why this branch stopped.** There is no evidence that the learned policy improved on a single fixed opening (9 gained / 9 lost on fresh maps), and random legal research remained competitive (21 wins, 15/13 vs Fast Hard, `p = .851`). Following the design-review stopping rule, we did not proceed to PUCT, iterated self-play, or the locked Live Hard comparison.

**Caveats for future researchers.**

- **Small sample and no parity claim:** The pilot trained on only 24 maps and screened on 96. These data cannot establish noninferiority or parity against Hard. The design review estimated that a −2 percentage point one-sided 95% lower-bound noninferiority test needs roughly 2,600–4,300 paired Live Hard games, and passing noninferiority only shows competence if random legal openings lose measurably in the same test.
- **Fast Hard is screening only:** Fast Hard results do not establish Live Hard performance (`--search live --rival-search live`); any candidate that clears Fast Hard must be rechecked against Live Hard before a locked test.
- **Action space and search:** Scoring the first 3–4 technologies from initial state has too few legal sequences (153–663 before faction skips) and no opponent reply for PUCT to beat exhaustive scoring. PUCT only makes sense when replanning across real engine continuations from fog-safe `PlayerView` determinizations.
- **Active research continues:** Issue #4320 remains open for other action spaces (next proposed: settler founding vs continuing Hard's route).
