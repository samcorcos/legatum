# Pact members at War strike a holding target: paired Hard games (#901 item 5)

The coalition pact's Hold trigger (rules 97, `diplomacy::pact`) adds declarations only for members
still at Peace with the target. `docs/sim-results/2026-12-05-coalition-pact.md` saw holds broken
slightly less often with the pact on and asked whether pressure from members already at War would
help. This is that measurement: a default-off Hard gene, `coalition_pact_hold`, played on and off
in 880 paired all-Hard games (440 public seeds, 440 held-out seeds).

Result: no change. Holds are broken as often with the gene on as off on both seed ranges, and no
other measure moves. The gene stays 0.

Scope: every number here is for commit `9fb4a97c5dc3c6357778404dd081135dcdfbd969`, rules version 97: master `e46f0e5d9` plus
the gene and its test (`crates/ai/src/params.rs`, `crates/ai/src/runaway.rs`). Nothing here
changes a default, a pin or `RULES_VERSION`, and nothing is claimed for later commits. It is not
the designer-seat gate (#901 item 6), which needs the recorded games.

## The gene

`coalition_pact_hold = 1` (`runaway.rs::pact_hold_enemy`): a Hard empire that is a member of a
launched pact, is at War with the pact's target, and sees the target holding its victory target
treats the target as a second-front strike target the way `runaway_coalition` bit 16 treats a
coalition war: an operation on its weakest reachable city with no army-away test, the all-in
radius, and no wariness draw. It reads the pact and the race panel's hold only (public
information) and changes no rule. With 0 the code path is never taken.

## What was run

```sh
legatum-sim --difficulty hard --players 8 --all-factions --games 440 --seed 77000 --ai-params <gene 0 or 1>   # public
legatum-sim --difficulty hard --players 8 --all-factions --games 440 --seed 91000 --ai-params <gene 0 or 1>   # held-out
```

Eight Hard empires per game, every faction equally often, the same setup as the pact's own
measurement. Both arms of a seed share the map and factions, and all eight seats play the arm's
gene, the setting where it can do the most. `coalition_pact` stays 1 in both arms. All 1,760 games
finished with no panic. The seed ranges were fixed before any game was played, and the gene was
not tuned on either.

## Observed

Full tables: [results.md](results.md). Per-set numbers: [summary.json](summary.json). Counts are
sums over 440 games; differences are on minus off per game, with a 95% paired-seed bootstrap
interval.

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Holds started | 734 | 732 | -0.005 (-0.052 to +0.048) | 695 | 683 | -0.027 (-0.073 to +0.018) |
| Holds broken | 191 | 193 | +0.005 (-0.027 to +0.041) | 156 | 153 | -0.007 (-0.045 to +0.036) |
| Hold break rate (of started) | 26.0% | 26.4% | | 22.4% | 22.4% | |
| First hold broken | 110 | 109 | -0.002 (-0.011 to +0.007) | 85 | 83 | -0.005 (-0.014 to +0.005) |
| Game length (turns, mean) | 219.9 | 220.1 | +0.132 (-0.657 to +0.914) | 217.9 | 217.8 | -0.102 (-0.584 to +0.366) |
| War starts | 7279 | 7289 | +0.023 (-0.055 to +0.107) | 7314 | 7306 | -0.018 (-0.080 to +0.041) |
| City captures | 8299 | 8297 | -0.005 (-0.134 to +0.123) | 8256 | 8231 | -0.057 (-0.139 to +0.020) |
| Pairs that differ at all | | 81 of 440 | | | 78 of 440 | |
| Different winner than the off arm | | 15 | | | 14 | |

- Every interval contains zero. Holds broken moves by +2 of 734 on public seeds and -3 of 695 on
  held-out seeds.
- Fewer than one pair in five (81 and 78 of 440) differs in length, winner, captures, wars or
  holds; in the rest the two arms end with the same counts.
- Hold break rates differ between the two seed ranges (26% and 22%) by more than the gene moves
  either.

## Reading

Hypotheses only; the run measures outcomes, not causes.

- A member already at War with the target is already fighting it. The strike only removes the
  army-away test and widens the radius for one more operation, which is rarely the missing piece
  in the 10 turns a hold lasts.
- A hold is broken by taking Victory Points from the holder (a capital, a Great Work city). The
  strike picks the weakest reachable city, which need not be one carrying those points.
- A gene that aims at the city whose loss would end the hold is the candidate this result points
  to; it was not built or measured here.

## Reproduce

```sh
git fetch --no-tags origin refs/pull/905/head
docs/sim-results/ai-quality/coalition-pact-hold/replay.sh
```

`replay.sh` checks the measured commit out into a fresh worktree, builds `legatum-sim`, plays all
four runs (about 35 minutes on 8 cores), compacts them with `compact.py` and checks the rows
against `SHA256SUMS`. `analyze.py` rebuilds `results.md` and `summary.json` from the committed
rows alone.
