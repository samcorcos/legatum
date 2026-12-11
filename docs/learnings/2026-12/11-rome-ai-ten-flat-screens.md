# Rome AI: ten screened changes, all flat (2026-12-11)

Parked branch: samcorcos/legatum `claude/project-thread-y8soyh` (no PR). Stopped after ten flat screens.

## Landed
- PR 1550: city Walls public through fog (view + UI + AI), merged 20:55Z.

## Screens (512 paired 6p games, include_faction=Rome, baseline 467b95d, seeds 12210001+); Rome base 54/512 (10.5%)
| arm | sha | Rome | p |
|---|---|---|---|
| fixes 1-4 (safe founding sites, rome_walled, drop walled march, melee-only while founding) | 40a19ac | 58 (11.3%) | 0.68 |
| + fix 5 (wing stands beside walled city at war) | 171970e | 52 (10.2%) | 0.90 |
| + army_hard_extra 5 | ec0eeef | 52 (10.2%) | 0.90 (identical: gene inert here) |
| + infantry_bonus 150 | 231ce5f | 45 (8.8%) | 0.31 |
| + roman_hunt_radius 14 | d985e08 | 50 (9.8%) | 0.70 |
| + second-war window to T200 | 536a63b | 59 (11.5%) | 0.64 |
| + second-war window to T150 | 77fde43 | 47 (9.2%) | 0.45 |

## Diagnosis
- 48/96 local games: Rome founds ~2.3 cities by T75, then ~0.2 per 25 turns; lowest cities at T100 (3.6 vs 4.5 typical).
- Traces: Rome melee sit at 0 XP for 100+ turns while "at war"; the opening often declares on a capital, which walls the same turn.
- Today's Hard defenders wall every city once Rome's public army is big, so the human's T32 capture (older build) doesn't replicate.
- `--ai-params` with faction_overrides changes behaviour even at default values (it replaces built-in faction overrides): local param sweeps are confounded; screen real commits instead.
- human_bench replay `storm` mode uses Hard Rome as the stand-in, so a stronger Rome AI raises "storm conquest" and fails the gate (confound for Rome-offense changes).
- Untested idea (rules, maintainer's call): Rome XP +50% like Sparta.

## Assets
- Human Rome win study game: games/2026-12/web-1797005744915-* (T1-85) + web-1797009928280-* (T90-214). Fixture rome-4.json on the parked branch.
