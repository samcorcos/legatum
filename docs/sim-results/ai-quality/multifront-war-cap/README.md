# Multi-front war cap on and off: paired Hard games (#608)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

PR #612 added `multifront_war_cap` as an opt-in gene and deferred its measurement: "paired
`hill_suite` acceptance required by #608 is pending before any default promotion"
(`docs/status/state-of-the-ai.md`). `hill_suite` needs recorded tapes that are kept outside Git,
so this is the public half of that evidence: 600 paired all-Hard games, shipped Hard
(`multifront_war_cap=0`, "off") against the gene set to `1` ("on"), on 300 public seeds and 300
held-out seeds. It does not replace the `hill_suite` gate.

Scope: every number here is for commit `e54e5e972a2c9e0bc274805db415b2d2b1c709b1`, rules version
75. That commit is master `7adb3b0f` plus one addition to the `rush_ladder` runner only (below);
`crates/ai` and `crates/core` are the same as in `7adb3b0f`. Nothing here changes a default, a
pin or `RULES_VERSION`, and nothing is claimed for later commits.

## What was run

```sh
rush_ladder --arm off:multifront_war_cap=0 --arm on:multifront_war_cap=1 \
  --mode duel --players 6 --games 300 --seed 7101 --turns 700   # public
rush_ladder ... --seed 9101 ...                                  # held-out
```

One measured seat per game plays the arm's genes; its five rivals play shipped Hard in both
arms. Both arms of a seed share the map, seat and faction. All 1,200 games finished before the
700-turn cap and `mismatches` is 0 in every row. The held-out range 9101-9400 was fixed before
any game was played, and no gene value or analysis choice was tuned on either range.

Definitions, all from the new `wars` field of each row:

- A **front** is a rival team with a living empire that is at War with the seat's team.
  Barbarians are not a front.
- Fronts are counted at the start of each turn the seat is alive, before that turn's orders
  resolve. "While already on N fronts" therefore excludes wars that began in the same turn: two
  wars declared in one turn from Peace both count as declared on 0 fronts.
- A war **the seat declared** is a `WarDeclared` whose declarers include the seat's team. A war
  it **joined for an ally** is a `WarJoined` naming its team; it is not a declaration.
- A **Peace** is a `PeaceEstablished` between the seat's team and a rival, whoever proposed it.

## Observed

Full tables: [results.md](results.md). Per-game numbers: [summary.json](summary.json).
Totals are over 300 games per arm. Differences are on minus off per game, with a 95%
paired-seed bootstrap interval.

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Wars the seat declared | 541 | 534 | -0.023 (-0.123 to +0.077) | 537 | 537 | +0.000 (-0.093 to +0.093) |
| ... while already on 1 or more fronts | 117 | 71 | -0.153 (-0.217 to -0.093) | 140 | 105 | -0.117 (-0.183 to -0.053) |
| ... while already on 2 or more fronts | 23 | 2 | -0.070 (-0.110 to -0.037) | 29 | 2 | -0.090 (-0.130 to -0.053) |
| Wars declared on the seat | 521 | 554 | +0.110 (-0.003 to +0.223) | 493 | 596 | +0.343 (+0.220 to +0.473) |
| Peaces between the seat and a rival | 760 | 881 | +0.403 (+0.240 to +0.573) | 732 | 898 | +0.553 (+0.387 to +0.727) |
| ... while on 2 or more fronts | 387 | 462 | +0.250 (+0.113 to +0.387) | 434 | 562 | +0.427 (+0.283 to +0.577) |
| Turns started on 2 or more fronts | 13516 | 9459 | -13.523 (-17.250 to -10.013) | 15312 | 11465 | -12.823 (-16.627 to -9.167) |
| Turns started on 3 or more fronts | 3153 | 2232 | -3.070 (-5.253 to -1.007) | 4580 | 2873 | -5.690 (-8.323 to -3.120) |
| Games that reached 3 or more fronts | 90 | 75 | -0.050 (-0.090 to -0.010) | 115 | 96 | -0.063 (-0.110 to -0.017) |
| Games that reached 4 or more fronts | 21 | 15 | -0.020 (-0.047 to +0.007) | 32 | 24 | -0.027 (-0.063 to +0.010) |
| Seat wins (of 300) | 51 | 44 | -2.33 points (-5.00 to +0.33) | 49 | 56 | +2.33 points (-1.00 to +6.00) |
| Games eliminated | 100 | 92 | -0.027 (-0.063 to +0.010) | 118 | 104 | -0.047 (-0.083 to -0.010) |
| Cities the seat lost | 1084 | 1051 | -0.110 (-0.360 to +0.143) | 1137 | 1098 | -0.130 (-0.393 to +0.147) |
| Cities the seat captured | 1052 | 979 | -0.243 (-0.550 to +0.053) | 947 | 1009 | +0.207 (-0.073 to +0.500) |
| Cities at end | 1619 | 1608 | -0.037 (-0.460 to +0.383) | 1477 | 1611 | +0.447 (+0.020 to +0.877) |
| VP share (sum of 300) | 51.229 | 49.206 | -0.007 (-0.019 to +0.006) | 49.441 | 51.794 | +0.008 (-0.006 to +0.022) |

- The gene changed the game in most pairs: 126 of 300 public pairs and 111 of 300 held-out
  pairs have identical rows in both arms. In 66 public and 57 held-out pairs the off seat never
  started a turn on 2 or more fronts.
- Declarations made while already on 2 or more fronts fell from 23 to 2 (public) and from 29 to
  2 (held-out). The total number of wars the seat declared did not move (541 and 534; 537 and
  537).
- The seat started fewer turns on 2 or more fronts in both ranges (13,516 to 9,459; 15,312 to
  11,465), and fewer on 3 or more (3,153 to 2,232; 4,580 to 2,873). Fewer games reached 3
  fronts (90 to 75; 115 to 96). All six intervals exclude zero.
- More Peaces were established in both ranges, in total (760 to 881; 732 to 898) and on 2 or
  more fronts (387 to 462; 434 to 562).
- More wars were declared on the seat in both ranges (521 to 554; 493 to 596); the held-out
  interval excludes zero and the public one does not.
- Seat wins moved in opposite directions (51 to 44; 49 to 56) and neither interval excludes
  zero. Cities captured and VP share also disagree in sign between the ranges.
- Eliminations were lower in both ranges (100 to 92; 118 to 104) and cities at end were higher
  on the held-out range only; the held-out intervals for these two exclude zero and the public
  ones do not.
- Games still reached 4 or more fronts with the gene on (15 public, 24 held-out).


## What this does and does not show

- In these games the gene did what #608's first two goals describe for the seat that carries
  it: almost no third front opened by its own declaration, more Peaces while on several fronts,
  and fewer turns spent on 2 or more fronts, on both seed ranges.
- It does not show a win-rate gain or loss. The two ranges disagree in sign on seat wins, and
  with 20 measures per range in `results.md`, one interval excluding zero on one range only
  (eliminations, cities at end) is expected by chance.
- It is not the `hill_suite` gate #608 names, and it is not evidence for promoting the default.
  Only one of six seats carries the gene here; a default change gives it to all of them.
- It says nothing about why. Whether the extra wars declared on the seat follow from its extra
  Peaces (a truce that ends is a new declaration), and whether the 2 declarations per range on
  2 or more fronts are the gene's victory-countdown exception, are hypotheses for decision
  traces, not conclusions from these totals.
- The remaining multi-front turns are not failures of the cap: it only governs the seat's own
  declarations, and wars declared on the seat or joined for an ally also open fronts.
- The playtest in #608 was a rules-70 game with a human. These are rules-75 all-Hard games.

## Runner change in this measurement

`rush_ladder` rows gain a `wars` field (`crates/sim/examples/rush_ladder/wars.rs`, version 1):
`front_turns` (turns the living seat started on 0, 1, 2, 3 and 4 or more fronts), `max_fronts`,
and one `[turn, other team, fronts at the start of that turn]` entry per war the seat
`declared`, had `declared_on` it, `joined`, had `joined_against` it, and per Peace (`peaces`).
It is read from the omniscient state and events after the brains have chosen their orders, so it
reaches no brain and no existing field changes. Four unit tests cover the classification.

## Reproduce

Fetch the measured commit's history from the merged pull request before running the replay.
The squash merge does not bring that commit into the history of `master`.

```sh
git fetch --no-tags origin refs/pull/652/head
docs/sim-results/ai-quality/multifront-war-cap/replay.sh /tmp/multifront-replay
```

`replay.sh` checks commit `e54e5e97` out into a fresh temporary worktree, confirms the tree is
clean and on rules 75, builds `rush_ladder` there, plays all 1,200 games, compacts the rows with
`compact.py`, and ends with `sha256sum -c` against the committed `SHA256SUMS`, then `analyze.py`.
No script rewrites `SHA256SUMS`. To re-derive the tables from the committed rows only:

```sh
python3 docs/sim-results/ai-quality/multifront-war-cap/analyze.py   # needs NumPy
python3 docs/sim-results/ai-quality/multifront-war-cap/charts.py /tmp/charts   # Matplotlib, Pillow
```
