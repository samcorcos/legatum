# Hard-only games are not decided early; VP is the worst early predictor of the winner

**Date:** 2026-12-16 (for #2042; 350 six-player all-Hard games, seeds 2001 to 2350, on `origin/master` at `ef9a85d0b`'s base)

**Method.** `crates/sim/examples/value_fn_data.rs`, with its sample turns changed locally to every 10 turns from turn 20 to the end (not committed). 46,023 rows: each living seat's 18 public position features and whether its team won. A logistic win predictor was fitted per 40-turn phase with 5-fold cross-validation by seed, and normalized across the seats of each game and turn. A game is "decided" at the first sampled turn from which the eventual winner stays at or above a threshold to the end; dead time is the turns after that. One run, no held-out repeat.

**Dead time is short in Hard-only games.**

| Threshold | Decided turn (median) | Dead turns (median / mean / p90) | Decided by T100 | by T150 | by T200 |
| --- | --- | --- | --- | --- | --- |
| 0.7 | 220 | 30 / 47 / 120 | 7% | 16% | 41% |
| 0.8 | 230 | 20 / 37 / 90 | 3% | 10% | 36% |
| 0.9 | 235 | 20 / 27 / 70 | 1% | 5% | 30% |

The last sampled turn was 250 at the median (p10 210, p90 300), so at 0.8 about 15% of a game is dead on average. Compare the maintainer's recorded games: decided a median of about 42 turns before the end in games that mostly ended between T110 and T180 (`16-when-recorded-games-were-decided.md`). The runaway problem is a human-led problem, not one Hard-only sims show.

**Which public number picks the winner.** Share of games where the empire leading on that number at that turn goes on to win (chance is 17%):

| Turn | VP | Cities | Science | Army | Economy | Fitted model |
| --- | --- | --- | --- | --- | --- | --- |
| 40 | 19% | 32% | 27% | 22% | 36% | 36% |
| 100 | 27% | 45% | 44% | 37% | 44% | 47% |
| 140 | 29% | 42% | 49% | 49% | 47% | 52% |
| 200 | 42% | 59% | 60% | 64% | 57% | 68% |
| 240 | 56% | 66% | 63% | 67% | 63% | 70% |

- VP is the worst predictor at every turn up to T200, and near chance before T100.
- Economy and cities are the best early signals; Science matches them from about T100; army is the best from about T160.
- Even the fitted model picks the winner under half the time before T120.

**What the winner's lead looks like at the decided turn (threshold 0.8), against the best other empire:** army 1.62x (59% of games at 1.5x or more), cities 1.22x, economy 1.18x, Science 1.16x, VP 1.14x. Hard-only games are decided late and by army; the maintainer's games were decided early on economy with the weakest army on the board.

**Limits.** The predictor is overconfident at the top: positions it rated 0.8 to 0.9 were won 64% of the time and 0.9 and above 82%, so "decided" is softer than the threshold says. Sampling every 10 turns bounds dead time to that resolution. The leader on each number is the best single empire, not a team. No AI change was tested.

**Use.** A dead-time target for human-led or boosted-leader games can take the Hard-only figure as its reference: about 20 dead turns, or 15% of the game. Any runaway read should weigh economy and cities early and Science and army later, with VP last; this supports the maintainer's view that VP says little until the final rush, and puts economy and cities ahead of his Science-first guess for the first 100 turns. Analysis script and data were scratch files, not checked in.
